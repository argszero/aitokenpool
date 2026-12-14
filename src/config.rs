//! 配置结构（与 config/config.example.toml 一一对应）
//!
//! 设计约定（见 config/config.example.toml 注释）：
//! - providers / plans / 点数规则是「人手工维护」的配置，需可读、可注释；
//! - 模型目录在 config.toml [[models]]（2026-08-20 rant：唯一真源，替代 json + overrides）。
//!
//! P0-A（rant 2026-08-17T22:21:52）：服务骨架 + 配置加载

use serde::{Deserialize, Serialize};

fn default_addr() -> String {
    "0.0.0.0:8080".to_string()
}
fn default_db_path() -> String {
    "data/aitokenpool.db".to_string()
}
/// 对外可达地址缺省（dev 默认；与 addr 解耦——addr 是监听地址，public_url 是对外地址）
fn default_public_url() -> String {
    "http://localhost:8080".to_string()
}

/// 服务（监听 / 数据库路径 / 主密钥 / 对外地址）——config.example.toml 可缺省，走默认值
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Server {
    #[serde(default = "default_addr")]
    pub addr: String,
    #[serde(default = "default_db_path")]
    pub db_path: String,
    /// 上游 key 主密钥（hex 32 字节；P0-C 起生效；env ATP_MASTER_KEY 优先级更高）
    #[serde(default)]
    pub master_key: String,
    /// 平台对外网关地址（不含 /v1 等路径），供前端「接入方式」端点展示；
    /// 生产设置真实域名（如 https://gateway.example.com）；缺省 http://localhost:8080
    #[serde(default = "default_public_url")]
    pub public_url: String,
}

impl Default for Server {
    fn default() -> Self {
        Server {
            addr: default_addr(),
            db_path: default_db_path(),
            master_key: String::new(),
            public_url: default_public_url(),
        }
    }
}

/// 邮件服务（注册验证码，rant 2026-08-19T14:36:19 方案 B）。
/// 未配置（smtp_host 为空）时进入 dev 模式：验证码打印到日志/响应，便于本地测试；
/// 生产部署必须配置 SMTP，否则注册验证码不真正送达（安全风险由部署方承担）。
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mail {
    #[serde(default)]
    pub smtp_host: String,
    #[serde(default = "default_smtp_port")]
    pub smtp_port: u16,
    #[serde(default)]
    pub smtp_user: String,
    #[serde(default)]
    pub smtp_password: String,
    #[serde(default)]
    pub from: String,
    #[serde(default)]
    pub from_name: String,
    #[serde(default)]
    pub verify_subject: String,
}

/// SMTP 端口的缺省值：**由 `mail.rs` 选用的传输模式决定** ——
/// `SmtpTransport::relay` = implicit TLS ⇒ 465（`lettre` 的 `SUBMISSIONS_PORT`）。
/// 填 587（STARTTLS 口）会在连接后立即对 587 做 TLS 握手 ⇒ rustls `InvalidContentType`
/// （2026-08-20 实测，详见 `src/mail.rs` 文件头）。
/// `config.example.toml` 里的同一个值由 `smtp_port_gate.rs` 守着，两者必须一致。
fn default_smtp_port() -> u16 {
    465
}

impl Mail {
    /// 是否配置了真实 SMTP（生产模式）
    pub fn configured(&self) -> bool {
        !self.smtp_host.is_empty()
    }
}

// ---- 日志（rant 2026-08-19T20:54:26：文件输出 + 大小滚动 + 自动清理）----

fn default_log_dir() -> String {
    "logs".to_string()
}
fn default_log_level() -> String {
    "info".to_string()
}
fn default_log_file_pattern() -> String {
    "aitokenpool.{}.log".to_string()
}
fn default_log_max_file_size() -> u64 {
    10_000_000
}
fn default_log_max_backups() -> u32 {
    7
}

/// 日志配置（[log] 段，随统一数据目录；文件在 <data-dir>/<dir>/，stdout 双写）
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Log {
    /// 相对数据目录的日志目录（默认 "logs"）
    #[serde(default = "default_log_dir")]
    pub dir: String,
    /// trace | debug | info | warn | error | off（默认 info）
    #[serde(default = "default_log_level")]
    pub level: String,
    /// 滚动文件命名（含 {} 占位符，如 "aitokenpool.{}.log"）
    #[serde(default = "default_log_file_pattern")]
    pub file_pattern: String,
    /// 触发滚动的单文件大小（bytes，默认 10MB）
    #[serde(default = "default_log_max_file_size")]
    pub max_file_size: u64,
    /// 保留的滚动文件数（自动删除更旧，默认 7）
    #[serde(default = "default_log_max_backups")]
    pub max_backups: u32,
}

impl Default for Log {
    fn default() -> Self {
        Log {
            dir: default_log_dir(),
            level: default_log_level(),
            file_pattern: default_log_file_pattern(),
            max_file_size: default_log_max_file_size(),
            max_backups: default_log_max_backups(),
        }
    }
}

// ---- 交易明细归档（rant 2026-10-09T12:28:58：明细写可滚动、有保留期的 JSONL）----

fn default_archive_enabled() -> bool {
    true
}
fn default_archive_dir() -> String {
    "archive".to_string()
}
fn default_archive_max_file_size() -> u64 {
    50_000_000
}
fn default_archive_max_files() -> u32 {
    10
}
fn default_archive_batch() -> i64 {
    2_000
}
fn default_archive_interval_secs() -> u64 {
    60
}

/// 交易明细归档（[archive] 段，rant 2026-10-09T12:28:58 验收项 2）。
///
/// `transactions` 表只增不减会让 SQLite 无限膨胀（dev 实测 97.3 万行、`COUNT(*)` 23.7s）。
/// 明细落到 `archive::Archive` 管理的可滚动 JSONL（保留期 = `max_files` × `max_file_size`），
/// SQLite 侧只留保留窗口内的明细与汇总（见 [`Rollup`]）—— 归档的价值在于明细被折叠、删除后仍有原件。
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Archive {
    /// 是否启用（默认 true）
    #[serde(default = "default_archive_enabled")]
    pub enabled: bool,
    /// 归档目录（相对数据目录，默认 "archive"）
    #[serde(default = "default_archive_dir")]
    pub dir: String,
    /// 单文件滚动阈值（bytes，默认 50MB）
    #[serde(default = "default_archive_max_file_size")]
    pub max_file_size: u64,
    /// 保留的归档文件数（更旧的删除，默认 10）
    #[serde(default = "default_archive_max_files")]
    pub max_files: u32,
    /// 每轮最多归档多少行（越小 → 单次持库时间越短，默认 2000）
    #[serde(default = "default_archive_batch")]
    pub batch: i64,
    /// 归档扫描间隔（秒，默认 60；最小 1）
    #[serde(default = "default_archive_interval_secs")]
    pub interval_secs: u64,
}

impl Default for Archive {
    fn default() -> Self {
        Archive {
            enabled: default_archive_enabled(),
            dir: default_archive_dir(),
            max_file_size: default_archive_max_file_size(),
            max_files: default_archive_max_files(),
            batch: default_archive_batch(),
            interval_secs: default_archive_interval_secs(),
        }
    }
}

