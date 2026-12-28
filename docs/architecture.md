# AITokenPool 架构

> 本文说明**现状**：现在是什么、能干什么、将来怎么走（历史变更见 [CHANGELOG.md](../CHANGELOG.md)）。

## 1. 定位

开源的 AI Token 共享平台 / 多模型网关，双模式共用同一套核心：

- **企业版**：私有部署，公司 key 池 + 员工点数配额（配额凭证，单向）
- **公共版**：共享市场，用户分享闲置 key 赚点数、消费他人 key（交换媒介，双向）

**中心化架构**：平台托管 key + 平台执行调用——平台是唯一可信执行者，计量可信、响应真实。

## 2. 技术栈（现状）

| 层 | 选型 |
|---|---|
| 后端 | **Rust**（`rust-version 1.86`）+ axum + tokio + rusqlite |
| 数据库 | **SQLite**（单文件，`data/aitokenpool.db`，幂等迁移，版本见 `src/db.rs` 的 `SCHEMA_VERSION`） |
| 加密 | AES-256-GCM（上游 key，`src/crypto.rs`）、argon2（密码哈希） |
| 上游调用 | reqwest（非流式）+ SSE 流式转发（`src/sse.rs` 跨协议转换） |
| 前端 | **原生 JS** 静态页（`ui/`，无构建步骤；i18n 中英双语） |
| 部署 | Docker（多阶段构建，非 root）或 `cargo run` |

## 3. 模块（src/）

| 模块 | 职责 |
|---|---|
| `router.rs` | 网关路由：多 Provider 选择、粘性、静默故障转移（3 次上限、5 秒健康冷却） |
| `protocol.rs` | OpenAI Chat / Responses / Anthropic Messages 三协议**双向互转** |
| `sse.rs` | 流式 SSE 跨协议转换 + usage 计量 |
| `billing.rs` | 计量计费：token → 价格 → CNY 锚定点数（1 点 = 1 元，5 位小数）；高峰时段计价 |
| `gift.rs` | 新人每日赠送（注册起 10 天，当日有效，惰性过期清理） |
| `auth.rs` / `mail.rs` | API Key 认证（`Authorization: Bearer` 或 `x-api-key`）+ argon2；SMTP 验证码（重试 2 次，共 3 次尝试） |
| `db.rs` | SQLite 建表 + 幂等迁移 + seed（models 表启动时同步 config `[[models]]`；测试用户 seed 仅测试） |
| `dao.rs` | 数据访问层 |
| `gateway.rs` | 网关三条端点（`/v1/chat/completions`、`/v1/responses`、`/anthropic/v1/messages`）：取 model → 路由选 key → 按 plan 端点定出站协议（跨协议转换交 `protocol.rs` / `sse.rs`）→ 转发上游 → 解析 usage 交 `billing.rs` 计费；模型 / 套餐列表端点亦在此 |
| `channel.rs` | 反向通道（`channel://` 上游）：内网客户端长轮询取活 + 分块回传响应；网关侧按凭据分桶的等待队列 / 在飞作业表 + 全通道并发闸 |
| `routes/` | 认证 / 钱包 / 交易 / 仪表盘 / 共享 / 管理 / 运营者 API |

## 4. 数据流（一次调用）

```
客户端 → POST /v1/chat/completions（或 /v1/responses、/anthropic/v1/messages）
  → auth 校验（Bearer 或 x-api-key 携带 atk_* key → 用户）
  → 余额预检（可用 = gift + permanent，≤0 → 402）
  → 路由选 key（健康优先 → 粘性复用 → 否则随机）
  → 上游请求（解密 key，非流式或 SSE 转发）
  → 成功后 settle：扣消费者 → 加分享者 90% → 写 transactions + usage_records + keys.used
```

### 反向通道（`channel://` 上游）

有些模型跑在内网的一台机器上、没有公网地址，而部署环境的 Docker 配置不能改（不能加
`extra_hosts`、不能映射端口、不能用 host 网络）⇒ 网关无法主动连它。做法是把方向反过来：
内网那台机器上的客户端进程**向外拨号并挂住**，网关把请求顺着这条连接递回去。

