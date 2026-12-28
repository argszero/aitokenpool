//! SQLite 数据层（rusqlite bundled）
//!
//! 表结构对齐 docs/architecture.md §5 + P0-A rant（2026-08-17T22:21:52）。
//! 完整表名册以下方 `migrate()` 的 `CREATE TABLE` 为准 —— 此处不复述，列举会腐烂。
//!
//! 迁移策略：CREATE TABLE IF NOT EXISTS 幂等；schema_version 记录当前版本，
//! 重复启动不报错。

use anyhow::{Context, Result};
use rusqlite::Connection;
use std::collections::HashMap;

pub const SCHEMA_VERSION: i64 = 19;

/// 打开（或创建）数据库并执行幂等迁移（生产标准：空库只建表，不种任何假数据）
pub fn open(path: &str) -> Result<Connection> {
    if let Some(dir) = std::path::Path::new(path).parent() {
        if !dir.as_os_str().is_empty() {
            std::fs::create_dir_all(dir)
                .with_context(|| format!("创建数据目录失败: {}", dir.display()))?;
        }
    }
    let conn = Connection::open(path).with_context(|| format!("打开数据库失败: {}", path))?;
    // v12（rant 2026-08-25T12:02:13）：NFS 库性能——64MB 页缓存（默认 cache_size 2MB < 库体积
    // → 每次查询准冷读）。注意：不要启用 WAL 模式（SQLite 官方明确不支持网络文件系统，有损坏
    // 风险）；数据库不能移本地盘（部署硬约束，库必须留在 NAS）。
    //
    // 更正 v12 的 mmap 那一半（rant 2026-09-15T10:33:34）：**mmap_size 必须为 0，不要「预读」**。
    // v12 曾同时设了 64MB mmap（注释写作「整库常驻进程内存，远端存储只首读一次」），该说法在
    // 149MB 库 + 该 NFS 上已被实测证伪：映射页读不进客户端缓存，于是每次查询都真读文件。
    // 同一条覆盖索引 COUNT（user_id=1，963 页）：
    //   mmap=64MB → 1.5–1.8s/次（进程实读 216MB / 5 次）；mmap=0 → 13ms 热（实读 2MB）；
    //   同一副本放本地盘 → 两者都 7ms、零实读 ⇒ 不是存储慢，是 mmap 路径在这台 NFS 上是慢路径
    //   （pread 路径能吃到 NFS 客户端读缓存 + readahead）。
    // 尺寸扫描（同库同语句）：0 → 13ms；16MB → 334–407ms；64MB → 1.7–2.2s；128MB → 2.2–2.8s
    // ⇒ **任何非零值都更差**，所以取 0 而不是「调大一点」。
    // 为什么只有部分查询中招：文件前 64MB 内的对象走 mmap、窗口外走 pread，而索引落在 77–149MB
    // ⇒ 两条同为覆盖索引扫描，差 100×，只取决于页在文件里的物理位置。
    conn.pragma_update(None, "cache_size", -65536)
        .with_context(|| "设置 PRAGMA cache_size 失败".to_string())?;
    conn.pragma_update(None, "mmap_size", 0)
        .with_context(|| "设置 PRAGMA mmap_size 失败".to_string())?;
    migrate(&conn)?;
    Ok(conn)
}