// ---- 用量明细保留（rant 2026-10-09T12:28:58 的独立余项：第二张只增不减的明细表）----

fn default_usage_retention_enabled() -> bool {
    true
}
fn default_usage_retention_batch() -> i64 {
    2_000
}
fn default_usage_retention_interval_secs() -> u64 {
    60
}

/// 用量明细保留（[usage_retention] 段）。
///
/// `usage_records` 是同一笔 `settle` 写的**第二张**只增不减的明细表。与 `[rollup]`（交易）
/// 不同，它**不需要折叠** —— 每个读者都是写死的月/日窗口（见 `src/usage_retention.rs`），
/// 所以本段只驱动一件事：**先归档、再按日历窗口删**。归档用 `[archive]` 的参数与目录，
/// 落在 `<archive.dir>/usage/` 子目录里（水位文件同名，靠目录隔离）。
///
/// 保留窗口**没有**配置项：门槛是 `usage_retention::KEEP_SINCE`
/// （`date('now','start of month','-1 month')`，保留本月 ＋ 上月）—— 它是读者的同一套
/// 日历谓词，`usage_retention_gate` 守着「门槛 ≤ 每个读者的下界」。把它做成天数配置
/// 反而会引入「30 天够不够 31 天」的论证负担。
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UsageRetention {
    /// 是否启用（默认 true）
    #[serde(default = "default_usage_retention_enabled")]
    pub enabled: bool,
    /// 每轮最多删多少行（越小 → 单次持库时间越短，默认 2000）
    #[serde(default = "default_usage_retention_batch")]
    pub batch: i64,
    /// 扫描间隔（秒，默认 60；最小 1）
    #[serde(default = "default_usage_retention_interval_secs")]
    pub interval_secs: u64,
}

impl Default for UsageRetention {
    fn default() -> Self {
        UsageRetention {
            enabled: default_usage_retention_enabled(),
            batch: default_usage_retention_batch(),
            interval_secs: default_usage_retention_interval_secs(),
        }
    }
}

// ---- 交易明细汇总（rant 2026-10-09T12:28:58：明细只留汇总）----

fn default_rollup_enabled() -> bool {
    true
}
fn default_rollup_batch() -> i64 {
    2_000
}
fn default_rollup_interval_secs() -> u64 {
    60
}
fn default_rollup_retain_minutes() -> i64 {
    10
}

/// 交易明细汇总（[rollup] 段，rant 2026-10-09T12:28:58 验收项 1）。
///
/// `transactions` 只增不减会让 SQLite 无限膨胀（dev 实测 97.3 万行、`COUNT(*)` 23.7s）。
/// 本段驱动两件合成一件事的动作：**把明细折叠成可加汇总行**（`src/tx_rollup.rs`：维度 =
/// 类型+用户+模型+key+状态+分钟，可加量 = 点数/各 token 的 SUM + 行数），**再删掉**已经折叠且
/// 已归档、又落在保留窗口之外的明细。汇总只折叠**已归档**的明细（`id ≤ [archive] 的水位`），
/// 删除只删**已折叠且已归档**的 —— 于是删掉的行永远有原件（JSONL）与聚合（汇总表）两个落脚处；
/// `[archive]` 关掉时水位 0 ⇒ 不折也不删（fail-closed），这是刻意的。
///
/// 窗口是**明细**的保留窗口（不是汇总的）。默认 **10 分钟**：宿主 2026-10-15 的裁定是「根本没有
/// 查询真实明细的需求」（rant 2026-10-15T16:25:04.530850+08:00），窗口内的明细仍逐条留下，
/// 窗口外的只剩汇总行（与 JSONL 里的原件）—— 而交易页**看得到**那段历史：它读读模型
/// `tx_facts`，窗口外的那部分以**分钟级汇总行**呈现（一行代表 N 条，行自己用 `row_count` 交代）。
/// 取 0 即「明细只留汇总」的极值 —— 折叠追平后 `transactions` 会被清空，交易页上每一行都是
/// 汇总行，**这是刻意的取舍，不是缺陷**。
///
/// 单位是**分钟**（`retain_minutes`）。此前是**天**（`retain_days`，默认 30）—— 那个单位
/// 表达不出「只留 10 分钟」这样的保留策略，而已落地的删除本来就按 `datetime('now', ?)` 算偏移，
/// 分钟是它天然的分辨率。旧键 `retain_days` 仍然**认**（见 [`Rollup::window_minutes`]），
/// 不静默忽略。
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rollup {
    /// 是否启用（默认 true；折叠是「明细只留汇总」的前置，回填 97 万行需要很长时间）
    #[serde(default = "default_rollup_enabled")]
    pub enabled: bool,
    /// 每轮最多折叠多少条**明细**（越小 → 单次持库时间越短，默认 2000）
    #[serde(default = "default_rollup_batch")]
    pub batch: i64,
    /// 折叠扫描间隔（秒，默认 60；最小 1）
    #[serde(default = "default_rollup_interval_secs")]
    pub interval_secs: u64,
    /// 明细的保留窗口（**分钟**，默认 `10`）：早于 `now - retain_minutes` 的**已折叠**明细每轮
    /// 删一批。0 = 不留明细（只留汇总），负数按 0 计。窗口外的明细在交易页上以分钟汇总行呈现
    /// （读模型 `tx_facts`），不丢信息、只是粒度变粗。
    #[serde(default = "default_rollup_retain_minutes")]
    pub retain_minutes: i64,
    /// **已弃用**：保留窗口的旧拼写（**天**）。给出时**优先**于 `retain_minutes`（×1440），
    /// 于是老配置原样可用；新配置请写 `retain_minutes`。
    #[serde(default)]
    pub retain_days: Option<i64>,
}

impl Rollup {
    /// 明细保留窗口的**唯一取值点**（分钟）—— 删除、`detail_since`、启动日志都只经它，
    /// 免得「读哪个字段」有两处答案。旧拼写 `retain_days` 给出时优先（×1440）。
    pub fn window_minutes(&self) -> i64 {
        match self.retain_days {
            Some(days) => days.max(0).saturating_mul(1440),
            None => self.retain_minutes.max(0),
        }
    }
}

impl Default for Rollup {
    fn default() -> Self {
        Rollup {
            enabled: default_rollup_enabled(),
            batch: default_rollup_batch(),
            interval_secs: default_rollup_interval_secs(),
            retain_minutes: default_rollup_retain_minutes(),
            retain_days: None,
        }
    }
}

/// 计费规则（rant 2026-10-16T14:08:13：高峰时段判定要看星期与法定节假日）
///
/// 只影响 `billing::is_peak_hour` 选高峰价还是空闲价：**周末**由代码判定，
/// **法定节假日**靠这张表（口径见 config.example.toml 的 `[billing]`）。
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Billing {
    /// 法定节假日（**北京时间**日期，`YYYY-MM-DD`）：这些日子全天按空闲价计费。
    /// 空表 = 只豁免周末。按官方年度放假安排维护（国务院办公厅每年发布）；
    /// 跨年忘记更新只是不豁免，不会算错价。写错格式（非日期）在启动解析时就报错。
    #[serde(default)]
    pub holidays: Vec<chrono::NaiveDate>,
}

