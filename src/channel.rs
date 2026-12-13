//! 反向通道（`channel://` 上游）：**长轮询取活 + 分块回传**。
//!
//! # 它解决的是什么
//!
//! 有些模型跑在内网的一台机器上，没有公网地址；而两个已部署实例的 Docker 配置
//! **一行都不能改**（不能加 `extra_hosts`、不能映射端口、不能用 host 网络）。于是
//! 「网关去连模型」这条路根本不存在 —— 唯一成立的形状是**模型端向外拨号、把连接挂住**，
//! 网关再把这些请求顺着它挂住的那条连接递回去。
//!
//! 选中一条通道的方式就是 plan 端点的 `base_url` 前缀：`channel://<名字>`。网关不在这种
//! 端点上发任何 HTTP 请求，而是把已经转换好的请求交给当前挂着的那台客户端，等它把响应
//! 分块回传，再当作「上游的响应」参与后面的成功/失败分流、计量与入账 —— 通道对账本
//! 完全隐形。
//!
//! # 为什么是「长轮询进来、分块 POST 出去」，而不是一条流式长连接
//!
//! 这不是随手选的。反向 HTTP 连接要穿过两层我们**改不动**的代理（Docker 里那层、以及
//! 部署环境自己的入口），而仓库里**没有任何 nginx（或其它入口）配置**可查 —— 它们的
//! 缓冲策略、空闲读超时、以及「多久没有上行字节就断」全是未知量。既有的 SSE 转发路径
//! 今天能活着，靠的是响应头 `x-accel-buffering: no`（关掉代理缓冲）；即便这样，一条
//! **反向**的 SSE 长连接还多一个未知数：代理会盯着**上行**方向的空闲时间，而客户端在
//! 整段生成期间一个字节都不发。
//!
//! 长轮询把这两个未知量都绕开了：
//!
//! - **下行永远是最短请求**：`GET /api/channel/next` 要么立刻拿到一个作业，要么在
//!   `wait` 秒后拿到 `204`。没有长连接需要穿越代理，也就没有「空闲多久算死」的问题。
//! - **上行永远是普通 POST**：响应数据按块 `POST` 回来，一块一个请求。代理想缓冲就缓冲，
//!   想限大小就限大小 —— 每一块都是独立完成的请求，不存在「被中途掐断的长流」。
//! - **失败可见**：客户端进程一重启，两个通道同时在 `wait` 上消失，网关下一次投递
//!   立刻拿到 `Offline`（不是等超时），运维当场就看到「通道离线」。
//!
//! 代价是每块一次请求的开销、以及「响应状态行」要单独回传（`…/head`）。前者对模型
//! 推理的时延而言可以忽略，后者由一次可选的 `POST` 解决（不发就按 200 处理）。
//!
//! # 形状
//!
//! ```text
//! 通道客户端（内网机器）                网关
//!   GET /api/channel/next?wait=20  ──►  登记为等待者（FIFO）
//!                                  ◄──  200 {job_id, protocol, path, headers, body, stream}
//!   POST …/reply/:id/head          ──►  记录状态行（可选；缺省 200）
//!   POST …/reply/:id/chunk         ──►  追加响应字节（可多次）
//!   POST …/reply/:id/end           ──►  关闭响应流（网关看到 EOF）
//! ```
//!
//! 凭据：客户端用的是 operator 上架该模型时填的那把密钥，也就是某条 `keys.encrypted_key`
//! 的明文（`status='on'` 的行）。校验时逐行解密比对 —— 与用户 API Key（`api_keys` 表）
//! 是**两套**凭据，所以通道端点不复用 `AuthUser`。

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::{FromRequestParts, Path, Query, State};
use axum::http::request::Parts;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;
use tokio::sync::{mpsc, OwnedSemaphorePermit, Semaphore};

use crate::routes::{ApiErr, AppState};

/// 全通道共用的并发闸（许可数）。
///
/// **不是每通道 2 个**：两个部署环境（公共版 / 企业版）指向的是**同一台物理模型机**，
/// 那台机器的并发能力是全局资源 —— 按通道各给 2 个，两边同时打满就是 4 路并发打到
/// 同一台机器上。所以这里是**一个**信号量，所有 token 共用。
const CHANNEL_CONCURRENCY: usize = 2;

/// 长轮询默认等待秒数。
const DEFAULT_WAIT_SECS: u64 = 20;

/// 长轮询等待秒数上限（也是 `wait` 的钳制上界）。
const MAX_WAIT_SECS: u64 = 60;

/// 作业交接后，等待客户端回 `head`（或第一块数据）的时限。
///
/// 与 HTTP 上游的总时限同口径：一次调用最多等这么久，之后按传输失败处理。
const HEAD_TIMEOUT: Duration = crate::routes::UPSTREAM_TIMEOUT;