/// 幂等迁移：建表 + schema_version
pub fn migrate(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS schema_version (
            version INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS users (
            id            INTEGER PRIMARY KEY AUTOINCREMENT,
            email         TEXT NOT NULL UNIQUE,
            password_hash TEXT NOT NULL,
            name          TEXT NOT NULL DEFAULT '',
            role          TEXT NOT NULL DEFAULT 'user',
            created_at    TEXT NOT NULL DEFAULT (datetime('now'))
        );
        CREATE TABLE IF NOT EXISTS keys (
            id            INTEGER PRIMARY KEY AUTOINCREMENT,
            provider      TEXT NOT NULL,
            plan          TEXT NOT NULL DEFAULT '',
            model         TEXT NOT NULL DEFAULT '',
            status        TEXT NOT NULL DEFAULT 'on',
            owner_id      INTEGER NOT NULL REFERENCES users(id),
            encrypted_key TEXT NOT NULL,
            quota         REAL NOT NULL DEFAULT 0,
            used          REAL NOT NULL DEFAULT 0,
            available_days  TEXT NOT NULL DEFAULT '',
            available_start TEXT NOT NULL DEFAULT '',
            available_end   TEXT NOT NULL DEFAULT '',
            note            TEXT NOT NULL DEFAULT '',
            created_at    TEXT NOT NULL DEFAULT (datetime('now'))
        );
        CREATE TABLE IF NOT EXISTS api_keys (
            id         INTEGER PRIMARY KEY AUTOINCREMENT,
            user_id    INTEGER NOT NULL REFERENCES users(id),
            key_value  TEXT NOT NULL UNIQUE,
            name       TEXT NOT NULL DEFAULT '',
            status     TEXT NOT NULL DEFAULT 'active',
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            last_used  TEXT
        );
        CREATE TABLE IF NOT EXISTS models (
            id          INTEGER PRIMARY KEY AUTOINCREMENT,
            provider    TEXT NOT NULL,
            model       TEXT NOT NULL,
            currency    TEXT NOT NULL DEFAULT 'USD',
            input_per_m REAL NOT NULL DEFAULT 0,
            output_per_m REAL NOT NULL DEFAULT 0,
            updated_at  TEXT NOT NULL DEFAULT (datetime('now'))
        );
        CREATE TABLE IF NOT EXISTS quotas (
            id         INTEGER PRIMARY KEY AUTOINCREMENT,
            user_id    INTEGER NOT NULL UNIQUE REFERENCES users(id),
            balance    REAL NOT NULL DEFAULT 0,
            gift_balance REAL NOT NULL DEFAULT 0,
            updated_at TEXT NOT NULL DEFAULT (datetime('now'))
        );
        CREATE TABLE IF NOT EXISTS gift_grants (
            id         INTEGER PRIMARY KEY AUTOINCREMENT,
            user_id    INTEGER NOT NULL REFERENCES users(id),
            amount     REAL NOT NULL DEFAULT 0,
            granted_at TEXT NOT NULL DEFAULT (datetime('now')),
            expires_at TEXT NOT NULL DEFAULT '',
            status     TEXT NOT NULL DEFAULT 'active'
        );
        CREATE TABLE IF NOT EXISTS transactions (
            id           INTEGER PRIMARY KEY AUTOINCREMENT,
            user_id      INTEGER NOT NULL REFERENCES users(id),
            counterpart  TEXT NOT NULL DEFAULT '',
            key_id       INTEGER,
            model        TEXT NOT NULL DEFAULT '',
            tokens       REAL NOT NULL DEFAULT 0,
            cached_tokens REAL NOT NULL DEFAULT 0,
            output_tokens REAL NOT NULL DEFAULT 0,
            pts          REAL NOT NULL DEFAULT 0,
            type         TEXT NOT NULL DEFAULT '',
            status       TEXT NOT NULL DEFAULT '成功',
            time         TEXT NOT NULL DEFAULT (datetime('now'))
        );
        CREATE TABLE IF NOT EXISTS usage_records (
            id         INTEGER PRIMARY KEY AUTOINCREMENT,
            user_id    INTEGER NOT NULL REFERENCES users(id),
            api_key_id INTEGER,
            key_id     INTEGER,
            model      TEXT NOT NULL DEFAULT '',
            tokens     REAL NOT NULL DEFAULT 0,
            cached_tokens REAL NOT NULL DEFAULT 0,
            output_tokens REAL NOT NULL DEFAULT 0,
            cost       REAL NOT NULL DEFAULT 0,
            time       TEXT NOT NULL DEFAULT (datetime('now'))
        );
        CREATE TABLE IF NOT EXISTS departments (
            id         INTEGER PRIMARY KEY AUTOINCREMENT,
            name       TEXT NOT NULL UNIQUE,
            quota      REAL NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL DEFAULT (datetime('now'))
        );
        CREATE TABLE IF NOT EXISTS raise_requests (
            id          INTEGER PRIMARY KEY AUTOINCREMENT,
            user_id     INTEGER NOT NULL REFERENCES users(id),
            amount      REAL NOT NULL DEFAULT 0,
            reason      TEXT NOT NULL DEFAULT '',
            status      TEXT NOT NULL DEFAULT 'pending',
            created_at  TEXT NOT NULL DEFAULT (datetime('now')),
            reviewed_by INTEGER,
            reviewed_at TEXT
        );
        CREATE TABLE IF NOT EXISTS feedback (
            id         INTEGER PRIMARY KEY AUTOINCREMENT,
            user_id    INTEGER NOT NULL REFERENCES users(id),
            content    TEXT NOT NULL,
            status     TEXT NOT NULL DEFAULT 'open',
            reply      TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now')),
            handled_by INTEGER
        );
        CREATE UNIQUE INDEX IF NOT EXISTS idx_models_provider_model
            ON models(provider, model);
        "#,
    )?;
    // v2：为旧库补 available_* 列（新建库已在建表语句里）
    ensure_column(
        conn,
        "keys",
        "available_days",
        "available_days TEXT NOT NULL DEFAULT ''",
    )?;
    ensure_column(
        conn,
        "keys",
        "available_start",
        "available_start TEXT NOT NULL DEFAULT ''",
    )?;
    ensure_column(
        conn,
        "keys",
        "available_end",
        "available_end TEXT NOT NULL DEFAULT ''",
    )?;
    ensure_column(conn, "keys", "note", "note TEXT NOT NULL DEFAULT ''")?;
    // v3（P1）：点数账户拆分——gift_balance（当前有效赠送点数）+ gift_grants 明细表
    ensure_column(
        conn,
        "quotas",
        "gift_balance",
        "gift_balance REAL NOT NULL DEFAULT 0",
    )?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS gift_grants (
            id         INTEGER PRIMARY KEY AUTOINCREMENT,
            user_id    INTEGER NOT NULL REFERENCES users(id),
            amount     REAL NOT NULL DEFAULT 0,
            granted_at TEXT NOT NULL DEFAULT (datetime('now')),
            expires_at TEXT NOT NULL DEFAULT '',
            status     TEXT NOT NULL DEFAULT 'active'
        );",
    )?;
    // v4（P2-C）：部门/加额审批——users.dept_id + departments / raise_requests 表
    ensure_column(conn, "users", "dept_id", "dept_id INTEGER")?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS departments (
            id         INTEGER PRIMARY KEY AUTOINCREMENT,
            name       TEXT NOT NULL UNIQUE,
            quota      REAL NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL DEFAULT (datetime('now'))
        );
        CREATE TABLE IF NOT EXISTS raise_requests (
            id          INTEGER PRIMARY KEY AUTOINCREMENT,
            user_id     INTEGER NOT NULL REFERENCES users(id),
            amount      REAL NOT NULL DEFAULT 0,
            reason      TEXT NOT NULL DEFAULT '',
            status      TEXT NOT NULL DEFAULT 'pending',
            created_at  TEXT NOT NULL DEFAULT (datetime('now')),
            reviewed_by INTEGER,
            reviewed_at TEXT
        );",
    )?;
    // v5（rant 2026-08-18T18:10:18）：models.context_window（OpenAI 兼容 /v1/models 用，
    // 默认 1048576；seed 时以 context_length 覆盖）
    ensure_column(
        conn,
        "models",
        "context_window",
        "context_window INTEGER NOT NULL DEFAULT 1048576",
    )?;
    // v6（rant 2026-08-19T14:36:19）：注册邮箱验证——users.verified + email_verifications 表。
    // 注意：verified 默认 1（存量用户视为已信任，升级不锁号；新注册显式写 0 待验证）
    ensure_column(
        conn,
        "users",
        "verified",
        "verified INTEGER NOT NULL DEFAULT 1",
    )?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS email_verifications (
            id         INTEGER PRIMARY KEY AUTOINCREMENT,
            email      TEXT NOT NULL UNIQUE,
            code_hash  TEXT NOT NULL,
            expires_at TEXT NOT NULL,
            attempts   INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL DEFAULT (datetime('now'))
        );",
    )?;
    // v7（rant 2026-08-19T20:40:29）：管理员模型信息 CRUD——
    // models 补 context_length / max_output / vision / cache_hit_input_per_m
    //（context_window 为 OpenAI 兼容 /v1/models 字段，与 context_length 并列保留）
    ensure_column(
        conn,
        "models",
        "context_length",
        "context_length INTEGER NOT NULL DEFAULT 0",
    )?;
    ensure_column(
        conn,
        "models",
        "max_output",
        "max_output INTEGER NOT NULL DEFAULT 0",
    )?;
    ensure_column(
        conn,
        "models",
        "vision",
        "vision INTEGER NOT NULL DEFAULT 0",
    )?;
    ensure_column(
        conn,
        "models",
        "cache_hit_input_per_m",
        "cache_hit_input_per_m REAL NOT NULL DEFAULT 0",
    )?;
    // v8（rant 2026-08-20T10:17:27）：计费区分缓存命中/未命中——
    // usage_records 补 cached_tokens（缓存命中输入 token 数，settle 时写入）
    ensure_column(
        conn,
        "usage_records",
        "cached_tokens",
        "cached_tokens REAL NOT NULL DEFAULT 0",
    )?;
    // v9（rant 2026-08-20T11:58:40）：DeepSeek 高峰时段（北京 9-12/14-18）价格翻倍——
    // models 补 peak_* 高峰价三字段（缺省 0 = 不启用高峰计费，沿用空闲价）
    ensure_column(
        conn,
        "models",
        "peak_input_per_m",
        "peak_input_per_m REAL NOT NULL DEFAULT 0",
    )?;
    ensure_column(
        conn,
        "models",
        "peak_cache_hit_input_per_m",
        "peak_cache_hit_input_per_m REAL NOT NULL DEFAULT 0",
    )?;
    ensure_column(
        conn,
        "models",
        "peak_output_per_m",
        "peak_output_per_m REAL NOT NULL DEFAULT 0",
    )?;
    // v10（rant 2026-08-21T14:53:20）：单次调用 token 消耗明细——输入/缓存命中/输出——
    // transactions 补 cached_tokens + output_tokens（输入 = tokens − cached − output 可推导），
    // usage_records 补 output_tokens（与 cached_tokens 同模式）
    ensure_column(
        conn,
        "transactions",
        "cached_tokens",
        "cached_tokens REAL NOT NULL DEFAULT 0",
    )?;
    ensure_column(
        conn,
        "transactions",
        "output_tokens",
        "output_tokens REAL NOT NULL DEFAULT 0",
    )?;
    ensure_column(
        conn,
        "usage_records",
        "output_tokens",
        "output_tokens REAL NOT NULL DEFAULT 0",
    )?;
    // v11（rant 2026-08-22T17:21:39 需求 2）：交易记录表头重构——
    // transactions 补 api_key_id（分发 key 关联字段，Key 列显示 api_keys.name；
    // 历史行无此字段 → NULL，前端兜底走 key_label / 交易类型说明）
    ensure_column(conn, "transactions", "api_key_id", "api_key_id INTEGER")?;
    // v12（rant 2026-08-25T12:02:13）：transactions 查询性能——summary/COUNT/list 原先
    // 全表扫描 + 3 LEFT JOIN（dev 库 23079 行）；建 (user_id) 前缀复合索引覆盖筛选/排序/翻页/时间范围
    conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_transactions_user_id ON transactions(user_id);
         CREATE INDEX IF NOT EXISTS idx_transactions_user_id_id ON transactions(user_id, id DESC);
         CREATE INDEX IF NOT EXISTS idx_transactions_user_id_time ON transactions(user_id, time);
         CREATE INDEX IF NOT EXISTS idx_transactions_user_id_type ON transactions(user_id, type);",
    )?;
    // v14（rant 2026-09-14T16:51:14）：月聚合查询在 NAS 上要 4~10s。真因不是 NAS 吞吐
    // （实测 NAS 4KB 热读 1.9µs，与本地盘同级），而是**一次查询要摸多少页** ——
    // `strftime('%Y-%m', time) = strftime('%Y-%m', 'now')` 把索引列包在函数里 ⇒ 索引失效
    // ⇒ 全表扫描。v14 做两件事：
    //   (1) 应用层把那 12 处谓词改成**闭区间**（见 routes/*.rs；语义等价且索引可用）；
    //   (2) 本步补齐索引，覆盖此前**无索引可用**的两条路径。
    // 同库同查询实测：strftime 3845ms → 范围谓词 2321ms → 覆盖索引 119ms（18~32x）。
    conn.execute_batch(
        // transactions 的「月聚合」有两种读法，各给一条覆盖索引：
        //   - 带 user_id（wallet.rs 的 summary / dashboard 月聚合）⇒ 只扫 (user_id,time,type,pts)
        //   - 全库、无 user_id（ops.rs 的 month_in / month_out）⇒ (time,type,pts)
        "CREATE INDEX IF NOT EXISTS idx_transactions_user_id_time_type_pts
             ON transactions(user_id, time, type, pts);
         CREATE INDEX IF NOT EXISTS idx_transactions_time_type_pts
             ON transactions(time, type, pts);
         -- usage_records 此前**零索引**（全表扫 4525ms → 加 (time) 后 84ms）
         CREATE INDEX IF NOT EXISTS idx_usage_records_time ON usage_records(time);
         -- (user_id, time)：admin.rs 的按成员 LEFT JOIN 走这个前缀
         CREATE INDEX IF NOT EXISTS idx_usage_records_user_id_time ON usage_records(user_id, time);",
    )?;
    // v15（rant 2026-09-14T21:15:02）：这两条索引此前只在 dev/prod 主库**手工**建过
    //（2026-09-14 21:00 事故的应急缓解），**未进迁移** ⇒ 任何新部署仍会踩到同样的慢查询。
    // 补进迁移，让全新库拿到与主库一致的执行计划：
    //   - 7 列覆盖索引：summary 的 `SUM(t.pts / t.tokens / t.cached_tokens / t.output_tokens)`
    //     只碰 `t.*`，只有把这些列全包住一条索引才不必逐行回表（dev 实测 22.6s → 0.21s）；
    //   - (key_id, type, pts)：`sharing.rs::sharing_row` 的
    //     `SELECT SUM(pts) WHERE key_id = ?1 AND type = 'earn'` 原先 `SCAN transactions`
    //     全表（实测 4.78s → 0.09s），共享页每行一次。
    // 用 IF NOT EXISTS：dev/prod 已有同名索引（手工创建），迁移不得失败。
    conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_transactions_user_id_time_type_pts_tokens
             ON transactions(user_id, time, type, pts, tokens, cached_tokens, output_tokens);
         CREATE INDEX IF NOT EXISTS idx_transactions_key_id_type_pts
             ON transactions(key_id, type, pts);",
    )?;
    // v17（rant 2026-10-16T14:08:14 第 2 步）：分档价随模型行落库。档位是**变长**的一组
    // 结构（config `[[models.tiers]]`），故存成模型行自己的一列 JSON 文本，而不是另立
    // `model_tiers` 表：后者要多管一份生命周期（seed 的 stale 删除、admin 的 remove/patch
    // 都得跟着级联，漏一处就留下指向已删模型的孤儿档），而列与行同生共死、读侧也只多取
    // 一列（`dao::get_model_price` 在同一个查询里取回）。空数组 `[]` = 不启用分档。
    ensure_column(
        conn,
        "models",
        "tiers_json",
        "tiers_json TEXT NOT NULL DEFAULT '[]'",
    )?;
    // v18（#432）：缓存写入（cache creation）token 计量。三列全是加性补列，不动
    // `SCHEMA_VERSION` —— 版本号留给**加列表达不了**的形态（与 `cache_hit_input_per_m` /
    // `peak_*` / `tiers_json` 的先例一致）。
    //
    // 缺省 0 = 不收费 ⇒ **老库升级后没有任何一笔已发生的账发生变化**：`cache_write_tokens`
    // 补 0、`cache_write_input_per_m` 补 0，而 0 价的收费额恒为 0。
    //
    // `tokens` 列的语义**不变**：仍是 input + cached + output。读侧有 5 处按
    // `tokens - cached_tokens - output_tokens` 反推「输入 token」（`routes/wallet.rs` 的排序键
    // 与两条聚合、`db.rs` 的月用量聚合），把缓存写并进 `tokens` 会让每个上报了缓存写的
    // Anthropic 请求在界面上凭空多出一段「输入」—— 故缓存写单独记一列，不进总数。
    ensure_column(
        conn,
        "models",
        "cache_write_input_per_m",
        "cache_write_input_per_m REAL NOT NULL DEFAULT 0",
    )?;
    ensure_column(
        conn,
        "usage_records",
        "cache_write_tokens",
        "cache_write_tokens REAL NOT NULL DEFAULT 0",
    )?;
    ensure_column(
        conn,
        "transactions",
        "cache_write_tokens",
        "cache_write_tokens REAL NOT NULL DEFAULT 0",
    )?;
    // v16（rant 2026-10-09T12:28:58 验收项 1）：交易明细的**可加汇总表** —— 维度 = 类型 + 用户 +
    // 模型 + key（两个身份都进维度，见 `tx_rollup` 模块头）+ 状态 + 时间（分钟级）；可加量 =
    // `pts` 与各 token 的 `SUM` + 行数 `COUNT`。折叠逻辑在 `src/tx_rollup.rs`；本步只建表。
    //
    // 两点是承重的，不是风格：
    //   (1) 唯一索引 = 汇总结算的**定义**：同一桶的后续批次走 `ON CONFLICT` 原地累加 ⇒
    //       一个桶恰好一行，读侧不需要二次聚合。两个 key 列用 `IFNULL(...,0)` 归一后再进索引
    //       —— rowid 从 1 起，0 即「没有 key」；若让 NULL 进索引，SQLite 视其为互不相等，
    //       同桶第二批会**再插一行**。
    //   (2) `up_to_id` = 汇总水位（本行已折叠到的最大 `transactions.id`）。不另立进度文件：
    //       水位与数据同一次事务落盘，不存在「数据进了、水位没进」的中间态。
    //
    // 另外三条索引是**读侧**（`tx_facts` 读模型视图）要用的，写在同一个 `IF NOT EXISTS` 批次里
    // ⇒ 老库开库即补上：
    //   * `(up_to_id)`：视图的明细臂以 `t.id > MAX(up_to_id)` 划界，而 `MAX(...)` **没有索引
    //     就是每次查询全表扫汇总表**（20 万桶实测 6.8ms，两条臂合计只要 0.6ms —— 头重脚轻）；
    //     有索引时 `MAX` 退化成取末项。
    //   * `(user_id, bucket)`：唯一索引的前缀只到 `user_id`（`bucket` 在末位）⇒ 用户维度的
    //     时间窗谓词用不上它，只能扫该用户的全部桶（实测 8.6ms → 0.6ms）。
    //   * `(type, bucket)`：ops 的全库月窗口没有 `user_id`，走这条。
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS transactions_rollup (
            id            INTEGER PRIMARY KEY AUTOINCREMENT,
            bucket        TEXT NOT NULL,
            user_id       INTEGER NOT NULL,
            model         TEXT NOT NULL DEFAULT '',
            key_id        INTEGER NOT NULL DEFAULT 0,
            api_key_id    INTEGER NOT NULL DEFAULT 0,
            type          TEXT NOT NULL DEFAULT '',
            status        TEXT NOT NULL DEFAULT '',
            row_count     INTEGER NOT NULL DEFAULT 0,
            pts           REAL NOT NULL DEFAULT 0,
            tokens        REAL NOT NULL DEFAULT 0,
            cached_tokens REAL NOT NULL DEFAULT 0,
            output_tokens REAL NOT NULL DEFAULT 0,
            up_to_id      INTEGER NOT NULL DEFAULT 0
        );
        CREATE UNIQUE INDEX IF NOT EXISTS idx_transactions_rollup_bucket
            ON transactions_rollup(user_id, model, key_id, api_key_id, type, status, bucket);
        CREATE INDEX IF NOT EXISTS idx_transactions_rollup_up_to
            ON transactions_rollup(up_to_id);
        CREATE INDEX IF NOT EXISTS idx_transactions_rollup_user_bucket
            ON transactions_rollup(user_id, bucket);
        CREATE INDEX IF NOT EXISTS idx_transactions_rollup_type_bucket
            ON transactions_rollup(type, bucket);",
    )?;
    // v18（rant 2026-11-09T14:43:55）：GitHub 身份即账号 —— `users` 补两列 + 一个部分唯一索引。
    //
    // 为什么是「加列」而不是重建表：`email` / `password_hash` 是 NOT NULL，重建能让它们可空，
    // 但那样全仓**每一个** `SELECT ... email FROM users` 的读取点都得改成容忍 NULL（管理端
    // 用户列表、运营报表…），一处迁移会扩散成跨模块重写。GitHub 账号因此仍然写一个 `email`，
    // 取值是 GitHub **公布**的 noreply 地址 `<id>+<login>@users.noreply.github.com`（寄到它会进
    // 该账号收件箱，不是编造的占位串），口令列写 '' —— `auth::verify_password` 对空 PHC 串恒
    // 返回 false，故这类账号不可能用邮箱 + 口令登录。
    //
    // 身份认 `github_id`（GitHub 的稳定数字 id），**不认 login**：login 可以改名，拿它当键会在
    // 改名那天建出第二个账号。部分唯一索引把「非 GitHub 账号」排除在外（它们的值是 ''）。
    ensure_column(
        conn,
        "users",
        "github_id",
        "github_id TEXT NOT NULL DEFAULT ''",
    )?;
    ensure_column(
        conn,
        "users",
        "github_login",
        "github_login TEXT NOT NULL DEFAULT ''",
    )?;
    conn.execute_batch(
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_users_github_id
            ON users(github_id) WHERE github_id <> '';",
    )?;
    // v19（宿主 2026-12-28）：用户反馈 —— 普通用户直接提交、管理员集中查看与处理。
    // 一张表：内容 + 状态（open / resolved）+ 管理员回复；`handled_by` 记最后处理的管理员。
    // 老库开库即建（IF NOT EXISTS），新库由上面的建表批次同时建出同一张表。
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS feedback (
            id         INTEGER PRIMARY KEY AUTOINCREMENT,
            user_id    INTEGER NOT NULL REFERENCES users(id),
            content    TEXT NOT NULL,
            status     TEXT NOT NULL DEFAULT 'open',
            reply      TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now')),
            handled_by INTEGER
        );
        CREATE INDEX IF NOT EXISTS idx_feedback_status ON feedback(status);
        CREATE INDEX IF NOT EXISTS idx_feedback_user_id ON feedback(user_id);",
    )?;
    // schema_version 记录**最高的**已迁移版本。⚠️ 必须用 MAX 读：该表没有唯一约束，
    // 而 `INSERT OR REPLACE` 在无冲突时就是普通 INSERT —— 只读第一行的话
    // `v < SCHEMA_VERSION` 会永远为真，每次启动都追加一行（`atp-data/aitokenpool.db`
    // 实测已累积 22 行：7,8,8,8,9×13,10,10），任何版本门控也随之失效。
    let v: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_version",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    // v13（共享页「已用 / 额度」单位修复）：`keys.used` 的语义从「token 数」改为「点数」
    // （与 `keys.quota` 同单位）。老库只在这一步重算一次；重算值由账本唯一确定 ⇒ 幂等。
    if v < 13 {
        let healed = keys_used_from_ledger(conn)?;
        if healed > 0 {
            log::info!("keys.used 单位迁移：按账本重算 {healed} 条 key 的已用点数");
        }
    }
    if v < SCHEMA_VERSION {
        conn.execute(
            "INSERT OR REPLACE INTO schema_version (version) VALUES (?1)",
            [SCHEMA_VERSION],
        )?;
    }
    // 读模型视图（rant 2026-10-09T12:28:58 验收项 1 读侧）：`tx_facts = 汇总行 ∪ 未折叠明细`。
    // 它不进 `SCHEMA_VERSION` —— 视图的**定义是代码**，每次开库按 `tx_rollup` 的声明重建
    // （故不存在「旧库里的定义陈旧」这一态），没有数据要迁移。
    crate::tx_facts::ensure_view(conn)?;
    Ok(())
}