/// GitHub 登录（rant 2026-11-09T14:43:55）：OAuth App 的两个凭据，**仅此两项**。
///
/// 留空 = 未启用：`/api/auth/github/*` 两个端点返回 **503 ＋ 明确说「未启用」**，而不是
/// 500 —— 「没配」是部署状态，不是内部故障。
///
/// ⚠️ 该 OAuth App **必须开启 Device Flow**（GitHub → Settings → Developer settings →
/// OAuth Apps → 该应用 → 勾选 "Enable Device Flow"）。未开启时 GitHub 对
/// `POST /login/device/code` 一律答 `device_flow_disabled`，没有浏览器回调的客户端
///（桌面端 / CLI / agent）就走不通；网页授权码流程不受此开关影响。
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Github {
    #[serde(default)]
    pub client_id: String,
    /// 设备码流程同样要 secret：GitHub 换取 access_token 时要求 client_secret 一并提交
    #[serde(default)]
    pub client_secret: String,
}

impl Github {
    /// 两个凭据都在才算启用。只配一半按**未启用**处理：半份配置换不到 token，
    /// 报「未启用」比让用户对着 github.com 的 400 猜要好。
    pub fn enabled(&self) -> bool {
        !self.client_id.trim().is_empty() && !self.client_secret.trim().is_empty()
    }
}

/// 顶层配置
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub server: Server,
    /// GitHub 登录（可选；客户端凭据留空 = 未启用）
    #[serde(default)]
    pub github: Github,
    /// 邮件服务（可选；未配置时注册验证码走 dev 日志模式）
    #[serde(default)]
    pub mail: Mail,
    /// 日志（rant 2026-08-19T20:54:26：文件输出 + 滚动 + 清理）
    #[serde(default)]
    pub log: Log,
    /// 交易明细归档（rant 2026-10-09T12:28:58：明细写可滚动、有保留期的 JSONL）
    #[serde(default)]
    pub archive: Archive,
    /// 交易明细汇总（rant 2026-10-09T12:28:58：明细只留汇总）
    #[serde(default)]
    pub rollup: Rollup,
    /// 用量明细保留（rant 2026-10-09T12:28:58 的独立余项：第二张只增不减的明细表）
    #[serde(default)]
    pub usage_retention: UsageRetention,
    /// 计费规则（rant 2026-10-16T14:08:13：高峰时段判定要看星期与法定节假日）
    #[serde(default)]
    pub billing: Billing,
    pub points: Points,
    pub providers: Vec<Provider>,
    pub plans: Vec<Plan>,
    /// 模型目录（rant 2026-08-20T10:27:13：唯一真源，替代 models.json + price_overrides 双层）
    #[serde(default)]
    pub models: Vec<Model>,
}

/// 点数规则（账本层的锚）
///
/// 生产代码只读 `anchor_currency` / `points_per_unit`（→ `billing::calc_points`）；
/// `display_name` / `symbol` 只有 config.toml 与下面的 parse 测试在读，接线或删除
/// **尚未裁定** ⇒ 先按**字段**静音，而不是整个结构体：结构体级抑制会把**将来**
/// 新增的字段一并静默，这正是本文件此前那六个属性的问题。
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Points {
    /// 货币锚：USD | CNY
    pub anchor_currency: String,
    /// 1 个单位锚定货币 = 多少「点」
    pub points_per_unit: u32,
    /// 显示名（仅 UI）
    #[allow(dead_code)]
    pub display_name: String,
    /// 符号（仅 UI）
    #[allow(dead_code)]
    pub symbol: String,
}

/// 提供商（一家模型厂商）
///
/// 生产代码只读 `id`（`validate()` 用它校验 plan 的 provider 引用）；`name` / `country`
/// 只有 config.toml 与下面的 parse 测试在读 —— 与 `Points` 那两枚同理，按**字段**静音。
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Provider {
    pub id: String,
    #[allow(dead_code)]
    pub name: String,
    #[allow(dead_code)]
    pub country: String,
}

/// Plan 端点（一个可被路由到的上游端点）
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub id: String,
    pub provider: String,
    /// 显示名（可选）：`config.example.toml` 的 `[[plans]]` 一律不写它 ⇒ `/api/plans` 原样回传
    /// 空串（语言中性标记，后端**不自造**）；显示文案由前端 `planLabel()` 按 `type` 取语言包键
    ///（机制与缘由见 `src/gateway.rs` 的 `plans()`）。
    #[serde(default)]
    pub name: String,
    /// paygo | token | coding
    #[serde(rename = "type")]
    pub type_: String,
    #[serde(default)]
    pub interactive_only: bool,
    pub endpoints: Vec<Endpoint>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Endpoint {
    /// openai_chat | anthropic | responses
    pub protocol: String,
    pub base_url: String,
}

/// 单次请求输入长度分档价（rant 2026-10-16T14:08:14；第 1 步落表达能力，第 2 步接进 settle）。
///
/// 档位按**该次请求的输入 token 数**选择（不是用户累计用量）：`Model` 自身的
/// `input_per_m` / `cache_hit_input_per_m` / `output_per_m` 是**第一档**，
/// `Model::tiers` 里每一条是 `from_tokens` 起（**含**）生效的档；`from_tokens` 是各档的
/// **下界**（官方写法 `[from_tokens, 下一档)`）。
///
/// 「该次请求的输入 token 数」= 该次请求的**全部输入**，即缓存未命中输入 ＋ 缓存命中输入
/// （`billing::select_tier` 的入参）。官方文档里的长上下文档说的就是这一整段 prompt 的长度。
///
/// 官方写法若不是左闭区间（MiniMax 的「输入 >512k」是开区间），由**数据**补 1 表达
/// （`from_tokens = 512001`），机制本身始终是 `[from_tokens, 下一档)`。
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ModelTier {
    /// 本档起效的输入 token 下界（含）。必须 > 0，且各档严格递增。
    pub from_tokens: i64,
    /// 本档缓存未命中输入价（每百万 tokens）
    pub input_per_m: f64,
    /// 本档缓存命中输入价（每百万 tokens；缺省 0 = 命中免费）
    #[serde(default)]
    pub cache_hit_input_per_m: f64,
    /// 本档输出价（每百万 tokens）
    pub output_per_m: f64,
}