/// 非流式：整段响应体的时限（同样与 `UPSTREAM_TIMEOUT` 同口径）。
const BODY_TIMEOUT: Duration = crate::routes::UPSTREAM_TIMEOUT;

/// 流式：两块数据之间的**静默**上限（与流式出站客户端的 `read_timeout` 同口径）。
///
/// 有进展的长流不会被打断 —— 只有客户端真的不发字节了才算死。
const STREAM_IDLE_TIMEOUT: Duration = crate::routes::UPSTREAM_TIMEOUT;

/// 作业回传队列的容量。
///
/// 满了就反压：客户端那一侧的 `POST` 会等网关读走一块。这样一块大的响应体不会
/// 在网关内存里无限堆叠。
const JOB_QUEUE: usize = 16;

/// `channel://` 前缀：网关据此决定不走 HTTP。
pub fn is_channel_url(url: &str) -> bool {
    url.starts_with("channel://")
}

/// 通道投递失败：三种成因在网关侧的处理**不同**，不能折叠成一个错误。
#[derive(Debug, PartialEq, Eq)]
pub enum ChanError {
    /// 该通道当前没有客户端挂着 —— 立刻返回，绝不等到超时。
    Offline,
    /// 全通道并发闸已满（两个部署环境打的是同一台物理模型机）。
    Busy,
    /// 有客户端接了活，但响应没到（交接后无响应 / 体超时 / 流静默超时）。
    Transport,
}

/// 一次已交接给客户端的作业：网关这一侧拿到的响应句柄。
///
/// 状态行在 `dispatch` 返回前就已确定（`head` 或第一块数据），所以网关的成功/失败分流
/// 与 HTTP 上游完全同构；体则按需整段读（非流式）或变成字节流（流式）。
pub struct ChannelResponse {
    status: StatusCode,
    /// 定状态行时已经收到的那一块（不能丢，否则流式会缺第一块）。
    first: Option<Bytes>,
    rx: mpsc::Receiver<ChanEvent>,
    /// 与响应同寿：它一 drop，作业注销、全局许可释放。
    _job: JobGuard,
}

impl ChannelResponse {
    pub fn status(&self) -> StatusCode {
        self.status
    }

    /// 整段响应体（非流式）。超时或流被回收 ⇒ `Transport`。
    pub async fn into_bytes(mut self) -> Result<Vec<u8>, ChanError> {
        let mut out = Vec::new();
        if let Some(b) = self.first.take() {
            out.extend_from_slice(&b);
        }
        let deadline = tokio::time::Instant::now() + BODY_TIMEOUT;
        loop {
            let left = deadline.saturating_duration_since(tokio::time::Instant::now());
            if left.is_zero() {
                return Err(ChanError::Transport);
            }
            match tokio::time::timeout(left, self.rx.recv()).await {
                Err(_) => return Err(ChanError::Transport),
                Ok(None) => return Ok(out),
                Ok(Some(ChanEvent::Chunk(b))) => out.extend_from_slice(&b),
                // 重复的 head（客户端多发了一次）对体没有影响
                Ok(Some(ChanEvent::Head { .. })) => {}
            }
        }
    }

    /// 响应体字节流（流式）。每两块之间受 `STREAM_IDLE_TIMEOUT` 约束。
    pub fn into_stream(self) -> crate::gateway::SseStream {
        let ChannelResponse {
            first,
            mut rx,
            _job,
            ..
        } = self;
        let s = async_stream::stream! {
            // 把作业守卫绑在流的生命周期上：流被 drop（客户端断开）⇒ 作业注销、许可释放
            let _job = _job;
            if let Some(b) = first {
                yield Ok(b);
            }
            loop {
                match tokio::time::timeout(STREAM_IDLE_TIMEOUT, rx.recv()).await {
                    Ok(Some(ChanEvent::Chunk(b))) => yield Ok(b),
                    Ok(Some(ChanEvent::Head { .. })) => continue,
                    Ok(None) => break,
                    Err(_) => {
                        yield Err(std::io::Error::other(
                            "通道响应超时（客户端长时间未回传数据）",
                        ));
                        break;
                    }
                }
            }
        };
        Box::pin(s)
    }
}

/// 通道注册表：按凭据（token）分桶，每桶一个 FIFO 等待队列 + 一份在飞作业表。
pub struct ChannelHub {
    inner: Mutex<HashMap<String, TokenState>>,
    /// 所有通道共用的并发闸（见 `CHANNEL_CONCURRENCY`）。
    gate: Arc<Semaphore>,
}