/// v13 数据修复：把 `keys.used` 从「token 累计」重算为「该 key 消耗的**点数**」。
///
/// 真源是账本：`used = SUM(transactions.pts WHERE key_id = keys.id AND type = 'consume')`。
/// 这正是修复后的 `billing::settle` 所维护的不变量（每次 settle 加一笔记为 `p.pts` 的 consume 行），
/// 所以对已修复的库重复执行是**空操作**；没有任何 consume 行的 key 归 0。
/// 返回被更新的 key 行数。
fn keys_used_from_ledger(conn: &Connection) -> Result<usize> {
    let n = conn
        .execute(
            "UPDATE keys SET used = COALESCE((SELECT SUM(t.pts) FROM transactions t \
             WHERE t.key_id = keys.id AND t.type = 'consume'), 0)",
            [],
        )
        .with_context(|| "按账本重算 keys.used 失败".to_string())?;
    Ok(n)
}

/// 幂等补列：列不存在才 ALTER TABLE ADD COLUMN
fn ensure_column(conn: &Connection, table: &str, column: &str, ddl: &str) -> Result<()> {
    let sql = format!("SELECT 1 FROM pragma_table_info('{table}') WHERE name = ?1");
    let exists: bool = conn
        .prepare(&sql)?
        .exists([column])
        .with_context(|| format!("检查列 {table}.{column} 失败"))?;
    if !exists {
        conn.execute(&format!("ALTER TABLE {table} ADD COLUMN {ddl}"), [])
            .with_context(|| format!("为 {table} 添加列 {column} 失败"))?;
    }
    Ok(())
}

/// 上游 key 加密迁移：旧明文占位（非 v1: 前缀）→ 启动时自动加密
/// 返回迁移条数；已加密 / 已迁移的 key 原样保留
pub fn migrate_key_encryption(conn: &Connection, crypto: &crate::crypto::Crypto) -> Result<usize> {
    let mut stmt = conn.prepare("SELECT id, encrypted_key FROM keys")?;
    let rows: Vec<(i64, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut n = 0usize;
    for (id, stored) in rows {
        if stored.starts_with(crate::crypto::PREFIX) {
            continue; // 已是 v1 密文
        }
        let cipher = crypto.encrypt(stored.as_bytes())?;
        conn.execute(
            "UPDATE keys SET encrypted_key = ?1 WHERE id = ?2",
            rusqlite::params![cipher, id],
        )?;
        n += 1;
    }
    if n > 0 {
        log::info!("密钥加密迁移完成：{n} 条明文 key 已加密");
    }
    Ok(n)
}

/// 首次启动自动创建初始管理员（rant 2026-08-19T14:35:05：开源项目惯例——安装完应有默认管理员）。
/// - 仅当 users 表为空时创建：`admin@aitokenpool.local` + 随机 16 位字母数字密码（非硬编码）
///   + 其 quotas 账户（balance=0）；不创建 demo/ops 账号、不种余额、不种占位 key。
/// - 幂等：已有用户则跳过（重启不重复），返回 `None`；创建成功返回明文密码
///   （由调用方打印到启动日志，仅首次、明确标注「初始管理员密码，请立即修改」）。
pub fn bootstrap_admin(conn: &Connection) -> Result<Option<String>> {
    use rand::distributions::Alphanumeric;
    use rand::Rng;

    let users: i64 = conn.query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))?;
    if users > 0 {
        return Ok(None);
    }
    let pw: String = rand::thread_rng()
        .sample_iter(&Alphanumeric)
        .take(16)
        .map(char::from)
        .collect();
    let hash = crate::auth::hash_password(&pw)?;
    conn.execute(
        "INSERT INTO users (email, password_hash, name, role) VALUES (?1, ?2, '管理员', 'admin')",
        rusqlite::params!["admin@aitokenpool.local", hash],
    )?;
    let id = conn.last_insert_rowid();
    conn.execute(
        "INSERT OR IGNORE INTO quotas (user_id, balance) VALUES (?1, 0)",
        [id],
    )?;
    Ok(Some(pw))
}