/// 模型定义（rant 2026-08-20T10:27:13：config.toml 唯一真源，替代 models.json + price_overrides）
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Model {
    pub provider: String,
    pub model: String,
    pub currency: String,
    /// 每百万 tokens（缓存未命中输入价）
    pub input_per_m: f64,
    /// 缓存命中输入价（缺省 0 = 命中免费）
    #[serde(default)]
    pub cache_hit_input_per_m: f64,
    /// 每百万 tokens 输出价
    pub output_per_m: f64,
    /// 高峰时段输入价（rant 2026-08-20T11:58:40：DeepSeek 高峰 9-12/14-18 北京时翻倍；
    /// 缺省 0 = 不启用高峰计费，沿用 input_per_m）
    #[serde(default)]
    pub peak_input_per_m: f64,
    /// 高峰时段缓存命中输入价（缺省 0）
    #[serde(default)]
    pub peak_cache_hit_input_per_m: f64,
    /// 高峰时段输出价（缺省 0）
    #[serde(default)]
    pub peak_output_per_m: f64,
    /// 缓存写入价（每百万 tokens；缺省 0 = 缓存写入不收费）。
    ///
    /// **参与计费**（#432）：`gateway::parse_usage` 与同协议流式的 `UsageCapture` 从
    /// anthropic 的 `usage.cache_creation_input_tokens` 取到写入 token 数，
    /// `billing::raw_cost` 按本字段计价，结算时落进 `usage_records` / `transactions` 的
    /// `cache_write_tokens` 列。缺省 0 ⇒ 收 0 元，与接入前的账逐位一致。
    ///
    /// 三条边界：只有 anthropic 的上游响应带这个字段，其它协议按 0 处理（拿不到就不收，
    /// 不估算）；`[[models.tiers]]` 不带这一档价，故它与选档无关；`peak_*` 也没有它的
    /// 变体，故高峰时段同样不改变它。
    #[serde(default)]
    pub cache_write_input_per_m: f64,
    /// 按**单次请求输入长度**分档的价目（缺省空 = 不启用分档，一律沿用上面的单一价）。
    /// 语义与校验见 [`ModelTier`]；由 `billing::select_tier` 在 settle 时按该次请求的输入
    /// token 数选档（rant 2026-10-16T14:08:14 第 2 步）。
    #[serde(default)]
    pub tiers: Vec<ModelTier>,
    #[serde(default)]
    pub context_length: i64,
    #[serde(default)]
    pub max_output: i64,
    #[serde(default)]
    pub vision: bool,
}

impl Config {
    /// 从 TOML 文件加载配置
    pub fn load(path: &str) -> anyhow::Result<Self> {
        let s = std::fs::read_to_string(path)?;
        let cfg: Config = toml::from_str(&s)?;
        cfg.validate()?;
        Ok(cfg)
    }

    /// 校验规则 —— 装载时不成立即拒收，分两组：
    ///
    /// 声明面（issue #6）：`points_per_unit` > 0、providers 非空、
    /// plan 引用的 provider 必须存在、plan 的 type 枚举合法、
    /// endpoints 至少 1 个、protocol 枚举合法、plan 的 id 唯一。
    ///
    /// 模型价（rant 2026-10-16T14:08:14）：`cache_write_input_per_m` 不能为负、
    /// 分档 `from_tokens` 必须 > 0、分档 `from_tokens` 必须严格递增、
    /// 分档的三项价都不能为负。
    ///
    /// `type` 与 protocol 同属闭集：前端只认 `paygo | token | coding`
    /// （`planLabel()` 三分支、`showPlanHint()` 只判 `paygo`、其余一律当订阅）
    /// ⇒ 抄错一个字母的按量计价 plan 会在上架卡片上印成「订阅 Plan」，故在装载时拒收。
    pub fn validate(&self) -> anyhow::Result<()> {
        use anyhow::anyhow;

        if self.points.points_per_unit == 0 {
            return Err(anyhow!("[points] points_per_unit 必须 > 0，当前为 0"));
        }
        if self.providers.is_empty() {
            return Err(anyhow!("providers 不能为空"));
        }
        let ids: std::collections::HashSet<&str> =
            self.providers.iter().map(|p| p.id.as_str()).collect();
        for plan in &self.plans {
            if !ids.contains(plan.provider.as_str()) {
                return Err(anyhow!(
                    "plan[{}] 引用了不存在的 provider: {}",
                    plan.id,
                    plan.provider
                ));
            }
            match plan.type_.as_str() {
                "paygo" | "token" | "coding" => {}
                other => {
                    return Err(anyhow!(
                        "plan[{}] 非法 type: {}（允许 paygo | token | coding）",
                        plan.id,
                        other
                    ));
                }
            }
            if plan.endpoints.is_empty() {
                return Err(anyhow!("plan[{}] endpoints 至少 1 个", plan.id));
            }
            for ep in &plan.endpoints {
                match ep.protocol.as_str() {
                    "openai_chat" | "anthropic" | "responses" => {}
                    other => {
                        return Err(anyhow!(
                            "plan[{}] 非法 protocol: {}（允许 openai_chat | anthropic | responses）",
                            plan.id, other
                        ));
                    }
                }
                // `base_url` 是网关分流的唯一依据：`channel::is_channel_url` 认的走反向通道，
                // 其余按 HTTP 直连 —— 网关只有这两支。`protocol` 早就是闭集，唯独它没人看 ⇒
                // 写错的 scheme 在装载期静默通过，到有请求时才作为「HTTP 直连」失败：没有
                // 一次性提示，只有每个请求各自超时。
                let parsed = reqwest::Url::parse(&ep.base_url).map_err(|e| {
                    anyhow!(
                        "plan[{}] 的 endpoint base_url 不是合法 URL: {}（{}）—— 只支持 https:// | http:// | channel://",
                        plan.id,
                        ep.base_url,
                        e
                    )
                })?;
                match parsed.scheme() {
                    "http" | "https" => {}
                    "channel" => {
                        // 真源是 `channel::is_channel_url`（大小写敏感的前缀比对），而 URL
                        // 规范化的第一步就把 scheme 折成小写 ⇒ `Channel://x` 解析出来的 scheme
                        // 正是 `channel`，心里想的形态成立、分流却不认它。校验必须与分流用
                        // 同一个判据，否则「校验通过、分流不认」这种组合又会漏过去。
                        if !crate::channel::is_channel_url(&ep.base_url) {
                            return Err(anyhow!(
                                "plan[{}] 的通道端点 base_url 必须以小写 channel:// 开头: {}（网关按前缀判定通道，大小写不同会被当成 HTTP 地址直连）",
                                plan.id,
                                ep.base_url
                            ));
                        }
                    }
                    other => {
                        return Err(anyhow!(
                            "plan[{}] 的 endpoint base_url 用了网关不认识的 scheme: {}（只支持 http | https | channel）",
                            plan.id,
                            other
                        ));
                    }
                }
            }
        }
        // plan 的 id 是 `/api/plans` 的字段，也是 `resolve_endpoint` / `planById` 的查找键，
        // 而这些读者一律取第一个命中 ⇒ 重复的 id 会让后一块静默不可达（复制一块 `[[plans]]`
        // 想再挂一个 endpoint、忘了改 id 是最常见的触发：请求仍打旧 endpoint，没有报错也没有日志）。
        let mut plan_ids: std::collections::HashSet<&str> = std::collections::HashSet::new();
        for plan in &self.plans {
            if !plan_ids.insert(plan.id.as_str()) {
                return Err(anyhow!(
                    "plan[{}] 的 id 重复（每个 plan 的 id 必须唯一）",
                    plan.id
                ));
            }
        }
        // 分档价与缓存写入价的校验（rant 2026-10-16T14:08:14）。档位按
        // from_tokens 递增选择，顺序错或重复会让某档永远选不到／选错档；这些数据填错
        // 就是真金白银错账，故在装载时拒收。
        for m in &self.models {
            if m.cache_write_input_per_m < 0.0 {
                return Err(anyhow!(
                    "model[{}/{}] 的 cache_write_input_per_m 不能为负（当前 {}）",
                    m.provider,
                    m.model,
                    m.cache_write_input_per_m
                ));
            }
            let mut prev: Option<i64> = None;
            for t in &m.tiers {
                if t.from_tokens <= 0 {
                    return Err(anyhow!(
                        "model[{}/{}] 的分档 from_tokens 必须 > 0（当前 {}）",
                        m.provider,
                        m.model,
                        t.from_tokens
                    ));
                }
                if let Some(p) = prev {
                    if t.from_tokens <= p {
                        return Err(anyhow!(
                            "model[{}/{}] 的分档 from_tokens 必须严格递增（{} 未大于前一档 {}）",
                            m.provider,
                            m.model,
                            t.from_tokens,
                            p
                        ));
                    }
                }
                prev = Some(t.from_tokens);
                if t.input_per_m < 0.0 || t.cache_hit_input_per_m < 0.0 || t.output_per_m < 0.0 {
                    return Err(anyhow!(
                        "model[{}/{}] 的分档价不能为负（from_tokens={}）",
                        m.provider,
                        m.model,
                        t.from_tokens
                    ));
                }
            }
        }
        Ok(())
    }
}