- **怎么选中**：plan 端点的 `base_url` 以 `channel://` 开头。这不是新的 `protocol` 值 ——
  出站协议仍只有 openai_chat / anthropic / responses，通道只换传输方式。
- **`channel://` 后面那段名字只是标签**：网关按客户端携带的上游 key 认通道（`ChannelHub`
  按凭据分桶），名字不参与选路，也不做连通性检查 —— 写成什么都一样。装载时会校验
  `base_url` 的形态（只认 `https://` / `http://` / 小写 `channel://`），但名字本身没有读者。
- **形状**：客户端 `GET /api/channel/next?wait=<秒>` 长轮询取活（拿到作业，或等满返回
  204）；响应按块 `POST /api/channel/reply/:job_id/{head,chunk,end}` 回传。`head` 可选，
  不发就按 200 处理。
- **为什么不是一条流式长连接**：仓库里没有入口代理（nginx 等）的配置，它们的缓冲策略与
  空闲读超时都是未知量；现有 SSE 转发能活着靠的是 `x-accel-buffering: no`，而反向长连接
  还多一个未知数 —— 代理会盯着上行方向的空闲时间，客户端在整段生成期间一个字节都不发。
  长轮询与分块 POST 都是独立完成的短请求，对代理的缓冲与超时免疫。
- **凭据**：客户端用的是 operator 上架该模型时填的那把密钥（某条 `keys.encrypted_key`
  的明文，`status='on'`），不是用户 API Key，故通道端点不复用 `AuthUser`。
- **并发**：不设并发闸（2026-12-15 宿主要求取消，原先是一个所有通道共用的 2 许可信号量）：
  有客户端挂着就交接，来多少交接多少。没有客户端挂着时立刻 503「通道离线」（不等超时，
  客户端一重启运维当场就能看到）。
- **语义不变**：响应到手之后的一切（成功/失败分流、usage 解析、计量入账）与 HTTP 上游
  走同一条代码。

## 5. 数据库（实表）

| 表 | 说明 |
|---|---|
| `users` | 用户（email / password_hash / name / role / verified） |
| `keys` | 上游 key（provider / plan / model / 加密密文 / 额度 / 可用时间段 / note） |
| `api_keys` | 分发 key（`atk_live_` 前缀，绑定用户，可撤销） |
| `models` | 模型价格（input / output / cache_hit，可选高峰价与按单次请求输入长度分档的价目 `tiers_json`；config `[[models]]` 为唯一真源） |
| `quotas` | 点数账户（balance 永久 + gift_balance 有效赠送） |
| `gift_grants` | 赠送明细（amount / expires_at / status: active\|used\|expired） |
| `transactions` | 交易流水（type 取值以 `src/routes/wallet.rs` 的 `TX_FILTER_TYPES` 为准；含 token 明细列） |
| `transactions_rollup` | 交易明细折叠出的分钟级**可加**汇总（`src/tx_rollup.rs`）；聚合与交易页列表经视图 `tx_facts` 取数，见下 |
| `usage_records` | 调用明细（tokens 拆 input / cached / output） |
| `departments` / `raise_requests` | 部门 + 成员加额申请（企业版） |
| `feedback` | 用户反馈（content / status: open\|resolved / reply / handled_by / created_at / updated_at；v19 起） |
| `email_verifications` | 注册邮箱验证码（与 `users.verified` 配套，v6 起） |
| `schema_version` | 迁移记录（当前版本见 `src/db.rs` 的 `SCHEMA_VERSION`） |

> **明细表的保留策略（v0.7.30 起，库不再无限增长）**：`transactions` 与 `usage_records` 只增不减，
> 服务现在**先归档、再删除**。`transactions`：明细 → 归档成 `<数据目录>/archive/transactions-*.jsonl`
> （`src/archive.rs`）→ 折叠成 `transactions_rollup`（`src/tx_rollup.rs`）→ **聚合改从视图 `tx_facts`
> （＝汇总 ∪ 未折叠明细，`src/tx_facts.rs`）取数** → 删除已折叠且已归档、过了 `[rollup] retain_minutes`
> 的行。**分页列表与聚合读同一个视图** ⇒ 「更早的历史」不会在交易页上凭空消失：折叠掉的明细
> 以分钟汇总行的形式照样列得出来，每行用它自己的行粒度（`row_count`）交代它代表多少条真实明细，
> 而「账本共 N 条」（`SUM(row_count)`）与「列表共 N 行」（`COUNT(*)`）**刻意不是同一个数**。`usage_records`：读者全是写死的月/日窗口，**不需要折叠** ——
> 归档后按同一套日历窗口删除（`src/usage_retention.rs`）。两表的开关与批次见 `config.example.toml` 的
> `[archive]` / `[rollup]` / `[usage_retention]`；**归档未就绪（水位为 0）时一行不删**。