#[derive(Default)]
struct TokenState {
    /// 挂在这个通道上的长轮询客户端（FIFO：先挂的先接活）。
    waiters: VecDeque<mpsc::Sender<Offer>>,
    /// 在飞作业。**按 token 分桶**存放 ⇒ 别的 token 拿着这个 job id 也查不到（404）。
    jobs: HashMap<String, Job>,
}

struct Job {
    tx: mpsc::Sender<ChanEvent>,
}

/// 客户端 → 网关的回传事件。
enum ChanEvent {
    /// 状态行（可选：不发就按 200 处理）。
    Head { status: u16 },
    /// 一块响应字节。
    Chunk(Bytes),
}

/// 网关 → 客户端的一件活。
struct Offer {
    job_id: String,
    protocol: String,
    path: String,
    headers: Vec<(String, String)>,
    body: String,
    stream: bool,
}

/// 作业守卫：响应对象活着 ⇒ 作业在册、许可在手；响应对象被 drop ⇒ 两者一起回收。
struct JobGuard {
    hub: Arc<ChannelHub>,
    token: String,
    job_id: String,
    _permit: OwnedSemaphorePermit,
}

impl Drop for JobGuard {
    fn drop(&mut self) {
        let mut m = self.hub.lock();
        if let Some(s) = m.get_mut(&self.token) {
            s.jobs.remove(&self.job_id);
        }
    }
}

impl ChannelHub {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(HashMap::new()),
            gate: Arc::new(Semaphore::new(CHANNEL_CONCURRENCY)),
        }
    }

    /// 锁中毒不该把通道整个带倒（作业表只是内存登记，没有「半写」状态需要救）。
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, TokenState>> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// 登记一个长轮询客户端。返回事件接收端与「注销用」的发送端副本。
    fn park(&self, token: &str) -> (mpsc::Receiver<Offer>, mpsc::Sender<Offer>) {
        let (tx, rx) = mpsc::channel(1);
        self.lock()
            .entry(token.to_string())
            .or_default()
            .waiters
            .push_back(tx.clone());
        (rx, tx)
    }

    /// 长轮询结束（拿到活或等满 `wait`）后把自己摘掉。
    fn unpark(&self, token: &str, tx: &mpsc::Sender<Offer>) {
        let mut m = self.lock();
        if let Some(s) = m.get_mut(token) {
            s.waiters.retain(|w| !w.same_channel(tx));
        }
    }

    /// 并发闸拿不到许可时把等待者放回队首，FIFO 顺序不变。
    fn push_front(&self, token: &str, waiter: mpsc::Sender<Offer>) {
        self.lock()
            .entry(token.to_string())
            .or_default()
            .waiters
            .push_front(waiter);
    }

    /// 找一个在飞作业的回传通道（只在这个 token 自己的桶里找）。
    fn job(&self, token: &str, job_id: &str) -> Option<mpsc::Sender<ChanEvent>> {
        self.lock()
            .get(token)
            .and_then(|s| s.jobs.get(job_id))
            .map(|j| j.tx.clone())
    }

    /// 结束一个作业：从句柄表里摘掉 ⇒ 发送端 drop ⇒ 网关那侧看到 EOF。
    fn finish(&self, token: &str, job_id: &str) -> bool {
        self.lock()
            .get_mut(token)
            .map(|s| s.jobs.remove(job_id).is_some())
            .unwrap_or(false)
    }
}

impl Default for ChannelHub {
    fn default() -> Self {
        Self::new()
    }
}