/// 测试夹具：一份最小但**完全合法**的配置（`#438` 的三条用例都从它派生）。
/// 只留下 `validate()` 真正要求的骨架：[points] 的锚、非空 providers、含 ≥1 endpoint 的 plan。
#[cfg(test)]
const CONFIG_HEAD: &str = r#"
[points]
anchor_currency = "CNY"
points_per_unit = 1
display_name = "P"
symbol = "P"

[[providers]]
id = "deepseek"
name = "DeepSeek"
country = "CN"

[[plans]]
id = "deepseek-paygo"
provider = "deepseek"
type = "paygo"
[[plans.endpoints]]
protocol = "openai_chat"
base_url = "https://api.deepseek.com"
"#;

#[cfg(test)]
const CONFIG_MODEL: &str = r#"
[[models]]
provider = "deepseek"
model = "deepseek-flash"
currency = "CNY"
input_per_m = 1.0
cache_hit_input_per_m = 0.02
output_per_m = 4.0
context_length = 1048576
max_output = 384000
"#;

#[cfg(test)]
mod tests {
    use super::*;

    /// #438：`config.toml` 是价格的唯一真源，而拼错的键过去会被 toml 静默丢弃 ⇒
    /// 字段停在 `#[serde(default)]` 的 0（＝「免费」，与「运维选了 0」不可区分），
    /// 加载、校验、启动全都不报错，账单按一个从未声明的价结算。
    ///
    /// 现在每个结构体都带 `deny_unknown_fields`：多余的键在**加载**这一步就拒绝。
    /// 三条用例各自对应一个实测过的缺陷类别，且都要求错误信息**点出键名** ——
    /// 只说「有多余字段」而不说哪个，比缺陷本身更难排查。
    #[test]
    fn unknown_config_keys_are_rejected_and_named() {
        // 基线：这份最小配置本身是合法的 —— 否则下面的失败可能来自别的毛病
        let valid = format!("{CONFIG_HEAD}\n{CONFIG_MODEL}");
        assert!(
            toml::from_str::<Config>(&valid).is_ok(),
            "基线配置必须合法，否则本用例证明不了什么"
        );

        let cases: [(&str, &str, &str); 3] = [
            (
                "拼错的价格键（cache_write_input_per_m → _mm）",
                "cache_write_input_per_mm = 3.5",
                "cache_write_input_per_mm",
            ),
            (
                "分档键写在 [[models]] 下而不是 [[models.tiers]] 下",
                "from_tokens = 512001",
                "from_tokens",
            ),
            (
                "context_length 拼成 context_window",
                "context_window = 1048576",
                "context_window",
            ),
        ];
        for (why, injected, key) in cases {
            let text = format!("{CONFIG_HEAD}\n{CONFIG_MODEL}\n{injected}\n");
            let err = match toml::from_str::<Config>(&text) {
                Ok(_) => panic!("{why}：必须加载失败，现在却接受了"),
                Err(e) => e,
            };
            let msg = err.to_string();
            assert!(
                msg.contains(key),
                "{why}：拒绝是对的，但错误信息必须点出 `{key}`，实际是：{msg}"
            );
        }
    }

    /// 同一个缺陷走**真正的入口** `Config::load`（文件 → `toml::from_str` → `validate`），
    /// 而不是只测 `from_str`：`billing::raw_cost` 乘的就是解析出来的那个值，
    /// 所以「加载这一步拒绝」才是启动时部署者能看见的那一道闸（#438）。
    #[test]
    fn config_load_rejects_the_typo_and_the_shipped_example_still_loads() {
        // 随附示例继续加载 —— 加严不能把正常配置挡在门外
        Config::load("config/config.example.toml").expect("config.example.toml 必须仍能加载");

        let path = std::env::temp_dir().join(format!(
            "atp_cfg_typo_{}_{}.toml",
            std::process::id(),
            "unknown_key"
        ));
        let text = format!("{CONFIG_HEAD}\n{CONFIG_MODEL}\ncache_write_input_per_mm = 3.5\n");
        std::fs::write(&path, text).expect("写临时配置");
        let err = match Config::load(path.to_str().expect("utf-8 path")) {
            Ok(_) => panic!("拼错的价键必须让 Config::load 失败，现在却加载成功"),
            Err(e) => e,
        };
        let _ = std::fs::remove_file(&path);
        assert!(
            err.to_string().contains("cache_write_input_per_mm"),
            "加载失败的信息必须点出键名，实际是：{err}"
        );
    }