/// 测试专用：自建测试用户（demo/admin/ops + 配额 + 占位 key），复刻旧 seed() 行为。
/// 生产 open() 不再种任何数据（rant 2026-08-19T10:41:03：移除所有 demo 种子数据，一律生产标准）。
#[cfg(test)]
pub(crate) fn seed_test_users(conn: &Connection) -> Result<()> {
    use crate::auth::hash_password;

    let demo_id: Option<i64> = conn
        .query_row(
            "SELECT id FROM users WHERE email = ?1",
            ["demo@aitokenpool.local"],
            |r| r.get(0),
        )
        .ok();
    let demo_id = match demo_id {
        Some(id) => id,
        None => {
            let hash = hash_password("demo1234")?;
            conn.execute(
                "INSERT INTO users (email, password_hash, name, role) VALUES (?1, ?2, 'demo', 'user')",
                rusqlite::params!["demo@aitokenpool.local", hash],
            )?;
            conn.last_insert_rowid()
        }
    };
    // 点数账户（seed 余额 12471，对齐 UI mock D.USER.balance）
    conn.execute(
        "INSERT OR IGNORE INTO quotas (user_id, balance) VALUES (?1, 12471)",
        [demo_id],
    )?;
    // 示例上游 key（占位密钥 + deepseek paygo plan；仅 keys 表为空时插入一次）
    let key_count: i64 = conn.query_row("SELECT COUNT(*) FROM keys", [], |r| r.get(0))?;
    if key_count == 0 {
        conn.execute(
            "INSERT INTO keys (provider, plan, model, status, owner_id, encrypted_key, quota, used) \
             VALUES ('deepseek', 'deepseek-paygo', 'deepseek-flash', 'on', ?1, 'sk-placeholder-encrypted', 1000, 0)",
            [demo_id],
        )?;
    }

    // 管理员账号：admin@aitokenpool.local / admin1234，role=admin
    let admin_id: Option<i64> = conn
        .query_row(
            "SELECT id FROM users WHERE email = ?1",
            ["admin@aitokenpool.local"],
            |r| r.get(0),
        )
        .ok();
    if admin_id.is_none() {
        let hash = hash_password("admin1234")?;
        conn.execute(
            "INSERT INTO users (email, password_hash, name, role) VALUES (?1, ?2, '管理员', 'admin')",
            rusqlite::params!["admin@aitokenpool.local", hash],
        )?;
        let id = conn.last_insert_rowid();
        conn.execute(
            "INSERT OR IGNORE INTO quotas (user_id, balance) VALUES (?1, 0)",
            [id],
        )?;
    }

    // 运营者账号：ops@aitokenpool.local / ops1234，role=ops
    let ops_id: Option<i64> = conn
        .query_row(
            "SELECT id FROM users WHERE email = ?1",
            ["ops@aitokenpool.local"],
            |r| r.get(0),
        )
        .ok();
    if ops_id.is_none() {
        let hash = hash_password("ops1234")?;
        conn.execute(
            "INSERT INTO users (email, password_hash, name, role) VALUES (?1, ?2, '运营者', 'ops')",
            rusqlite::params!["ops@aitokenpool.local", hash],
        )?;
        let id = conn.last_insert_rowid();
        conn.execute(
            "INSERT OR IGNORE INTO quotas (user_id, balance) VALUES (?1, 0)",
            [id],
        )?;
    }
    Ok(())
}

/// models 表种子（启动时同步）：config.toml [[models]] 唯一真源
///（rant 2026-08-20T10:27:13：移除 models.json + price_overrides 双层机制）
///（rant 2026-08-20T11:58:33：upsert 之外同步删除 config 已移除的模型，避免市场幽灵模型）
/// 语义：config 全量权威——启动后 models 表 = config [[models]]（admin 运行时增改在下次启动被 config 覆盖/清掉）
///
/// **覆盖与删除都必须留痕**（issue #440）：此前两者都是静默的，操作者在管理界面改的价格
/// 会在下次启动被还原而没有任何痕迹。判定在 [`seed_models_report`]，本函数只负责逐行打日志：
/// 每个被覆盖的行一条 `warn`（带列名与「数据库里的旧值 → config 值」），每个被删除的行一条 `warn`。
pub fn seed_models(conn: &Connection, cfg: &crate::config::Config) -> Result<()> {
    let report = seed_models_report(conn, cfg)?;
    for o in &report.overridden {
        log::warn!("{}", o.message());
    }
    for (p, m) in &report.removed {
        log::warn!("{}", removal_message(p, m));
    }
    log::info!(
        "models seed：{} 行 upsert（来源 config.toml [[models]]），覆盖 {} 行价格，删除 {} 行 config 已移除模型",
        report.upserted,
        report.overridden.len(),
        report.removed.len()
    );
    Ok(())
}

/// [`seed_models`] 的判定部分：同步 `models` 表，并报告「被 config 覆盖的行」与「被删除的行」。
///
/// 不打印任何日志，因此可测：issue #440 的验收要求有一半正是「没有改动的库再 seed 不产生任何覆盖」
/// （否则每次启动都刷一遍警告，真正的覆盖就被埋了）。
fn seed_models_report(conn: &Connection, cfg: &crate::config::Config) -> Result<SeedReport> {
    let before = stored_prices(conn)?;
    let mut overridden: Vec<PriceOverride> = Vec::new();
    let mut n = 0u32;
    for m in &cfg.models {
        // 分档价随行落库（v17，rant 2026-10-16T14:08:14 第 2 步）：序列化成 JSON 文本。
        // `Config::validate` 已保证各档 from_tokens > 0 且严格递增 ⇒ 读侧不必再排序。
        let tiers_json = serde_json::to_string(&m.tiers)
            .with_context(|| format!("序列化 model[{}/{}] 的分档价失败", m.provider, m.model))?;
        conn.execute(
            "INSERT INTO models (provider, model, currency, input_per_m, output_per_m, context_window, context_length, max_output, vision, cache_hit_input_per_m, cache_write_input_per_m, peak_input_per_m, peak_cache_hit_input_per_m, peak_output_per_m, tiers_json, updated_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, datetime('now')) \
             ON CONFLICT(provider, model) DO UPDATE SET \
               currency = excluded.currency, \
               input_per_m = excluded.input_per_m, \
               output_per_m = excluded.output_per_m, \
               context_window = excluded.context_window, \
               context_length = excluded.context_length, \
               max_output = excluded.max_output, \
               vision = excluded.vision, \
               cache_hit_input_per_m = excluded.cache_hit_input_per_m, \
               cache_write_input_per_m = excluded.cache_write_input_per_m, \
               peak_input_per_m = excluded.peak_input_per_m, \
               peak_cache_hit_input_per_m = excluded.peak_cache_hit_input_per_m, \
               peak_output_per_m = excluded.peak_output_per_m, \
               tiers_json = excluded.tiers_json, \
               updated_at = datetime('now')",
            rusqlite::params![
                m.provider,
                m.model,
                m.currency,
                m.input_per_m,
                m.output_per_m,
                m.context_length,
                m.context_length,
                m.max_output,
                m.vision as i64,
                m.cache_hit_input_per_m,
                m.cache_write_input_per_m,
                m.peak_input_per_m,
                m.peak_cache_hit_input_per_m,
                m.peak_output_per_m,
                tiers_json,
            ],
        )?;
        // issue #440：这一行的价格在库里是什么、config 要把它改成什么 —— 只有真的变了才报告。
        if let Some(stored) = before.get(&(m.provider.clone(), m.model.clone())) {
            let columns = price_columns_changed(stored, m);
            if !columns.is_empty() {
                overridden.push(PriceOverride {
                    provider: m.provider.clone(),
                    model: m.model.clone(),
                    columns,
                });
            }
        }
        n += 1;
    }
    // 同步删除 config 中已移除的模型。⚠️ **不变量**：`models` 行是路由键 `keys.model` 的**计价依赖** ——
    // 一把 `status='on'` 的 key 若其 (provider, model) 在目录里没有行，仍会被 `find_keys_by_model` 选中，
    // 但路由入口的计价门会把它滤掉 ⇒ 调用被拒（503「无法计价」，R156）。因此**删除/改名一个
    // (provider, model) 之前，必须处理引用它的 key**；本函数与 `admin_models::{remove, patch}` 是全部三个
    // 写入者，都受此约束。权威执行点是路由入口（`gateway::forward{,_stream}` 在发往上游前要求该
    // (provider, model) 可取价）与创建入口（`sharing::create`）；此处只记约束、**不做数据清理** ——
    // `keys` 是用户数据，绝不因目录变动被改写。
    let mut removed: Vec<(String, String)> = Vec::new();
    let stale: Vec<(String, String)> = {
        let mut stmt = conn
            .prepare("SELECT provider, model FROM models")
            .context("prepare models scan")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        let mut v = Vec::new();
        for row in rows {
            let (p, m) = row?;
            if !cfg
                .models
                .iter()
                .any(|cm| cm.provider == p && cm.model == m)
            {
                v.push((p, m));
            }
        }
        v
    };
    for (p, m) in &stale {
        conn.execute(
            "DELETE FROM models WHERE provider = ?1 AND model = ?2",
            rusqlite::params![p, m],
        )?;
        removed.push((p.clone(), m.clone()));
    }
    Ok(SeedReport {
        upserted: n,
        overridden,
        removed,
    })
}