/// 把一件活交给该通道上挂着的客户端，并等它把状态行回过来。
///
/// `Offline` / `Busy` 都是**立刻**返回；`Transport` 表示客户端接了活但没回音，
/// 调用方（网关）按传输失败处理。
pub async fn dispatch(
    st: &AppState,
    token: &str,
    protocol: &str,
    path: &str,
    headers: Vec<(String, String)>,
    body: String,
    stream: bool,
) -> Result<ChannelResponse, ChanError> {
    let hub = Arc::clone(&st.channel);
    // 交接失败（客户端刚好走掉）要换下一个等待者重来。请求体可能有上百 MiB，
    // 所以用 `Option` 暂存并在交接失败时**取回**，不 clone。
    let mut headers = Some(headers);
    let mut body = Some(body);
    loop {
        // ① 取队首挂着的客户端；一个都没有 ⇒ Offline（立刻，不等任何超时）
        let waiter = match hub
            .lock()
            .get_mut(token)
            .and_then(|s| s.waiters.pop_front())
        {
            Some(w) => w,
            None => return Err(ChanError::Offline),
        };

        // ② 全通道并发闸：拿不到许可 ⇒ 立刻 Busy（等待者放回队首）
        let permit = match Arc::clone(&hub.gate).try_acquire_owned() {
            Ok(p) => p,
            Err(_) => {
                hub.push_front(token, waiter);
                return Err(ChanError::Busy);
            }
        };

        // ③ 建作业（先登记再交接：客户端可能立刻回 head/chunk）
        let job_id = uuid::Uuid::new_v4().to_string();
        let (tx, mut rx) = mpsc::channel(JOB_QUEUE);
        {
            let mut m = hub.lock();
            m.entry(token.to_string())
                .or_default()
                .jobs
                .insert(job_id.clone(), Job { tx });
        }
        let guard = JobGuard {
            hub: Arc::clone(&hub),
            token: token.to_string(),
            job_id: job_id.clone(),
            _permit: permit,
        };

        // ④ 交接；客户端刚好在等满 `wait` 时走了 ⇒ 取回请求头/体、注销作业，换下一个等待者
        let offer = Offer {
            job_id,
            protocol: protocol.to_string(),
            path: path.to_string(),
            headers: headers.take().expect("请求头在交接时必然还在"),
            body: body.take().expect("请求体在交接时必然还在"),
            stream,
        };
        match waiter.send(offer).await {
            Ok(()) => {}
            Err(mpsc::error::SendError(offer)) => {
                headers = Some(offer.headers);
                body = Some(offer.body);
                drop(guard);
                continue;
            }
        }

        // ⑤ 等状态行（或第一块数据 —— 那等价于 200）
        let mut first = None;
        // 状态行只由「第一条 head」或「第一块数据（等价 200）」定一次，之后的事件都不再改它
        let status = match tokio::time::timeout(HEAD_TIMEOUT, rx.recv()).await {
            Err(_) => return Err(ChanError::Transport),
            // 客户端直接 end（空响应）
            Ok(None) => StatusCode::OK,
            Ok(Some(ChanEvent::Head { status })) => {
                StatusCode::from_u16(status).unwrap_or(StatusCode::OK)
            }
            Ok(Some(ChanEvent::Chunk(b))) => {
                first = Some(b);
                StatusCode::OK
            }
        };
        return Ok(ChannelResponse {
            status,
            first,
            rx,
            _job: guard,
        });
    }
}

/// 通道凭据（`Authorization: Bearer` 或 `x-api-key`，与网关入站同一条规则）。
pub struct ChannelToken(pub String);

#[axum::async_trait]
impl FromRequestParts<AppState> for ChannelToken {
    type Rejection = ApiErr;

    async fn from_request_parts(parts: &mut Parts, st: &AppState) -> Result<Self, Self::Rejection> {
        let token = crate::routes::presented_key(parts).ok_or_else(unauthorized)?;
        if !token_is_live(st, token) {
            return Err(unauthorized());
        }
        Ok(ChannelToken(token.to_string()))
    }
}

/// 这把 token 是不是某条 `status='on'` 的 `keys.encrypted_key` 的明文。
///
/// 解密本身仍走 `gateway::decrypt_key`（唯一一处解密逻辑），这里只负责「逐行取明文、比对」。
fn token_is_live(st: &AppState, token: &str) -> bool {
    let keys = {
        let Ok(conn) = st.db.lock() else {
            return false;
        };
        match crate::dao::all_live_keys(&conn) {
            Ok(keys) => keys,
            Err(e) => {
                log::error!("通道凭据校验读取 keys 失败: {e}");
                return false;
            }
        }
    };
    keys.iter()
        .any(|k| match crate::gateway::decrypt_key(st, k) {
            Some(plain) => ct_eq(plain.as_bytes(), token.as_bytes()),
            None => false,
        })
}

/// 常量时间比较：比的是「完整读过两侧」，不是在第一个不同字节处提前返回。
fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// 通道端点的两条错误文案刻意写成**语言中性**（英文正文 ＋ 状态码区分）：它们的读者
/// 只有通道客户端，界面用户看不到 —— 与 `routes/github_oauth.rs` 同一条契约（消费方是
/// 自带本地化的客户端），因此不占用语言包的键，也不进后端中文文案词表。
fn unauthorized() -> ApiErr {
    crate::gateway::err_json(StatusCode::UNAUTHORIZED, "invalid channel credential")
}

/// 未知 / 已结束的作业：**不区分**「不存在」与「不是你这条 token 的」。
fn job_gone() -> ApiErr {
    crate::gateway::err_json(StatusCode::NOT_FOUND, "unknown or finished job")
}

/// `GET /api/channel/next?wait=<秒>`：客户端在这里挂住等活。
#[derive(Deserialize)]
pub struct NextQuery {
    wait: Option<u64>,
}