    #[test]
    fn parse_config_example_ok() {
        let cfg =
            Config::load("config/config.example.toml").expect("解析 config.example.toml 应成功");
        // 校验规则也应通过
        cfg.validate().expect("example 配置应通过校验");
        // 点数
        assert_eq!(cfg.points.anchor_currency, "CNY");
        assert_eq!(cfg.points.points_per_unit, 1);
        assert_eq!(cfg.points.display_name, "点数");
        assert_eq!(cfg.points.symbol, "P");
        // providers
        assert_eq!(cfg.providers.len(), 10);
        assert!(cfg.providers.iter().any(|p| p.id == "deepseek"));
        assert!(cfg
            .providers
            .iter()
            .any(|p| p.id == "zhipu" && p.country == "CN"));
        // plans
        assert!(cfg.plans.len() >= 7);
        let dp = cfg
            .plans
            .iter()
            .find(|p| p.id == "deepseek-paygo")
            .expect("deepseek-paygo 应存在");
        assert_eq!(dp.provider, "deepseek");
        assert_eq!(dp.type_, "paygo");
        assert_eq!(dp.endpoints.len(), 3);
        assert_eq!(dp.endpoints[0].protocol, "openai_chat");
        assert_eq!(dp.endpoints[0].base_url, "https://api.deepseek.com");
        let al = cfg
            .plans
            .iter()
            .find(|p| p.id == "aliyun-token-plan")
            .expect("aliyun-token-plan 应存在");
        assert!(al.interactive_only);
        // models（rant 2026-08-20T10:27:13：config 唯一真源，替代 json + overrides）
        assert!(
            cfg.models.len() >= 10,
            "models 应从 config [[models]] 解析，len={}",
            cfg.models.len()
        );
        let dv = cfg
            .models
            .iter()
            .find(|m| m.model == "deepseek-v4-pro")
            .unwrap();
        assert_eq!(dv.input_per_m, 4.5);
        assert_eq!(dv.cache_hit_input_per_m, 0.15);
        assert_eq!(dv.currency, "CNY");
        // 高峰价（rant 2026-08-20T11:58:40）：pro 9.0 / 0.30 / 27.0
        assert_eq!(dv.peak_input_per_m, 9.0);
        assert_eq!(dv.peak_cache_hit_input_per_m, 0.30);
        assert_eq!(dv.peak_output_per_m, 27.0);
        let flash = cfg
            .models
            .iter()
            .find(|m| m.model == "deepseek-flash")
            .expect("deepseek-flash（V4.1-Flash，官方 2026-09-14 的现名）应在模型目录中");
        assert_eq!(flash.input_per_m, 1.0);
        assert_eq!(flash.cache_hit_input_per_m, 0.02);
        assert_eq!(flash.output_per_m, 4.0);
        assert_eq!(flash.peak_input_per_m, 2.0);
        assert_eq!(flash.peak_cache_hit_input_per_m, 0.04);
        assert_eq!(flash.peak_output_per_m, 8.0);
        assert!(
            flash.vision,
            "V4.1-Flash 原生多模态（官方「图像理解：支持」）"
        );
        // 已下线的旧名不得再出现在目录中：市场列的是「现在能买的模型」
        // （官方：deepseek-v4-flash / deepseek-v4-flash-vision-exp「对应模型已下线」）
        assert!(
            cfg.models.iter().all(
                |m| m.model != "deepseek-v4-flash" && m.model != "deepseek-v4-flash-vision-exp"
            ),
            "已下线的 DeepSeek 旧模型名不应留在模型目录中"
        );
        // 未配置高峰价的模型 → 缺省 0（不启用高峰计费）
        let zhipu = cfg.models.iter().find(|m| m.provider == "zhipu").unwrap();
        assert_eq!(zhipu.peak_input_per_m, 0.0, "无高峰价字段 → 缺省 0");
        // 分档价 / 缓存写入价缺省（rant 2026-10-16T14:08:14 第 1 步：两字段均可缺省）
        assert_eq!(
            zhipu.cache_write_input_per_m, 0.0,
            "无 cache_write_input_per_m 字段 → 缺省 0（不收费）"
        );
        assert!(
            zhipu.tiers.is_empty(),
            "无 [[models.tiers]] 段 → tiers 为空（一律沿用单一价）"
        );
        // server 默认值
        assert_eq!(cfg.server.addr, "0.0.0.0:8080");
        assert_eq!(cfg.server.db_path, "data/aitokenpool.db");
        // public_url（rant 2026-08-19T20:37:37：接入方式 URL 配置化）
        assert_eq!(cfg.server.public_url, "https://gateway.example.com");
        // 日志（rant 2026-08-19T20:54:26：文件输出 + 滚动 + 清理）
        assert_eq!(cfg.log.dir, "logs");
        assert_eq!(cfg.log.level, "info");
        assert_eq!(cfg.log.file_pattern, "aitokenpool.{}.log");
        assert_eq!(cfg.log.max_file_size, 10_000_000);
        assert_eq!(cfg.log.max_backups, 7);
    }

    #[test]
    fn log_defaults_when_section_absent() {
        // 未配置 [log] 段 → 全默认值
        let d = Log::default();
        assert_eq!(d.dir, "logs");
        assert_eq!(d.level, "info");
        assert_eq!(d.max_file_size, 10_000_000);
        assert_eq!(d.max_backups, 7);
    }

    #[test]
    fn archive_defaults_when_section_absent() {
        // 未配置 [archive] 段 → 全默认值（rant 2026-10-09T12:28:58）
        let d = Archive::default();
        assert!(d.enabled, "默认启用 —— 缺省即守护明细保留期");
        assert_eq!(d.dir, "archive");
        assert_eq!(d.max_file_size, 50_000_000);
        assert_eq!(d.max_files, 10);
        assert_eq!(d.batch, 2_000);
        assert_eq!(d.interval_secs, 60);
    }

    #[test]
    fn archive_example_section_matches_defaults() {
        // config.example.toml 的 [archive] 段必须解析出与缺省一致的样例值
        // （CONTRIBUTING：涉及配置的改动同步示例文件）
        let cfg = Config::load("config/config.example.toml").unwrap();
        assert!(cfg.archive.enabled);
        assert_eq!(cfg.archive.dir, "archive");
        assert_eq!(cfg.archive.max_file_size, 50_000_000);
        assert_eq!(cfg.archive.max_files, 10);
        assert_eq!(cfg.archive.batch, 2_000);
        assert_eq!(cfg.archive.interval_secs, 60);
    }

    #[test]
    fn rollup_defaults_when_section_absent() {
        // 未配置 [rollup] 段 → 全默认值（rant 2026-10-09T12:28:58 验收项 1）
        let d = Rollup::default();
        assert!(d.enabled, "默认启用 —— 折叠是「明细只留汇总」的前置");
        assert_eq!(d.batch, 2_000);
        assert_eq!(d.interval_secs, 60);
        assert_eq!(d.retain_minutes, 10, "明细默认只保留 10 分钟");
        assert_eq!(d.retain_days, None, "旧拼写缺省不设 —— 新字段才是真源");
        assert_eq!(d.window_minutes(), 10);
    }

    /// 旧拼写 `retain_days`（**天**）仍然算数（×1440），而且**优先**于新键 —— 老配置原样可用。
    /// 这条同时是「新单位真的能表达 10 分钟」的判据：旧的「天」写不出它。
    #[test]
    fn rollup_legacy_retain_days_still_selects_the_window() {
        let legacy: Rollup = toml::from_str("retain_days = 30").unwrap();
        assert_eq!(legacy.window_minutes(), 43_200, "旧拼写按天 ×1440");

        // 两个键同时给出 ⇒ 旧拼写赢（升配置的人不必同时清掉旧行，也不会被静默改掉窗口）
        let both: Rollup = toml::from_str("retain_minutes = 10\nretain_days = 30").unwrap();
        assert_eq!(both.window_minutes(), 43_200, "旧键优先");
        assert_eq!(both.retain_minutes, 10, "新键照旧解析出来（只是不生效）");

        // 只给新键 ⇒ 就是它自己：10 分钟这个窗口在旧的「天」单位下**写不出来**
        let new_only: Rollup = toml::from_str("retain_minutes = 10").unwrap();
        assert_eq!(new_only.window_minutes(), 10, "10 分钟现在真的表达得出来");

        // 负值按 0 计（与 `delete_folded` 的 `max(0)` 同一条纪律）
        let negative: Rollup = toml::from_str("retain_minutes = -5").unwrap();
        assert_eq!(negative.window_minutes(), 0, "负数按 0 计");
    }