## 6. API 一览

> 本表按**功能面**归纳，不是逐条路由的完整清单；权威清单以 `src/routes/mod.rs` 的 `router()` 为准。

- `GET /healthz` — 健康检查（返回版本号）
- `POST /api/auth/register` / `login` / `verify` / `resend-code` / `forgot-password` / `reset-password` / `change-password`
- `GET /api/me` — 当前用户
- `POST/GET /api/api-keys` + `PATCH/DELETE /api/api-keys/:id` — 分发 key 生成 / 列表 / 改名与启停（PATCH 的 `status: active|paused`）/ 撤销（软删，不可逆）
- `GET /api/models` — 模型列表（含可用 key 与价格）
- `GET /api/channel/next` + `POST /api/channel/reply/:job_id/{head,chunk,end}` — 反向通道（客户端长轮询取活 / 分块回传响应；凭据为在用上游 key 的明文）
- `POST /v1/chat/completions` / `/v1/responses` / `/anthropic/v1/messages` — 网关（非流式 + SSE）
- `GET /api/wallet` / `/api/transactions` / `/api/dashboard` — 钱包 / 交易（summary + 按 api-key 的 by_key + 明细）/ 仪表盘
- `POST/GET /api/sharings` + `PATCH /api/sharings/:id` — key 上架 / 列表 / 编辑（PATCH 部分更新：暂停 · 恢复 · 下线，以及上架时的全部设置）
- `POST /api/admin/credits` / `GET /api/admin/users` + `PATCH /api/admin/users/:id`（仅改部门） / `usage` / `models` CRUD — 管理（role=admin）
- `GET /api/admin/sharings` — 共享概览：哪些成员共享了模型、共享了哪些模型（按成员 / 按模型两组聚合，不含任何 key 值）
- `GET/POST /api/admin/departments` + `PATCH/DELETE /api/admin/departments/:id` — 部门管理（role=admin）
- `POST/GET /api/raise-requests` + `POST /api/admin/raise-requests/:id/{approve,reject}` — 加额申请 / 审批
- `POST/GET /api/feedback` + `GET/PATCH/DELETE /api/admin/feedback` — 用户反馈：成员提交与查看自己的反馈；管理员看全部（`?status=` 过滤）、回复、改状态或删除
- `GET /api/ops/runtime` / `users`，`POST /api/ops/credits` — 运营者视图（role=ops）
- `GET /api/config` — 前端动态配置（public_url 等）

## 7. 部署

- Docker：先 `export ATP_MASTER_KEY=$(openssl rand -hex 32)`（compose 缺失即报错退出），再 `docker compose up -d --build`；或镜像 `ghcr.io/argszero/aitokenpool:<tag>`（**镜像随版本 tag 发布**，latest 指向最新发版）
- 数据目录统一在 `ATP_DATA_DIR`（默认 `./data`：config.toml + db + logs/ + archive/）；`archive/` 是明细表的 JSONL 归档（保留窗口之外的明细行**只**在那里），备份与迁移请带上整个目录
- 生产必设 `ATP_MASTER_KEY`（上游 key 加密）；首次启动自动创建初始管理员（随机密码打印在日志）

## 8. Roadmap（规划，未实现）

- **P2**：前端深化（chat-modal 流式接网关、SSE 续传、key 缓存）
- **P3**：公共版共享市场深化（撮合 / 信誉体系）
- **P4**：多地节点 / 地域路由 / PostgreSQL / Redis（当前为单机 SQLite，无外部依赖）

> 注：早期文档中提及的 React / Vite / Tauri 桌面端、PostgreSQL 均**未实现**——前端为原生 JS 静态页，数据库为 SQLite。