pub async fn next(
    State(st): State<AppState>,
    ChannelToken(token): ChannelToken,
    Query(q): Query<NextQuery>,
) -> Response {
    let wait = q.wait.unwrap_or(DEFAULT_WAIT_SECS).clamp(1, MAX_WAIT_SECS);
    let (mut rx, tx) = st.channel.park(&token);
    let offer = match tokio::time::timeout(Duration::from_secs(wait), rx.recv()).await {
        Ok(Some(o)) => Some(o),
        Ok(None) => None,
        // 超时与交接撞在同一刻：再取一次不阻塞的接收，别把刚发来的作业丢掉
        Err(_) => rx.try_recv().ok(),
    };
    st.channel.unpark(&token, &tx);
    match offer {
        Some(o) => {
            let headers: BTreeMap<String, String> = o.headers.into_iter().collect();
            (
                StatusCode::OK,
                Json(serde_json::json!({
                    "job_id": o.job_id,
                    "protocol": o.protocol,
                    "path": o.path,
                    "headers": headers,
                    "body": o.body,
                    "stream": o.stream,
                })),
            )
                .into_response()
        }
        None => StatusCode::NO_CONTENT.into_response(),
    }
}

/// `POST /api/channel/reply/:job_id/head`：状态行（可选；不发按 200 处理）。
///
/// `content_type` 是客户端带过来的元数据，网关用不到（两条路径各自定自己的响应类型），
/// serde 默认忽略未知字段，故这里只取 `status`。
#[derive(Deserialize)]
pub struct ReplyHead {
    status: u16,
}

pub async fn reply_head(
    State(st): State<AppState>,
    ChannelToken(token): ChannelToken,
    Path(job_id): Path<String>,
    Json(h): Json<ReplyHead>,
) -> Result<StatusCode, ApiErr> {
    let Some(tx) = st.channel.job(&token, &job_id) else {
        return Err(job_gone());
    };
    match tx.send(ChanEvent::Head { status: h.status }).await {
        Ok(()) => Ok(StatusCode::OK),
        // 接收端已走（网关放弃了这个作业）
        Err(_) => Err(job_gone()),
    }
}

/// `POST /api/channel/reply/:job_id/chunk`：追加一块响应字节（可多次调用）。
pub async fn reply_chunk(
    State(st): State<AppState>,
    ChannelToken(token): ChannelToken,
    Path(job_id): Path<String>,
    bytes: Bytes,
) -> Result<StatusCode, ApiErr> {
    let Some(tx) = st.channel.job(&token, &job_id) else {
        return Err(job_gone());
    };
    match tx.send(ChanEvent::Chunk(bytes)).await {
        Ok(()) => Ok(StatusCode::OK),
        Err(_) => Err(job_gone()),
    }
}