    #[test]
    fn rollup_example_section_matches_defaults() {
        // config.example.toml 的 [rollup] 段必须解析出与缺省一致的样例值
        // （CONTRIBUTING：涉及配置的改动同步示例文件）
        let cfg = Config::load("config/config.example.toml").unwrap();
        assert!(cfg.rollup.enabled);
        assert_eq!(cfg.rollup.batch, 2_000);
        assert_eq!(cfg.rollup.interval_secs, 60);
        assert_eq!(cfg.rollup.retain_minutes, Rollup::default().retain_minutes);
        assert_eq!(cfg.rollup.retain_days, None, "示例配置用新拼写");
    }

    #[test]
    fn usage_retention_defaults_when_section_absent() {
        // 未配置 [usage_retention] 段 → 全默认值（rant 2026-10-09T12:28:58 的独立余项）
        let d = UsageRetention::default();
        assert!(d.enabled, "默认启用 —— 库不再无限增长的目标句就是方向");
        assert_eq!(d.batch, 2_000);
        assert_eq!(d.interval_secs, 60);
    }

    #[test]
    fn usage_retention_example_section_matches_defaults() {
        // config.example.toml 的 [usage_retention] 段必须解析出与缺省一致的样例值
        // （CONTRIBUTING：涉及配置的改动同步示例文件）
        let cfg = Config::load("config/config.example.toml").unwrap();
        assert!(cfg.usage_retention.enabled);
        assert_eq!(cfg.usage_retention.batch, 2_000);
        assert_eq!(cfg.usage_retention.interval_secs, 60);
    }

    #[test]
    fn billing_holidays_default_to_empty_and_parse_dates() {
        // rant 2026-10-16T14:08:13：法定节假日表按**北京时间日期**（YYYY-MM-DD）填写。
        let b: Billing = toml::from_str("holidays = [\"2026-10-01\"]").unwrap();
        assert_eq!(
            b.holidays,
            vec![chrono::NaiveDate::from_ymd_opt(2026, 10, 1).unwrap()]
        );
        // 未配置 [billing] 段（或段内不写 holidays）⇒ 空表 = 只豁免周末
        let none: Billing = toml::from_str("").unwrap();
        assert!(none.holidays.is_empty(), "缺省即空表");
        // 写错格式（不是日期）⇒ 启动解析即失败，不静默判成「不过节」
        assert!(toml::from_str::<Billing>("holidays = [\"2026-13-99\"]").is_err());
    }

    #[test]
    fn billing_example_section_matches_defaults() {
        // config.example.toml 的 [billing] 段样例值 = 缺省值（节假日表由运维按官方年度安排填）
        let cfg = Config::load("config/config.example.toml").unwrap();
        assert_eq!(cfg.billing.holidays, Billing::default().holidays);
        assert!(cfg.billing.holidays.is_empty());
    }

    #[test]
    fn server_public_url_defaults_to_localhost() {
        // 未配置 public_url 时缺省 http://localhost:8080（dev 默认，与 addr 解耦）
        assert_eq!(Server::default().public_url, "http://localhost:8080");
    }

    #[test]
    fn validate_rejects_zero_points_per_unit() {
        let mut cfg = Config::load("config/config.example.toml").unwrap();
        cfg.points.points_per_unit = 0;
        let err = cfg.validate().unwrap_err().to_string();
        assert!(err.contains("points_per_unit"), "err: {err}");
    }

    #[test]
    fn validate_rejects_missing_provider_ref() {
        let mut cfg = Config::load("config/config.example.toml").unwrap();
        cfg.plans[0].provider = "nonexistent".to_string();
        let err = cfg.validate().unwrap_err().to_string();
        assert!(err.contains("不存在的 provider"), "err: {err}");
    }

    #[test]
    fn validate_rejects_empty_endpoints() {
        let mut cfg = Config::load("config/config.example.toml").unwrap();
        cfg.plans[0].endpoints.clear();
        let err = cfg.validate().unwrap_err().to_string();
        assert!(err.contains("endpoints 至少 1 个"), "err: {err}");
    }

    #[test]
    fn validate_rejects_illegal_protocol() {
        let mut cfg = Config::load("config/config.example.toml").unwrap();
        cfg.plans[0].endpoints[0].protocol = "grpc".to_string();
        let err = cfg.validate().unwrap_err().to_string();
        assert!(err.contains("非法 protocol"), "err: {err}");
    }

    #[test]
    fn validate_rejects_illegal_plan_type() {
        let mut cfg = Config::load("config/config.example.toml").unwrap();
        let id = cfg.plans[0].id.clone();
        cfg.plans[0].type_ = "payg".to_string();
        let err = cfg.validate().unwrap_err().to_string();
        assert!(err.contains("非法 type"), "err: {err}");
        assert!(
            err.contains(&id),
            "错误信息应点出是哪个 plan（id={id}）：{err}"
        );
    }

    #[test]
    fn validate_rejects_duplicate_plan_id() {
        // 运营者复制一块 [[plans]] 想给同一 plan 再加一个 endpoint、忘了改 id：
        // 每个按 id 查找的读者都取第一个命中，于是后一块静默不可达
        //（请求仍打旧 endpoint，模型下拉与路由也走第一块），故在装载时拒收。
        let mut cfg = Config::load("config/config.example.toml").unwrap();
        let dup = cfg.plans[0].id.clone();
        let mut copy = cfg.plans[0].clone();
        copy.endpoints[0].base_url = "https://dup.example.invalid".to_string();
        cfg.plans.push(copy);
        let err = cfg.validate().unwrap_err().to_string();
        assert!(err.contains("重复"), "err: {err}");
        assert!(
            err.contains(&dup),
            "错误信息应点出重复的 id（id={dup}）：{err}"
        );
    }

    // ---- endpoint 的 base_url：网关分流的唯一依据 ----

    /// 把 example 目录第 0 个 plan 的第 0 个 endpoint 的 base_url 换掉，交给 `validate()`。
    fn validate_with_first_base_url(url: &str) -> (String, anyhow::Result<()>) {
        let mut cfg = Config::load("config/config.example.toml").unwrap();
        let plan_id = cfg.plans[0].id.clone();
        cfg.plans[0].endpoints[0].base_url = url.to_string();
        (plan_id, cfg.validate())
    }

    #[test]
    fn validate_rejects_base_url_with_unknown_scheme() {
        // 网关按 `is_channel_url` 只有两条分支：反向通道，或 HTTP 直连。`htps://` 这种
        // 拼错的 scheme 在装载期静默通过 ⇒ 到有请求时才作为 HTTP 直连失败，没有一次性
        // 提示，只有每个请求各自超时（`protocol` 早已是闭集，`base_url` 却没人看）。
        let (plan_id, r) = validate_with_first_base_url("htps://api.deepseek.com");
        let err = r.unwrap_err().to_string();
        assert!(err.contains("scheme"), "err: {err}");
        assert!(
            err.contains(&plan_id),
            "错误信息应点出是哪个 plan（id={plan_id}）：{err}"
        );
    }

    #[test]
    fn validate_rejects_channel_base_url_in_the_wrong_case() {
        // URL 规范化的第一步就把 scheme 折成小写 ⇒ `Channel://x` 解析出来的 scheme 正是
        // `channel`，心里想的形态成立；而 `is_channel_url` 的前缀比对大小写敏感 ⇒ 它被当成
        // HTTP 地址去直连。两个判据不一致的地方，就是这条错写法藏身的地方。
        let (_, r) = validate_with_first_base_url("Channel://omlx");
        let err = r.unwrap_err().to_string();
        assert!(err.contains("channel://"), "err: {err}");
    }