/// `models` 表里一行参与计费的标量价格 + 币种 —— [`seed_models`] 的比对对象（issue #440）。
///
/// 刻意**不含** `tiers_json`：分档价是 config 专有字段（管理接口不表达它，`admin_models::patch`
/// 一律清成 `[]`），而本函数要报的是「操作者在面板里改的那个数字被换回去了」，把整段 JSON
/// 塞进启动日志既不读也不像价目。档位价的覆盖仍会发生，只是不在这条日志里。
struct StoredPrices {
    currency: String,
    input_per_m: f64,
    output_per_m: f64,
    cache_hit_input_per_m: f64,
    cache_write_input_per_m: f64,
    peak_input_per_m: f64,
    peak_cache_hit_input_per_m: f64,
    peak_output_per_m: f64,
}

/// 一次 seed 把某行的价格从库里的值改成了 config 的值。
#[derive(Debug, Clone, PartialEq)]
struct PriceOverride {
    provider: String,
    model: String,
    /// `(列名, 数据库里的旧值, config.toml 的新值)`；只列真正改变了的列
    columns: Vec<(&'static str, String, String)>,
}

impl PriceOverride {
    /// 启动日志里的那一行：点名模型，逐列写「旧值 → 新值」。
    fn message(&self) -> String {
        let cols: Vec<String> = self
            .columns
            .iter()
            .map(|(name, old, new)| format!("{name}: {old} → {new}"))
            .collect();
        format!(
            "models seed：覆盖 {}/{} 的价格 —— {}（config.toml [[models]] 为准）",
            self.provider,
            self.model,
            cols.join("，")
        )
    }
}

/// 删除一个 config 已不存在的行时留下的日志：点名 provider/model。
fn removal_message(provider: &str, model: &str) -> String {
    format!(
        "models seed：删除 models 行 {provider}/{model} —— config.toml [[models]] 中没有它（在管理界面新增的模型行就是在这一步消失的）"
    )
}

/// 一次 seed 对 `models` 表的可见影响。
#[derive(Debug, Default, Clone)]
struct SeedReport {
    upserted: u32,
    /// 库里的价格与 config 不同、本次被 config 覆盖的行
    overridden: Vec<PriceOverride>,
    /// 库里存在而 config 已无、本次被删除的行 `(provider, model)`
    removed: Vec<(String, String)>,
}

/// 读出 `models` 表当前存的全部价格，按 `(provider, model)` 索引。
fn stored_prices(conn: &Connection) -> Result<HashMap<(String, String), StoredPrices>> {
    let mut stmt = conn
        .prepare(
            "SELECT provider, model, currency, input_per_m, output_per_m, cache_hit_input_per_m, \
                    cache_write_input_per_m, peak_input_per_m, peak_cache_hit_input_per_m, peak_output_per_m \
             FROM models",
        )
        .context("prepare models price scan")?;
    let rows = stmt.query_map([], |r| {
        Ok((
            (r.get::<_, String>(0)?, r.get::<_, String>(1)?),
            StoredPrices {
                currency: r.get(2)?,
                input_per_m: r.get(3)?,
                output_per_m: r.get(4)?,
                cache_hit_input_per_m: r.get(5)?,
                cache_write_input_per_m: r.get(6)?,
                peak_input_per_m: r.get(7)?,
                peak_cache_hit_input_per_m: r.get(8)?,
                peak_output_per_m: r.get(9)?,
            },
        ))
    })?;
    let mut map = HashMap::new();
    for row in rows {
        let (k, v) = row?;
        map.insert(k, v);
    }
    Ok(map)
}

/// 逐列比对「库里存的价格」与 config，只收真正改变了的列。
///
/// 浮点用 `1e-9` 容差：SQLite 的 REAL 是 f64，读写往返无损，容差只为不把表示误差报成改价。
fn price_columns_changed(
    before: &StoredPrices,
    m: &crate::config::Model,
) -> Vec<(&'static str, String, String)> {
    fn push(out: &mut Vec<(&'static str, String, String)>, name: &'static str, old: f64, new: f64) {
        if (old - new).abs() > 1e-9 {
            out.push((name, format!("{old:?}"), format!("{new:?}")));
        }
    }
    let mut out = Vec::new();
    if before.currency != m.currency {
        out.push(("currency", before.currency.clone(), m.currency.clone()));
    }
    push(&mut out, "input_per_m", before.input_per_m, m.input_per_m);
    push(
        &mut out,
        "output_per_m",
        before.output_per_m,
        m.output_per_m,
    );
    push(
        &mut out,
        "cache_hit_input_per_m",
        before.cache_hit_input_per_m,
        m.cache_hit_input_per_m,
    );
    push(
        &mut out,
        "cache_write_input_per_m",
        before.cache_write_input_per_m,
        m.cache_write_input_per_m,
    );
    push(
        &mut out,
        "peak_input_per_m",
        before.peak_input_per_m,
        m.peak_input_per_m,
    );
    push(
        &mut out,
        "peak_cache_hit_input_per_m",
        before.peak_cache_hit_input_per_m,
        m.peak_cache_hit_input_per_m,
    );
    push(
        &mut out,
        "peak_output_per_m",
        before.peak_output_per_m,
        m.peak_output_per_m,
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_db(tag: &str) -> (Connection, std::path::PathBuf) {
        let p = std::env::temp_dir().join(format!("atp_test_{}_{}.db", std::process::id(), tag));
        let _ = std::fs::remove_file(&p);
        let conn = open(p.to_str().unwrap()).expect("open tmp db");
        (conn, p)
    }

    #[test]
    fn migrate_is_idempotent() {
        let (conn, p) = tmp_db("migrate");
        // 二次迁移不报错（重复启动场景）
        migrate(&conn).expect("第二次 migrate 应成功");
        migrate(&conn).expect("第三次 migrate 应成功");
        let v: i64 = conn
            .query_row("SELECT version FROM schema_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(v, SCHEMA_VERSION);
        drop(conn);
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn keys_used_is_healed_from_the_ledger_on_upgrade() {
        let (conn, p) = tmp_db("heal_used");
        conn.execute(
            "INSERT INTO users (id, email, password_hash, name, role) VALUES (1, 'heal@t.local', 'x', 'u', 'user')",
            [],
        )
        .unwrap();
        // ① key 1：列里存着旧的 token 量级（319883396），但账本里该 key 的 consume 点数合计只有 12.5
        // ② key 2：从未被调用（没有 consume 行），列里残留一个旧值 —— 应归 0
        conn.execute(
            "INSERT INTO keys (id, provider, plan, model, status, owner_id, encrypted_key, quota, used) \
             VALUES (1, 'test', 'p', 'm', 'on', 1, 'sk-a', 5000, 319883396)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO keys (id, provider, plan, model, status, owner_id, encrypted_key, quota, used) \
             VALUES (2, 'test', 'p', 'm', 'on', 1, 'sk-b', 1000, 42)",
            [],
        )
        .unwrap();
        for pts in [10.0, 2.5] {
            conn.execute(
                "INSERT INTO transactions (user_id, counterpart, key_id, model, tokens, pts, type, status) \
                 VALUES (1, '2', 1, 'm', 1000000, ?1, 'consume', '成功')",
                rusqlite::params![pts],
            )
            .unwrap();
        }
        // 同一 key 的 earn / topup 行不得计入
        conn.execute(
            "INSERT INTO transactions (user_id, counterpart, key_id, model, tokens, pts, type, status) \
             VALUES (1, '1', 1, 'm', 0, 11.25, 'earn', '成功')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO transactions (user_id, key_id, model, tokens, pts, type, status) \
             VALUES (1, 1, 'recharge', 0, 777.0, 'topup', '成功')",
            [],
        )
        .unwrap();
        // 伪造成修复前的库版本（迁移前是 12）；该表无唯一约束，必须先清掉本库已有的 13 行
        conn.execute("DELETE FROM schema_version", []).unwrap();
        conn.execute("INSERT INTO schema_version (version) VALUES (12)", [])
            .unwrap();

        migrate(&conn).expect("v12 -> v13 迁移应成功");

        let used1: f64 = conn
            .query_row("SELECT used FROM keys WHERE id = 1", [], |r| r.get(0))
            .unwrap();
        assert!(
            (used1 - 12.5).abs() < 1e-9,
            "key 1 的 used 应为 consume 点数合计 12.5，实际 {used1}"
        );
        let used2: f64 = conn
            .query_row("SELECT used FROM keys WHERE id = 2", [], |r| r.get(0))
            .unwrap();
        assert!(
            (used2 - 0.0).abs() < 1e-9,
            "无 consume 账本的 key 应归 0，实际 {used2}"
        );
        let v: i64 = conn
            .query_row(
                "SELECT COALESCE(MAX(version), 0) FROM schema_version",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(v, SCHEMA_VERSION);

        // 二次迁移不得**重跑**修复：往账本追加一笔 3 点 consume 但**不改** keys.used。
        // 若 v<13 的门控失效（重跑），used 会被账本改写成 15.5；正常运行应保持 12.5。
        conn.execute(
            "INSERT INTO transactions (user_id, counterpart, key_id, model, tokens, pts, type, status) \
             VALUES (1, '2', 1, 'm', 0, 3.0, 'consume', '成功')",
            [],
        )
        .unwrap();
        migrate(&conn).expect("第二次迁移应成功");
        let used1b: f64 = conn
            .query_row("SELECT used FROM keys WHERE id = 1", [], |r| r.get(0))
            .unwrap();
        assert!(
            (used1b - 12.5).abs() < 1e-9,
            "v13 之后迁移不得重跑修复（若重跑会变成账本值 15.5），实际 {used1b}"
        );

        drop(conn);
        let _ = std::fs::remove_file(p);
    }

    /// `schema_version` 没有唯一约束，历史启动会把同一版本追加成多行（真库里实测 22 行）。
    /// 版本门控必须按**最高**行判断，否则每次启动都会再追加一行、且所有 `v < N` 的迁移永远重跑。
    #[test]
    fn schema_version_gate_uses_the_highest_recorded_version() {
        let (conn, p) = tmp_db("schemaver");
        conn.execute("DELETE FROM schema_version", []).unwrap();
        for v in [7i64, 9, 9, 10] {
            conn.execute("INSERT INTO schema_version (version) VALUES (?1)", [v])
                .unwrap();
        }

        migrate(&conn).expect("迁移应成功");
        let max: i64 = conn
            .query_row("SELECT MAX(version) FROM schema_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(max, SCHEMA_VERSION);
        let n1: i64 = conn
            .query_row("SELECT COUNT(*) FROM schema_version", [], |r| r.get(0))
            .unwrap();

        // 第二次迁移：起点已是最高版本 ⇒ 不得再追加行（按最旧行读则会每轮 +1）
        migrate(&conn).expect("第二次迁移应成功");
        let n2: i64 = conn
            .query_row("SELECT COUNT(*) FROM schema_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n1, n2, "已是最新版本时重复迁移不得再追加 schema_version 行");

        drop(conn);
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn transactions_perf_indexes_created_on_migrate() {
        // v12（rant 2026-08-25T12:02:13）：transactions 性能索引在迁移时建好
        //（summary/COUNT/list 原先全表扫描 + 3 LEFT JOIN，dev 库 23079 行）
        // v14（rant 2026-09-14T16:51:14）：补两条**覆盖索引**给月聚合（带/不带 user_id 各一）
        // v15（rant 2026-09-14T21:15:02）：补两条事故应急索引（summary 的 7 列覆盖索引 +
        // sharing 的 (key_id, type, pts)）
        let (conn, p) = tmp_db("txidx");
        // 按**表**取索引，不按名字前缀：v16 的汇总表另有一枚 `idx_transactions_rollup_bucket`，
        // 前缀判据会把它当成 transactions 的索引拉进来（名字只是巧合，不是归属）。
        let names: Vec<String> = conn
            .prepare(
                "SELECT name FROM sqlite_master WHERE type = 'index' AND tbl_name = 'transactions' \
                 AND name LIKE 'idx_%' ORDER BY name",
            )
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap();
        assert_eq!(
            names,
            vec![
                "idx_transactions_key_id_type_pts",
                "idx_transactions_time_type_pts",
                "idx_transactions_user_id",
                "idx_transactions_user_id_id",
                "idx_transactions_user_id_time",
                "idx_transactions_user_id_time_type_pts",
                "idx_transactions_user_id_time_type_pts_tokens",
                "idx_transactions_user_id_type",
            ],
            "八个性能索引都应建好（v12 四条 + v14 两条 + v15 两条）"
        );
        drop(conn);
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn v14_usage_indexes_and_schema_version() {
        // v14 的另一半：usage_records 此前**零索引**（月聚合/按小时聚合全表扫）。
        // 这条断言同时把版本门禁钉住：迁移后 MAX(version) 必须是 SCHEMA_VERSION，
        // 且再迁一次不得追加行（`INSERT OR REPLACE` 在无唯一约束时不会去重）。
        let (conn, p) = tmp_db("usgidx");
        let names: Vec<String> = conn
            .prepare(
                "SELECT name FROM sqlite_master WHERE type = 'index' AND name LIKE 'idx_usage_records_%' ORDER BY name",
            )
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap();
        assert_eq!(
            names,
            vec!["idx_usage_records_time", "idx_usage_records_user_id_time"],
            "usage_records 的两条新索引都应建好"
        );
        let maxv: i64 = conn
            .query_row(
                "SELECT COALESCE(MAX(version), 0) FROM schema_version",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(maxv, SCHEMA_VERSION, "迁移后最高版本应为 SCHEMA_VERSION");
        let rows1: i64 = conn
            .query_row("SELECT COUNT(*) FROM schema_version", [], |r| r.get(0))
            .unwrap();
        migrate(&conn).unwrap();
        let rows2: i64 = conn
            .query_row("SELECT COUNT(*) FROM schema_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(rows1, rows2, "重复迁移不得再追加 schema_version 行");
        drop(conn);
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn month_range_predicate_is_equivalent_to_strftime_and_excludes_future_rows() {
        // v14（rant 2026-09-14T16:51:14）：把 12 处月聚合谓词从 `strftime('%Y-%m', time)`
        // 改写成 `time >= date('now','start of month') AND time < …'+1 month'`。
        //
        // 这是那条改写的**独立语义规格**：新写法必须与旧写法给出同一个值，
        // 且**必须排除未来月份的行**。夹具里刻意放一条下月记录 —— 它正是
        // 「闭区间」与「只有左界」的唯一区别所在（只有左界会把下月也统计进来）。
        // 用一张最小表而不是真 schema：被测的是**谓词**，不是表结构。
        let (conn, p) = tmp_db("pred");
        conn.execute_batch(
            "CREATE TABLE t (user_id INTEGER, type TEXT, pts REAL, time TEXT);
             INSERT INTO t VALUES (1, 'consume', 1.0, datetime('now','start of month','-1 month','+1 day'));
             INSERT INTO t VALUES (1, 'consume', 2.0, datetime('now','start of month','+1 day'));
             INSERT INTO t VALUES (1, 'consume', 4.0, datetime('now','start of month','+1 month','+1 day'));",
        )
        .unwrap();
        let old: f64 = conn
            .query_row(
                "SELECT COALESCE(SUM(pts), 0) FROM t WHERE user_id = ?1 AND type = 'consume' \
                 AND strftime('%Y-%m', time) = strftime('%Y-%m', 'now')",
                [1],
                |r| r.get(0),
            )
            .unwrap();
        let new: f64 = conn
            .query_row(
                "SELECT COALESCE(SUM(pts), 0) FROM t WHERE user_id = ?1 AND type = 'consume' \
                 AND time >= date('now', 'start of month') AND time < date('now', 'start of month', '+1 month')",
                [1],
                |r| r.get(0),
            )
            .unwrap();
        let lower_bound_only: f64 = conn
            .query_row(
                "SELECT COALESCE(SUM(pts), 0) FROM t WHERE user_id = ?1 AND type = 'consume' \
                 AND time >= date('now', 'start of month')",
                [1],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(old, 2.0, "旧写法只统计本月（上月与下月都排除）");
        assert_eq!(new, old, "闭区间必须与旧写法等价");
        assert_eq!(
            lower_bound_only, 6.0,
            "只有左界会把未来月份算进来 —— 这正是必须写闭区间的原因"
        );
        drop(conn);
        let _ = std::fs::remove_file(p);
    }

    /// 验收项 2（rant 2026-09-14T16:51:14）：「对月度聚合 `EXPLAIN QUERY PLAN`
    /// **不得出现 `SCAN transactions`**」（现状的 `strftime` 版正是 SCAN）。
    ///
    /// 这是**计划层**的断言：`perf_gate` 只保证源码里没有「函数包住时间列」的形状，
    /// 本测试保证优化器**确实**选了索引 —— 两者缺一不可（形状对了但索引被删掉，
    /// 源码门禁仍然是绿的）。行数要足够多，否则优化器对迷你表会**合理地**选全表扫。
    #[test]
    fn month_aggregate_queries_use_an_index_not_a_full_scan() {
        let (conn, p) = tmp_db("plan");
        migrate(&conn).unwrap();
        // transactions / usage_records 的 user_id 是外键（FK 默认开启），先建一个用户。
        seed_test_users(&conn).unwrap();
        let uid: i64 = conn
            .query_row("SELECT id FROM users ORDER BY id LIMIT 1", [], |r| r.get(0))
            .unwrap();
        // 3000 行铺满最近 180 天 ⇒ 本月约占 1/6，索引对优化器有吸引力。
        conn.execute_batch(&format!(
            "WITH RECURSIVE c(n) AS (SELECT 0 UNION ALL SELECT n+1 FROM c WHERE n < 2999)
             INSERT INTO transactions (user_id, type, pts, time)
               SELECT {uid}, 'consume', 1.0, datetime('now', '-' || (n % 180) || ' days') FROM c;
             WITH RECURSIVE c(n) AS (SELECT 0 UNION ALL SELECT n+1 FROM c WHERE n < 2999)
             INSERT INTO usage_records (user_id, model, tokens, cost, time)
               SELECT {uid}, 'deepseek-flash', 10, 0.1, datetime('now', '-' || (n % 180) || ' days') FROM c;"
        ))
        .unwrap();

        let plan = |sql: &str| -> String {
            let mut stmt = conn.prepare(&format!("EXPLAIN QUERY PLAN {sql}")).unwrap();
            let rows: Vec<String> = stmt
                .query_map([], |r| r.get::<_, String>(3))
                .unwrap()
                .collect::<rusqlite::Result<Vec<_>>>()
                .unwrap();
            rows.join(" | ")
        };

        // (标签, 计划里应出现 `SEARCH <token>` 的对象, SQL)
        let cases: Vec<(&str, &str, String)> = vec![
            (
                "per-user 月度消费（wallet.rs）",
                "transactions",
                format!(
                    "SELECT COALESCE(SUM(pts), 0) FROM transactions WHERE user_id = {uid} AND type = 'consume' \
                     AND time >= date('now', 'start of month') AND time < date('now', 'start of month', '+1 month')"
                ),
            ),
            (
                "全库月度流入（ops.rs，无 user_id）",
                "transactions",
                "SELECT COALESCE(SUM(pts), 0) FROM transactions WHERE type IN ('earn', 'topup', 'gift') \
                 AND time >= date('now', 'start of month') AND time < date('now', 'start of month', '+1 month')"
                    .into(),
            ),
            (
                "本月调用数（ops.rs）",
                "usage_records",
                "SELECT COUNT(*) FROM usage_records \
                 WHERE time >= date('now', 'start of month') AND time < date('now', 'start of month', '+1 month')"
                    .into(),
            ),
            (
                "今日按小时（ops.rs）",
                "usage_records",
                "SELECT CAST(strftime('%H', time) AS INTEGER) AS h, COUNT(*) FROM usage_records \
                 WHERE time >= date('now') AND time < date('now', '+1 day') GROUP BY h"
                    .into(),
            ),
            (
                // 别名 `ur`：SQLite 的计划里打印**别名**，不是表名。
                "按成员聚合（admin.rs，LEFT JOIN）",
                "ur",
                "SELECT u.id, COALESCE(SUM(ur.cost), 0) FROM users u \
                 LEFT JOIN usage_records ur ON ur.user_id = u.id \
                   AND ur.time >= date('now', 'start of month') AND ur.time < date('now', 'start of month', '+1 month') \
                 GROUP BY u.id"
                    .into(),
            ),
        ];
        for (label, token, sql) in &cases {
            let detail = plan(sql);
            assert!(
                !detail.contains(&format!("SCAN {token}")),
                "{label} 仍在全表扫描 ⇒ 索引列又被函数包住或被删：{detail}"
            );
            assert!(
                detail.contains(&format!("SEARCH {token}")),
                "{label} 未走索引查找：{detail}"
            );
        }
        drop(conn);
        let _ = std::fs::remove_file(p);
    }

    /// 验收项（rant 2026-09-14T21:15:02 第 3 条）：事故当天那两条索引只在 dev/prod 主库
    /// **手工**建过（21:00 事故的应急缓解），**未进迁移** ⇒ 新部署拿不到同样的计划。
    /// v15 把它们写进迁移；本测试在**计划层**证明优化器真的用得上它们：
    ///   - summary 的聚合（`SUM(pts / tokens / cached_tokens / output_tokens …)`，无列筛选时
    ///     **不带** JOIN）必须走**覆盖索引** `idx_transactions_user_id_time_type_pts_tokens`
    ///     （否则逐行回表，dev 实测 0.21s → 22.6s）；
    ///   - sharing 的 `SUM(pts) WHERE key_id = ?1 AND type = 'earn'` 必须 `SEARCH`，
    ///     不得 `SCAN transactions`（全表 4.78s → 0.09s，而共享页**每行**跑一次）。
    #[test]
    fn summary_and_sharing_aggregates_use_their_indexes() {
        let (conn, p) = tmp_db("plan2");
        migrate(&conn).unwrap();
        // transactions.user_id 是外键（FK 默认开启），先建一个用户。
        seed_test_users(&conn).unwrap();
        let uid: i64 = conn
            .query_row("SELECT id FROM users ORDER BY id LIMIT 1", [], |r| r.get(0))
            .unwrap();
        // 3000 行铺满最近 180 天、3 个 key_id ⇒ 索引对优化器有吸引力。
        conn.execute_batch(&format!(
            "WITH RECURSIVE c(n) AS (SELECT 0 UNION ALL SELECT n+1 FROM c WHERE n < 2999)
             INSERT INTO transactions (user_id, key_id, type, pts, tokens, cached_tokens, output_tokens, time)
               SELECT {uid}, 1 + (n % 3), 'consume', 1.0, 100, 20, 5,
                      datetime('now', '-' || (n % 180) || ' days')
               FROM c;"
        ))
        .unwrap();

        let plan = |sql: &str| -> String {
            let mut stmt = conn.prepare(&format!("EXPLAIN QUERY PLAN {sql}")).unwrap();
            let rows: Vec<String> = stmt
                .query_map([], |r| r.get::<_, String>(3))
                .unwrap()
                .collect::<rusqlite::Result<Vec<_>>>()
                .unwrap();
            rows.join(" | ")
        };

        // 1) summary（列筛选为空 ⇒ `tx_joins_if(false)` ⇒ 不带 JOIN）。列与表达式照抄
        //    `wallet.rs` 的 summary_sql（只碰 `t.*`）。
        let summary = plan(&format!(
            "SELECT COALESCE(SUM(CASE WHEN t.type IN ('earn', 'topup', 'gift') THEN t.pts ELSE 0 END), 0), \
                    COALESCE(SUM(CASE WHEN t.type IN ('consume', 'expire', 'withdraw') THEN t.pts ELSE 0 END), 0), \
                    COALESCE(SUM(t.tokens), 0), \
                    COALESCE(SUM(t.tokens - t.cached_tokens - t.output_tokens), 0), \
                    COALESCE(SUM(t.cached_tokens), 0), \
                    COALESCE(SUM(t.output_tokens), 0) \
             FROM transactions t WHERE t.user_id = {uid} \
               AND t.time >= datetime('now', '-180 days')"
        ));
        assert!(
            summary.contains("COVERING INDEX idx_transactions_user_id_time_type_pts_tokens"),
            "summary 聚合应走 7 列覆盖索引（否则逐行回表，dev 实测 0.21s → 22.6s）：{summary}"
        );

        // 2) sharing 每行一次的子查询（`sharing.rs::sharing_row`）。
        let sharing = plan(
            "SELECT COALESCE(SUM(pts), 0) FROM transactions WHERE key_id = 1 AND type = 'earn'",
        );
        assert!(
            !sharing.contains("SCAN transactions"),
            "sharing 的 key 聚合不得全表扫（共享页每行一次）：{sharing}"
        );
        assert!(
            sharing.contains(
                "SEARCH transactions USING COVERING INDEX idx_transactions_key_id_type_pts"
            ),
            "sharing 的 key 聚合应走 (key_id, type, pts)：{sharing}"
        );
        drop(conn);
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn empty_db_has_no_seeded_users() {
        // rant 2026-08-19T10:41:03：生产标准空库——migrate 后无任何种子用户/配额/占位 key
        let (conn, p) = tmp_db("empty");
        let users: i64 = conn
            .query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))
            .unwrap();
        assert_eq!(users, 0, "空库无用户");
        let keys: i64 = conn
            .query_row("SELECT COUNT(*) FROM keys", [], |r| r.get(0))
            .unwrap();
        assert_eq!(keys, 0, "空库无占位 key");
        let quotas: i64 = conn
            .query_row("SELECT COUNT(*) FROM quotas", [], |r| r.get(0))
            .unwrap();
        assert_eq!(quotas, 0, "空库无配额");
        let demo: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM users WHERE email = 'demo@aitokenpool.local'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(demo, 0, "无 demo 账号");
        drop(conn);
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn seed_test_users_is_idempotent() {
        // 测试辅助函数多次调用不重复插入（幂等性验证）
        let (conn, p) = tmp_db("testseed");
        seed_test_users(&conn).expect("seed 1st");
        seed_test_users(&conn).expect("seed 2nd");
        let users: i64 = conn
            .query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))
            .unwrap();
        assert_eq!(users, 3, "demo/admin/ops 各一个，共 3 用户");
        let keys: i64 = conn
            .query_row("SELECT COUNT(*) FROM keys", [], |r| r.get(0))
            .unwrap();
        assert_eq!(keys, 1, "占位 key 只插一次");
        drop(conn);
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn bootstrap_admin_creates_on_empty_db_and_is_idempotent() {
        // rant 2026-08-19T14:35:05：空库首次启动 → 初始管理员 + 随机密码 + quotas(0)
        let (conn, p) = tmp_db("bootadmin");
        let pw = bootstrap_admin(&conn)
            .expect("bootstrap 1st")
            .expect("有密码");
        assert_eq!(pw.len(), 16, "密码 16 位字母数字");
        assert!(
            pw.chars().all(|c| c.is_ascii_alphanumeric()),
            "密码为字母数字"
        );
        let (email, role, hash): (String, String, String) = conn
            .query_row(
                "SELECT email, role, password_hash FROM users WHERE id = 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(email, "admin@aitokenpool.local");
        assert_eq!(role, "admin");
        assert!(crate::auth::verify_password(&hash, &pw), "密码与日志一致");
        assert!(
            !crate::auth::verify_password(&hash, "wrong-password"),
            "错误密码不匹配"
        );
        let (balance,): (f64,) = conn
            .query_row("SELECT balance FROM quotas WHERE user_id = 1", [], |r| {
                Ok((r.get(0)?,))
            })
            .unwrap();
        assert_eq!(balance, 0.0, "初始管理员余额为 0");
        // 幂等：再启动不重复创建、不再返回密码
        assert!(bootstrap_admin(&conn).expect("bootstrap 2nd").is_none());
        let users: i64 = conn
            .query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))
            .unwrap();
        assert_eq!(users, 1, "仅一个初始管理员");
        let keys: i64 = conn
            .query_row("SELECT COUNT(*) FROM keys", [], |r| r.get(0))
            .unwrap();
        assert_eq!(keys, 0, "不种占位 key");
        drop(conn);
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn bootstrap_admin_skips_when_users_exist() {
        // 已有用户（测试库）→ bootstrap 跳过，不重复创建
        let (conn, p) = tmp_db("bootskip");
        seed_test_users(&conn).expect("seed test users");
        assert!(bootstrap_admin(&conn).expect("bootstrap").is_none());
        let users: i64 = conn
            .query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))
            .unwrap();
        assert_eq!(users, 3, "已有用户不受影响");
        let admin: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM users WHERE email = 'admin@aitokenpool.local'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(admin, 1, "测试库自带 admin 仍在（非 bootstrap 创建）");
        drop(conn);
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn seed_models_upserts_from_config_models() {
        let (conn, p) = tmp_db("models");
        let cfg = crate::config::Config::load("config/config.example.toml").unwrap();
        seed_models(&conn, &cfg).expect("seed models");
        // config.toml [[models]] 的模型已入库
        let cnt: i64 = conn
            .query_row("SELECT COUNT(*) FROM models", [], |r| r.get(0))
            .unwrap();
        assert!(cnt >= 10, "models 已从 config [[models]] seed，cnt={cnt}");
        // deepseek-v4-pro = config 官方 CNY 价（4.5 / 13.5 / 缓存命中 0.15）+ 高峰价（9.0 / 27.0 / 0.30）
        let (input, output, cache_hit, peak_in, peak_out, peak_cache, currency): (
            f64,
            f64,
            f64,
            f64,
            f64,
            f64,
            String,
        ) = conn
            .query_row(
                "SELECT input_per_m, output_per_m, cache_hit_input_per_m, \
                        peak_input_per_m, peak_output_per_m, peak_cache_hit_input_per_m, currency \
                 FROM models WHERE provider = 'deepseek' AND model = 'deepseek-v4-pro'",
                [],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                        r.get(6)?,
                    ))
                },
            )
            .unwrap();
        assert!((input - 4.5).abs() < 1e-9, "input={input}");
        assert!((output - 13.5).abs() < 1e-9, "output={output}");
        assert!((cache_hit - 0.15).abs() < 1e-9, "cache_hit={cache_hit}");
        assert!((peak_in - 9.0).abs() < 1e-9, "peak input={peak_in}");
        assert!((peak_out - 27.0).abs() < 1e-9, "peak output={peak_out}");
        assert!(
            (peak_cache - 0.30).abs() < 1e-9,
            "peak cache_hit={peak_cache}"
        );
        assert_eq!(currency, "CNY");
        // deepseek-flash（V4.1-Flash）也在（config 直接定义；高峰 2.0 / 8.0 / 0.04）
        let (fi, fh, fp_in, fp_out): (f64, f64, f64, f64) = conn
            .query_row(
                "SELECT input_per_m, cache_hit_input_per_m, peak_input_per_m, peak_output_per_m \
                 FROM models WHERE provider = 'deepseek' AND model = 'deepseek-flash'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .unwrap();
        assert!((fi - 1.0).abs() < 1e-9, "flash input={fi}");
        assert!((fh - 0.02).abs() < 1e-9, "flash cache_hit={fh}");
        assert!((fp_in - 2.0).abs() < 1e-9, "flash peak input={fp_in}");
        assert!((fp_out - 8.0).abs() < 1e-9, "flash peak output={fp_out}");
        // 无高峰价的模型 → peak 缺省 0（不启用高峰计费）
        let (z_in, z_cache, z_out): (f64, f64, f64) = conn
            .query_row(
                "SELECT peak_input_per_m, peak_cache_hit_input_per_m, peak_output_per_m FROM models \
                 WHERE provider = 'zhipu' AND model = 'glm-5.3'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(
            (z_in, z_cache, z_out),
            (0.0, 0.0, 0.0),
            "非 DeepSeek 模型高峰价缺省 0"
        );
        // 幂等：重复 seed 不报错且不产生重复行
        seed_models(&conn, &cfg).expect("二次 seed");
        let cnt2: i64 = conn
            .query_row("SELECT COUNT(*) FROM models", [], |r| r.get(0))
            .unwrap();
        assert_eq!(cnt, cnt2, "upsert 不产生重复行");
        drop(conn);
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn seed_models_deletes_config_removed_rows() {
        // rant 2026-08-20T11:58:33：seed 只 upsert 不删除 → config 移除的模型残留 DB（市场幽灵模型）
        let (conn, p) = tmp_db("models_sync");
        let cfg = crate::config::Config::load("config/config.example.toml").unwrap();
        seed_models(&conn, &cfg).expect("seed models");
        let before: i64 = conn
            .query_row("SELECT COUNT(*) FROM models", [], |r| r.get(0))
            .unwrap();
        // 模拟历史残留：手工插入 config 中不存在的模型（旧版本遗留 / 曾手写 DB）
        conn.execute(
            "INSERT INTO models (provider, model, currency, input_per_m, output_per_m) \
             VALUES ('ghost-provider', 'ghost-model', 'USD', 1.0, 1.0)",
            [],
        )
        .unwrap();
        // 再 seed：ghost 行应被同步删除，数量回到 config 集合大小
        seed_models(&conn, &cfg).expect("二次 seed 应清理 ghost 行");
        let after: i64 = conn
            .query_row("SELECT COUNT(*) FROM models", [], |r| r.get(0))
            .unwrap();
        assert_eq!(after, before, "config 已移除模型应被删除（无幽灵行）");
        let ghost: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM models WHERE provider = 'ghost-provider' AND model = 'ghost-model'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(ghost, 0, "ghost 模型行已删除");
        drop(conn);
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn seed_models_reports_the_prices_the_config_overwrites() {
        // issue #440：管理界面改的价在下次启动被 config 还原，且此前连一行日志都没有。
        // 这里钉住两件事：改过的行必须被报出来（带旧值与新值），没改动的行必须一声不响。
        let (conn, p) = tmp_db("models_override");
        let cfg = crate::config::Config::load("config/config.example.toml").unwrap();
        seed_models(&conn, &cfg).expect("seed models");

        // 未改动的库再 seed：不得产生任何覆盖（否则每次启动都刷警告，真正的覆盖被埋掉）
        let quiet = seed_models_report(&conn, &cfg).expect("二次 seed");
        assert!(
            quiet.overridden.is_empty(),
            "没有改动的行不应被报告：{:?}",
            quiet.overridden
        );
        assert!(quiet.removed.is_empty(), "没有多余行，不应报告删除");
        assert_eq!(
            quiet.upserted as usize,
            cfg.models.len(),
            "报告的行数=config 条目数"
        );

        // 模拟管理界面改价（issue #440 实测的同一个动作：PATCH → UPDATE models SET input_per_m）
        conn.execute(
            "UPDATE models SET input_per_m = 1.23 \
             WHERE provider = 'deepseek' AND model = 'deepseek-v4-pro'",
            [],
        )
        .unwrap();
        let loud = seed_models_report(&conn, &cfg).expect("三次 seed");
        let o = loud
            .overridden
            .iter()
            .find(|o| o.provider == "deepseek" && o.model == "deepseek-v4-pro")
            .expect("被改过的行必须出现在覆盖报告里");
        assert_eq!(o.columns.len(), 1, "只报真正变化的列：{:?}", o.columns);
        let (col, old, new) = &o.columns[0];
        assert_eq!(*col, "input_per_m");
        assert_eq!(old, "1.23", "报告必须带操作者设的那个值");
        assert_eq!(new, "4.5", "报告必须带 config.toml 里的值");
        let msg = o.message();
        assert!(
            msg.contains("1.23") && msg.contains("4.5"),
            "日志行必须同时写出旧值与新值：{msg}"
        );
        assert!(
            msg.contains("deepseek-v4-pro") && msg.contains("config.toml"),
            "日志行必须点名模型与权威来源：{msg}"
        );
        // 覆盖确实发生（既有行为，此处钉住，避免报告与事实脱节）
        let v: f64 = conn
            .query_row(
                "SELECT input_per_m FROM models \
                 WHERE provider = 'deepseek' AND model = 'deepseek-v4-pro'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!((v - 4.5).abs() < 1e-9, "seed 后应回到 config 价，实得 {v}");

        // 再 seed 一次：覆盖已经落地，库与 config 一致 ⇒ 报告清空（警告不常驻）
        let again = seed_models_report(&conn, &cfg).expect("四次 seed");
        assert!(
            again.overridden.is_empty(),
            "覆盖一次之后不应继续报告：{:?}",
            again.overridden
        );
        drop(conn);
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn seed_models_reports_the_rows_it_deletes() {
        // issue #440：管理界面新增的模型在下次启动被 DELETE 抹掉，此前同样没有日志。
        let (conn, p) = tmp_db("models_removed_report");
        let cfg = crate::config::Config::load("config/config.example.toml").unwrap();
        seed_models(&conn, &cfg).expect("seed models");
        conn.execute(
            "INSERT INTO models (provider, model, currency, input_per_m, output_per_m) \
             VALUES ('probe', 'probe-model-x', 'USD', 1.23, 4.56)",
            [],
        )
        .unwrap();
        let report = seed_models_report(&conn, &cfg).expect("二次 seed");
        assert_eq!(
            report.removed,
            vec![("probe".to_string(), "probe-model-x".to_string())],
            "被删除的行必须出现在报告里"
        );
        assert!(
            report.overridden.is_empty(),
            "删除不是覆盖，两者不得混报：{:?}",
            report.overridden
        );
        let msg = removal_message("probe", "probe-model-x");
        assert!(
            msg.contains("probe/probe-model-x") && msg.contains("config.toml"),
            "删除日志必须点名模型与原因：{msg}"
        );
        let ghost: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM models WHERE provider = 'probe'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(ghost, 0, "报告说删了，就真的删了");
        drop(conn);
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn v2_migration_adds_available_and_note_columns() {
        // 模拟 v1 旧库：建表后不含 available_* / note 列 → migrate 幂等补列
        let p = std::env::temp_dir().join(format!("atp_v1_{}_{}.db", std::process::id(), "v1"));
        let _ = std::fs::remove_file(&p);
        let conn = Connection::open(&p).unwrap();
        conn.execute_batch(
            "CREATE TABLE keys (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                provider TEXT NOT NULL,
                plan TEXT NOT NULL DEFAULT '',
                model TEXT NOT NULL DEFAULT '',
                status TEXT NOT NULL DEFAULT 'on',
                owner_id INTEGER NOT NULL,
                encrypted_key TEXT NOT NULL,
                quota REAL NOT NULL DEFAULT 0,
                used REAL NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            );
            INSERT INTO keys (provider, plan, model, status, owner_id, encrypted_key) VALUES ('t','p','m','on',1,'sk-plain');",
        )
        .unwrap();
        migrate(&conn).unwrap();
        // 补列成功且旧数据保留
        let row: (String, String, String, String) = conn
            .query_row(
                "SELECT available_days, available_start, available_end, note FROM keys WHERE id = 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .unwrap();
        assert_eq!(row.0, "");
        assert_eq!(row.3, "");
        let v: i64 = conn
            .query_row("SELECT version FROM schema_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(v, SCHEMA_VERSION, "旧库迁移后版本应为 {SCHEMA_VERSION}");
        drop(conn);
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn key_encryption_migration_encrypts_plaintext() {
        let crypto = crate::crypto::Crypto::new([11u8; 32]);
        let (conn, p) = tmp_db("kenc");
        // 需要一个属主用户（FK）；生产空库无种子，这里用测试辅助建 demo（id=1）
        seed_test_users(&conn).expect("seed test users");
        // 手工插入明文占位 key（模拟 v1 遗留）
        conn.execute(
            "INSERT INTO keys (provider, plan, model, status, owner_id, encrypted_key) VALUES ('t','p','m','on',1,'sk-placeholder-encrypted')",
            [],
        )
        .unwrap();
        let n = migrate_key_encryption(&conn, &crypto).expect("迁移成功");
        assert!(n >= 1, "至少迁移一条");
        let stored: String = conn
            .query_row(
                "SELECT encrypted_key FROM keys WHERE provider = 't'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(
            stored.starts_with(crate::crypto::PREFIX),
            "已加密: {stored}"
        );
        assert_eq!(
            crypto.decrypt(&stored).unwrap(),
            b"sk-placeholder-encrypted",
            "迁移后可解密还原原文"
        );
        // 幂等：二次迁移不再变化
        let n2 = migrate_key_encryption(&conn, &crypto).expect("二次迁移");
        assert_eq!(n2, 0, "已加密的 key 不再重复迁移");
        drop(conn);
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn open_does_not_enable_memory_mapping() {
        // rant 2026-09-15T10:33:34：在这台 NFS 上 mmap 是**慢**路径 —— 映射页读不进客户端缓存，
        // 每次查询都真读文件。同一条覆盖索引 COUNT：mmap=64MB 1.5–1.8s/次（进程实读 216MB/5 次）
        // vs mmap=0 13ms（实读 2MB）；同副本放本地盘两者都 7ms、零实读（⇒ 不是存储慢）。
        // 尺寸扫描 0→13ms / 16MB→334–407ms / 64MB→1.7–2.2s / 128MB→2.2–2.8s ⇒ 任何非零值都更差。
        // 这条断言就是防回归：谁把 mmap_size 调回非零（v12 曾设 64MB），这里立刻红。
        let (conn, p) = tmp_db("mmap_off");
        let mmap: i64 = conn
            .query_row("PRAGMA mmap_size", [], |r| r.get(0))
            .unwrap();
        assert_eq!(
            mmap, 0,
            "open() 不该启用 mmap（PRAGMA mmap_size = {mmap}）：该 NFS 上非零 mmap 让每次查询\
             真读文件，同一条 COUNT 从 13ms 退化到 1.5–1.8s"
        );
        // 阳性对照：v12 的页缓存这一半要保留（默认 2MB < 库体积 ⇒ 每次查询准冷读）
        let cache: i64 = conn
            .query_row("PRAGMA cache_size", [], |r| r.get(0))
            .unwrap();
        assert_eq!(cache, -65536, "64MB 页缓存不该被一起撤掉");
        drop(conn);
        let _ = std::fs::remove_file(p);
    }
}