/// `POST /api/channel/reply/:job_id/end`：收尾 —— 关掉响应流，网关那侧看到 EOF。
pub async fn reply_end(
    State(st): State<AppState>,
    ChannelToken(token): ChannelToken,
    Path(job_id): Path<String>,
) -> Result<StatusCode, ApiErr> {
    if st.channel.finish(&token, &job_id) {
        Ok(StatusCode::OK)
    } else {
        Err(job_gone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routes::router;
    use axum::body::Body;
    use axum::http::Request;
    use futures_util::StreamExt;
    use std::sync::atomic::{AtomicBool, Ordering};
    use tower::util::ServiceExt;

    const TOKEN: &str = "chan-secret-token";
    const REQ: &str = r#"{"model":"test-model","messages":[{"role":"user","content":"hi"}]}"#;

    /// 一份带 `channel://` plan 与一把通道凭据 key 的状态。
    fn test_state(tag: &str) -> AppState {
        let p = std::env::temp_dir().join(format!("atp_chan_{}_{}.db", std::process::id(), tag));
        let _ = std::fs::remove_file(&p);
        let conn = crate::db::open(p.to_str().unwrap()).expect("open tmp db");
        crate::db::seed_test_users(&conn).expect("seed test users");
        // demo 的注册时间拨到赠送窗口外 ⇒ 余额扣减确定（同 gateway 测试）
        conn.execute(
            "UPDATE users SET created_at = '2020-01-01 00:00:00' WHERE id = 1",
            [],
        )
        .unwrap();
        let mut cfg = crate::config::Config::load("config/config.example.toml").unwrap();
        cfg.plans.push(crate::config::Plan {
            id: "channel-test".to_string(),
            provider: "test".to_string(),
            name: String::new(),
            type_: "paygo".to_string(),
            interactive_only: false,
            endpoints: vec![crate::config::Endpoint {
                protocol: "openai_chat".to_string(),
                base_url: "channel://test".to_string(),
            }],
        });
        crate::db::seed_models(&conn, &cfg).expect("seed models");
        let crypto = crate::crypto::Crypto::new([9u8; 32]);
        let st = AppState::new(conn, Arc::new(cfg), crypto);
        {
            let conn = st.db.lock().unwrap();
            // 计价门要求 (provider, model) 在目录里取得到价
            conn.execute(
                "INSERT OR REPLACE INTO models (provider, model, currency, input_per_m, output_per_m) \
                 VALUES ('test', 'test-model', 'USD', 10.0, 20.0)",
                [],
            )
            .unwrap();
            // 分享者（key 的属主）
            conn.execute(
                "INSERT OR IGNORE INTO users (id, email, password_hash, name, role) \
                 VALUES (2, 'owner_chan@t.local', 'x', '分享者', 'user')",
                [],
            )
            .unwrap();
            conn.execute(
                "INSERT OR IGNORE INTO quotas (user_id, balance) VALUES (2, 0)",
                [],
            )
            .unwrap();
        }
        // 上游 key：明文就是通道凭据（operator 上架该模型时填的那把）
        let encrypted = st.crypto.encrypt(TOKEN.as_bytes()).unwrap();
        {
            let conn = st.db.lock().unwrap();
            conn.execute(
                "INSERT INTO keys (id, provider, plan, model, status, owner_id, encrypted_key, quota, used) \
                 VALUES (901, 'test', 'channel-test', 'test-model', 'on', 2, ?1, 1000, 0)",
                rusqlite::params![encrypted],
            )
            .unwrap();
        }
        st
    }

    /// 走一遍真实的 axum 路由（与生产同一张表）。
    async fn send(
        st: AppState,
        method: &str,
        uri: &str,
        body: Option<&str>,
        token: Option<&str>,
    ) -> (StatusCode, Vec<u8>) {
        let mut b = Request::builder().method(method).uri(uri);
        if body.is_some() {
            b = b.header("content-type", "application/json");
        }
        if let Some(t) = token {
            b = b.header("authorization", format!("Bearer {t}"));
        }
        let req = b
            .body(match body {
                Some(s) => Body::from(s.to_string()),
                None => Body::empty(),
            })
            .unwrap();
        let resp = router().with_state(st).oneshot(req).await.unwrap();
        let status = resp.status();
        let bytes = axum::body::to_bytes(resp.into_body(), 8 * 1024 * 1024)
            .await
            .unwrap()
            .to_vec();
        (status, bytes)
    }

    async fn login_key(st: AppState) -> String {
        let (_, body) = send(
            st,
            "POST",
            "/api/auth/login",
            Some(r#"{"email":"demo@aitokenpool.local","password":"demo1234"}"#),
            None,
        )
        .await;
        let v: serde_json::Value = serde_json::from_slice(&body).unwrap();
        v["api_key"].as_str().unwrap().to_string()
    }

    /// 等到有客户端真的挂上（而不是靠一个固定的 sleep 猜调度）。
    async fn wait_until_parked(st: &AppState, token: &str) {
        for _ in 0..400 {
            let parked = {
                let m = st.channel.lock();
                m.get(token).map(|s| !s.waiters.is_empty()).unwrap_or(false)
            };
            if parked {
                return;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        panic!("通道客户端没有在 2s 内挂上");
    }

    async fn gateway_call(st: AppState, key: &str, stream: bool) -> (StatusCode, Vec<u8>) {
        let body = if stream {
            r#"{"model":"test-model","stream":true,"messages":[{"role":"user","content":"hi"}]}"#
        } else {
            REQ
        };
        send(st, "POST", "/v1/chat/completions", Some(body), Some(key)).await
    }

    /// ① 没有客户端挂着 ⇒ Offline，而且**立刻**（不是等满某个超时）。
    #[tokio::test]
    async fn offline_returns_immediately() {
        let st = test_state("offline");
        let started = std::time::Instant::now();
        let out = tokio::time::timeout(
            Duration::from_millis(200),
            dispatch(
                &st,
                TOKEN,
                "openai_chat",
                "/chat/completions",
                vec![],
                "{}".to_string(),
                false,
            ),
        )
        .await;
        assert!(out.is_ok(), "Offline 必须立刻返回，实际走成了超时");
        match out.unwrap() {
            Err(ChanError::Offline) => {}
            Err(e) => panic!("期望 Offline，实际 {e:?}"),
            Ok(_) => panic!("期望 Offline，实际投递成功（不该有客户端）"),
        }
        assert!(
            started.elapsed() < Duration::from_millis(200),
            "Offline 用掉了 {:?}",
            started.elapsed()
        );
    }

    /// ② 非流式往返：客户端拿到的就是网关本来会发给上游的东西，回传的字节原样回到调用方。
    #[tokio::test]
    async fn non_streaming_round_trip() {
        let st = test_state("roundtrip");
        let key = login_key(st.clone()).await;
        let response = br#"{"id":"cmpl-1","object":"chat.completion","choices":[]}"#;

        let client_state = st.clone();
        let client = tokio::spawn(async move {
            let (status, body) = send(
                client_state.clone(),
                "GET",
                "/api/channel/next?wait=20",
                None,
                Some(TOKEN),
            )
            .await;
            assert_eq!(status, StatusCode::OK, "长轮询应当拿到作业");
            let job: serde_json::Value = serde_json::from_slice(&body).unwrap();
            let job_id = job["job_id"].as_str().unwrap().to_string();
            assert_eq!(job["protocol"], "openai_chat");
            assert_eq!(job["path"], "/chat/completions");
            assert_eq!(job["stream"], false);
            // body 是**网关已经改写好**的最终请求体（同协议、非流式 ⇒ 与入站一字不差）
            assert_eq!(job["body"], REQ);
            // headers 就是网关本来会发往上游的那几个头
            assert_eq!(job["headers"]["authorization"], format!("Bearer {TOKEN}"));
            assert_eq!(job["headers"]["content-type"], "application/json");

            let (s, _) = send(
                client_state.clone(),
                "POST",
                &format!("/api/channel/reply/{job_id}/head"),
                Some(r#"{"status":200,"content_type":"application/json"}"#),
                Some(TOKEN),
            )
            .await;
            assert_eq!(s, StatusCode::OK);
            let (s, _) = send(
                client_state.clone(),
                "POST",
                &format!("/api/channel/reply/{job_id}/chunk"),
                Some(std::str::from_utf8(response).unwrap()),
                Some(TOKEN),
            )
            .await;
            assert_eq!(s, StatusCode::OK);
            let (s, _) = send(
                client_state.clone(),
                "POST",
                &format!("/api/channel/reply/{job_id}/end"),
                None,
                Some(TOKEN),
            )
            .await;
            assert_eq!(s, StatusCode::OK);
            job_id
        });

        wait_until_parked(&st, TOKEN).await;
        let (status, bytes) = gateway_call(st.clone(), &key, false).await;
        let job_id = client.await.unwrap();
        assert!(
            uuid::Uuid::parse_str(&job_id).is_ok(),
            "job_id 应当是 uuid: {job_id}"
        );
        assert_eq!(
            status,
            StatusCode::OK,
            "body: {}",
            String::from_utf8_lossy(&bytes)
        );
        assert_eq!(bytes, response.to_vec(), "回传的字节必须原样到达调用方");
    }

    /// ③ 流式往返：第一块在客户端发完之前就到网关，全部拼起来与客户端发的一致。
    #[tokio::test]
    async fn streaming_round_trip_arrives_incrementally() {
        let st = test_state("stream");
        let key = login_key(st.clone()).await;
        let parts = ["event: a\n\n", "event: b\n\n", "event: c\n\n"];
        let ended = Arc::new(AtomicBool::new(false));

        let client_state = st.clone();
        let client_ended = Arc::clone(&ended);
        let client = tokio::spawn(async move {
            let (status, body) = send(
                client_state.clone(),
                "GET",
                "/api/channel/next?wait=20",
                None,
                Some(TOKEN),
            )
            .await;
            assert_eq!(status, StatusCode::OK);
            let job: serde_json::Value = serde_json::from_slice(&body).unwrap();
            let job_id = job["job_id"].as_str().unwrap().to_string();
            assert_eq!(job["stream"], true, "流式请求要告诉客户端它是流式");
            assert_eq!(job["path"], "/chat/completions");
            // 网关为 openai_chat 出站补了 usage 上报开关：客户端拿到的仍是最终请求体
            let up: serde_json::Value =
                serde_json::from_str(job["body"].as_str().unwrap()).unwrap();
            assert_eq!(up["stream_options"]["include_usage"], true);

            let (s, _) = send(
                client_state.clone(),
                "POST",
                &format!("/api/channel/reply/{job_id}/head"),
                Some(r#"{"status":200,"content_type":"text/event-stream"}"#),
                Some(TOKEN),
            )
            .await;
            assert_eq!(s, StatusCode::OK);
            let (s, _) = send(
                client_state.clone(),
                "POST",
                &format!("/api/channel/reply/{job_id}/chunk"),
                Some(parts[0]),
                Some(TOKEN),
            )
            .await;
            assert_eq!(s, StatusCode::OK);
            // 让第一块先单独到达网关，再发后面的
            tokio::time::sleep(Duration::from_millis(100)).await;
            for p in &parts[1..] {
                let (s, _) = send(
                    client_state.clone(),
                    "POST",
                    &format!("/api/channel/reply/{job_id}/chunk"),
                    Some(p),
                    Some(TOKEN),
                )
                .await;
                assert_eq!(s, StatusCode::OK);
            }
            let (s, _) = send(
                client_state.clone(),
                "POST",
                &format!("/api/channel/reply/{job_id}/end"),
                None,
                Some(TOKEN),
            )
            .await;
            assert_eq!(s, StatusCode::OK);
            client_ended.store(true, Ordering::SeqCst);
        });

        wait_until_parked(&st, TOKEN).await;
        let body =
            r#"{"model":"test-model","stream":true,"messages":[{"role":"user","content":"hi"}]}"#;
        let resp = router()
            .with_state(st.clone())
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/v1/chat/completions")
                    .header("content-type", "application/json")
                    .header("authorization", format!("Bearer {key}"))
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        assert_eq!(resp.headers()["content-type"], "text/event-stream");

        let mut stream = resp.into_body().into_data_stream();
        let first = stream.next().await.expect("应当有第一块").unwrap();
        assert_eq!(&first[..], parts[0].as_bytes(), "第一块应当单独先到");
        assert!(
            !ended.load(Ordering::SeqCst),
            "第一块到达时客户端还没 end ⇒ 证明是增量到达而不是攒完再发"
        );
        let mut rest = Vec::new();
        while let Some(frame) = stream.next().await {
            rest.extend_from_slice(&frame.unwrap());
        }
        let full = format!(
            "{}{}",
            String::from_utf8_lossy(&first),
            String::from_utf8_lossy(&rest)
        );
        assert_eq!(full, parts.join(""));
        client.await.unwrap();
    }

    /// ④ 错 token ⇒ 401，且**不消耗**真通道上已经挂着的位子。
    #[tokio::test]
    async fn bad_token_is_rejected_without_taking_a_slot() {
        let st = test_state("badtoken");

        let client_state = st.clone();
        let client = tokio::spawn(async move {
            let (status, body) = send(
                client_state.clone(),
                "GET",
                "/api/channel/next?wait=20",
                None,
                Some(TOKEN),
            )
            .await;
            assert_eq!(status, StatusCode::OK, "真 token 必须拿到作业");
            let job: serde_json::Value = serde_json::from_slice(&body).unwrap();
            let job_id = job["job_id"].as_str().unwrap().to_string();
            let (s, _) = send(
                client_state.clone(),
                "POST",
                &format!("/api/channel/reply/{job_id}/head"),
                Some(r#"{"status":200}"#),
                Some(TOKEN),
            )
            .await;
            assert_eq!(s, StatusCode::OK);
            let (s, _) = send(
                client_state.clone(),
                "POST",
                &format!("/api/channel/reply/{job_id}/end"),
                None,
                Some(TOKEN),
            )
            .await;
            assert_eq!(s, StatusCode::OK);
        });

        wait_until_parked(&st, TOKEN).await;
        let (status, _) = send(
            st.clone(),
            "GET",
            "/api/channel/next?wait=1",
            None,
            Some("wrong-token"),
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "错 token 必须 401");
        let parked = {
            let m = st.channel.lock();
            m.get(TOKEN).map(|s| s.waiters.len()).unwrap_or(0)
        };
        assert_eq!(parked, 1, "错 token 的请求不得消耗真通道的挂起位");

        // 真 token 的位子还在 ⇒ 这次投递能交接出去
        let resp = dispatch(
            &st,
            TOKEN,
            "openai_chat",
            "/chat/completions",
            vec![],
            "{}".to_string(),
            false,
        )
        .await
        .expect("真 token 应当能拿到挂着的客户端");
        assert_eq!(resp.status(), StatusCode::OK);
        assert!(resp.into_bytes().await.unwrap().is_empty());
        client.await.unwrap();
    }

    /// ⑤ 未知作业 id：三个回传端点一律 404。
    #[tokio::test]
    async fn unknown_job_id_is_404_on_every_reply_endpoint() {
        let st = test_state("unknownjob");
        let missing = "00000000-0000-4000-8000-000000000000";
        for (suffix, body) in [
            ("head", Some(r#"{"status":200}"#)),
            ("chunk", Some("x")),
            ("end", None),
        ] {
            let uri = format!("/api/channel/reply/{missing}/{suffix}");
            let (status, _) = send(st.clone(), "POST", &uri, body, Some(TOKEN)).await;
            assert_eq!(status, StatusCode::NOT_FOUND, "{suffix} 必须 404");
        }
    }
}