    #[test]
    fn validate_rejects_base_url_that_is_not_a_url() {
        let (_, r) = validate_with_first_base_url("api.deepseek.com");
        let err = r.unwrap_err().to_string();
        assert!(err.contains("base_url"), "err: {err}");
    }

    #[test]
    fn validate_accepts_a_channel_base_url() {
        // 阳性对照：新增的这条校验不能把通道端点一并拒掉 —— 否则「补了校验」与
        // 「通道不可用」在测试里同形（前者正确，后者是回归）。
        let (_, r) = validate_with_first_base_url("channel://omlx");
        r.unwrap();
    }

    // ---- 分档价 / 缓存写入价（rant 2026-10-16T14:08:14 第 1 步：表达能力 + 校验）----

    fn tier(from_tokens: i64, input: f64, hit: f64, output: f64) -> ModelTier {
        ModelTier {
            from_tokens,
            input_per_m: input,
            cache_hit_input_per_m: hit,
            output_per_m: output,
        }
    }

    /// 把一个分档清单与缓存写入价装到 example 目录的第 0 个模型上，供校验测试用。
    fn cfg_with_prices(tiers: Vec<ModelTier>, cache_write: f64) -> Config {
        let mut cfg = Config::load("config/config.example.toml").unwrap();
        cfg.models[0].tiers = tiers;
        cfg.models[0].cache_write_input_per_m = cache_write;
        cfg
    }

    #[test]
    fn parse_model_tier_from_toml() {
        // 表达能力：[[models.tiers]] 的每条按字段进 ModelTier
        let t: ModelTier = toml::from_str(
            "from_tokens = 512001\ninput_per_m = 4.20\ncache_hit_input_per_m = 0.84\noutput_per_m = 16.80",
        )
        .unwrap();
        assert_eq!(t.from_tokens, 512001);
        assert_eq!(t.input_per_m, 4.20);
        assert_eq!(t.cache_hit_input_per_m, 0.84);
        assert_eq!(t.output_per_m, 16.80);
        // cache_hit_input_per_m 可缺省（0 = 命中免费）
        let no_hit: ModelTier =
            toml::from_str("from_tokens = 200000\ninput_per_m = 4.0\noutput_per_m = 12.0").unwrap();
        assert_eq!(no_hit.cache_hit_input_per_m, 0.0);
    }

    #[test]
    fn model_without_a_tiers_section_defaults_to_no_tiers_and_zero_cache_write() {
        // 向后兼容：没写 [[models.tiers]] 的模型 ⇒ tiers 为空、缓存写入价 0，
        // 计价路径读到的仍是模型自身的单一价，结果与改动前逐字节相同。
        let cfg = Config::load("config/config.example.toml").unwrap();
        let m = cfg
            .models
            .iter()
            .find(|m| m.provider == "deepseek" && m.model == "deepseek-flash")
            .expect("example 配置应有 deepseek-flash（不写分档）");
        assert!(m.tiers.is_empty(), "未配置分档 ⇒ tiers 应为空");
        assert_eq!(m.cache_write_input_per_m, 0.0, "未配置缓存写入价 ⇒ 缺省 0");
    }

    #[test]
    fn example_config_declares_the_verified_long_context_tiers() {
        // 第 2 步的数据面：官网给了长档的模型带 [[models.tiers]]，边界按官方「>N」
        // （开区间）写法 +1 表达。这四行是核价记录里**确有数**的全部；其余模型没写
        // 是因为官网没给这个数（见 §4 头注释），不是漏了。
        let cfg = Config::load("config/config.example.toml").unwrap();
        let tier_of = |model: &str| {
            cfg.models
                .iter()
                .find(|m| m.model == model)
                .unwrap_or_else(|| panic!("example 配置应有 {model}"))
                .tiers
                .clone()
        };
        // MiniMax-M3：官网「输入 >512k」4.20 / 0.84 / 16.80 元
        let m3 = tier_of("minimax-m3");
        assert_eq!(m3.len(), 1);
        assert_eq!(m3[0].from_tokens, 512_001);
        assert_eq!(m3[0].input_per_m, 4.20);
        assert_eq!(m3[0].cache_hit_input_per_m, 0.84);
        assert_eq!(m3[0].output_per_m, 16.80);
        // Gemini 3.1 Pro / Grok 4.6 / Grok 4.7：>200k 长档
        for (model, input, hit, output) in [
            ("gemini-3.1-pro", 4.00, 0.40, 18.00),
            ("grok-4.6", 4.00, 1.00, 12.00),
            ("grok-4.7", 4.00, 1.00, 12.00),
        ] {
            let t = tier_of(model);
            assert_eq!(t.len(), 1, "{model} 应恰有一条长档");
            assert_eq!(t[0].from_tokens, 200_001, "{model} 长档下界");
            assert_eq!(t[0].input_per_m, input, "{model} 长档输入价");
            assert_eq!(t[0].cache_hit_input_per_m, hit, "{model} 长档命中价");
            assert_eq!(t[0].output_per_m, output, "{model} 长档输出价");
        }
    }

    #[test]
    fn validate_accepts_strictly_increasing_tiers() {
        let cfg = cfg_with_prices(
            vec![
                tier(512001, 4.2, 0.84, 16.8),
                tier(1_000_001, 8.0, 1.6, 30.0),
            ],
            0.5,
        );
        cfg.validate().expect("递增且非负的分档价应通过校验");
    }

    #[test]
    fn validate_rejects_non_increasing_tier_boundary() {
        // 重复边界：同一条 from_tokens 出现两次 ⇒ 后者永远选不到
        let cfg = cfg_with_prices(
            vec![tier(512001, 4.2, 0.0, 16.8), tier(512001, 5.0, 0.0, 20.0)],
            0.0,
        );
        let err = cfg.validate().unwrap_err().to_string();
        assert!(err.contains("严格递增"), "err: {err}");
        // 递减边界
        let cfg = cfg_with_prices(
            vec![tier(300000, 1.0, 0.0, 4.0), tier(200000, 2.0, 0.0, 8.0)],
            0.0,
        );
        let err = cfg.validate().unwrap_err().to_string();
        assert!(err.contains("严格递增"), "err: {err}");
    }

    #[test]
    fn validate_rejects_zero_tier_boundary() {
        let cfg = cfg_with_prices(vec![tier(0, 4.2, 0.0, 16.8)], 0.0);
        let err = cfg.validate().unwrap_err().to_string();
        assert!(err.contains("from_tokens 必须 > 0"), "err: {err}");
    }

    #[test]
    fn validate_rejects_negative_tier_price() {
        let cfg = cfg_with_prices(vec![tier(512001, -4.2, 0.0, 16.8)], 0.0);
        let err = cfg.validate().unwrap_err().to_string();
        assert!(err.contains("分档价不能为负"), "err: {err}");
    }

    #[test]
    fn validate_rejects_negative_cache_write_price() {
        let cfg = cfg_with_prices(vec![], -0.1);
        let err = cfg.validate().unwrap_err().to_string();
        assert!(err.contains("cache_write_input_per_m"), "err: {err}");
    }
}
