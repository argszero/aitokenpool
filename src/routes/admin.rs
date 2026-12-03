//! 管理员 API（对齐原型管理视图「成员充值/部门」）
//!
//! P1（rant 2026-08-18T11:03:02）：
//! - POST /api/admin/credits {user_id, amount, note?}：给成员永久点数充值（role=admin）
//! - GET  /api/admin/users：成员列表（id/email/name/balance/gift_balance/role）
//! - GET  /api/admin/usage：用量报表（每用户本月 tokens/点数/调用次数）
//! - GET  /api/admin/sharings：共享概览（issue #456）—— 哪些成员共享了模型、共享了哪些模型
//! - 权限：require_admin（AuthUser.role == "admin"，否则 403）

use std::collections::HashMap;

use axum::extract::State;
use axum::Json;
use rusqlite::params;
use serde::Deserialize;

use crate::routes::{internal, ApiErr, AppState, AuthUser};

/// 充值请求
#[derive(Debug, Deserialize)]
pub struct CreditReq {
    pub user_id: i64,
    pub amount: f64,
    #[serde(default)]
    pub note: String,
}

/// 权限中间件判定（处理函数内调用）
fn require_admin(auth: &AuthUser) -> Result<(), ApiErr> {
    if auth.role == "admin" {
        Ok(())
    } else {
        Err((
            axum::http::StatusCode::FORBIDDEN,
            Json(serde_json::json!({ "error": "需要管理员权限" })),
        ))
    }
}

/// POST /api/admin/credits：给成员永久点数充值 + 写 transactions（type=topup）
pub async fn credits(
    State(st): State<AppState>,
    auth: AuthUser,
    Json(req): Json<CreditReq>,
) -> Result<Json<serde_json::Value>, ApiErr> {
    require_admin(&auth)?;
    if req.amount <= 0.0 {
        return Err((
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "amount 必须大于 0" })),
        ));
    }
    let conn = st.db.lock().map_err(|_| internal("db lock poisoned"))?;
    // 目标用户存在？
    let exists: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM users WHERE id = ?1)",
            [req.user_id],
            |r| r.get(0),
        )
        .unwrap_or(false);
    if !exists {
        return Err((
            axum::http::StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": "用户不存在" })),
        ));
    }
    conn.execute(
        "INSERT OR IGNORE INTO quotas (user_id, balance) VALUES (?1, 0)",
        [req.user_id],
    )
    .map_err(internal)?;
    conn.execute(
        "UPDATE quotas SET balance = balance + ?1, updated_at = datetime('now') WHERE user_id = ?2",
        params![req.amount, req.user_id],
    )
    .map_err(internal)?;
    conn.execute(
        "INSERT INTO transactions (user_id, counterpart, key_id, model, tokens, pts, type, status) \
         VALUES (?1, ?2, NULL, 'recharge', 0, ?3, 'topup', '成功')",
        params![req.user_id, auth.user_id.to_string(), req.amount],
    )
    .map_err(internal)?;
    let balance: f64 = conn
        .query_row(
            "SELECT balance FROM quotas WHERE user_id = ?1",
            [req.user_id],
            |r| r.get(0),
        )
        .unwrap_or(0.0);
    Ok(Json(serde_json::json!({
        "user_id": req.user_id,
        "amount": req.amount,
        "balance": balance,
        "note": req.note,
    })))
}

/// GET /api/admin/users：成员列表
pub async fn users(
    State(st): State<AppState>,
    auth: AuthUser,
) -> Result<Json<Vec<serde_json::Value>>, ApiErr> {
    require_admin(&auth)?;
    let conn = st.db.lock().map_err(|_| internal("db lock poisoned"))?;
    let mut stmt = conn
        .prepare(
            "SELECT u.id, u.email, u.name, u.role, COALESCE(q.balance, 0), COALESCE(q.gift_balance, 0), \
                    u.dept_id, COALESCE(d.name, '') \
             FROM users u LEFT JOIN quotas q ON q.user_id = u.id \
             LEFT JOIN departments d ON d.id = u.dept_id ORDER BY u.id",
        )
        .map_err(internal)?;
    let rows = stmt
        .query_map([], |r| {
            Ok(serde_json::json!({
                "id": r.get::<_, i64>(0)?,
                "email": r.get::<_, String>(1)?,
                "name": r.get::<_, String>(2)?,
                "role": r.get::<_, String>(3)?,
                "balance": r.get::<_, f64>(4)?,
                "gift_balance": r.get::<_, f64>(5)?,
                "dept_id": r.get::<_, Option<i64>>(6)?,
                "dept_name": r.get::<_, String>(7)?,
            }))
        })
        .map_err(internal)?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(internal)?);
    }
    Ok(Json(out))
}

/// PATCH /api/admin/users/:id：成员改部门 / 移除（P2-C；{dept_id: null} = 移出部门）
#[derive(Debug, Deserialize)]
pub struct UserPatch {
    pub dept_id: Option<i64>,
}

pub async fn patch_user(
    State(st): State<AppState>,
    auth: AuthUser,
    axum::extract::Path(id): axum::extract::Path<i64>,
    Json(req): Json<UserPatch>,
) -> Result<Json<serde_json::Value>, ApiErr> {
    crate::routes::org::require_admin(&auth)?;
    let conn = st.db.lock().map_err(|_| internal("db lock poisoned"))?;
    let exists: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM users WHERE id = ?1)",
            [id],
            |r| r.get(0),
        )
        .unwrap_or(false);
    if !exists {
        return Err((
            axum::http::StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": "用户不存在" })),
        ));
    }
    if let Some(did) = req.dept_id {
        let dept_exists: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM departments WHERE id = ?1)",
                [did],
                |r| r.get(0),
            )
            .unwrap_or(false);
        if !dept_exists {
            return Err((
                axum::http::StatusCode::NOT_FOUND,
                Json(serde_json::json!({ "error": "部门不存在" })),
            ));
        }
        conn.execute(
            "UPDATE users SET dept_id = ?1 WHERE id = ?2",
            params![did, id],
        )
        .map_err(internal)?;
    } else {
        conn.execute("UPDATE users SET dept_id = NULL WHERE id = ?1", [id])
            .map_err(internal)?;
    }
    let (email, dept_id): (String, Option<i64>) = conn
        .query_row(
            "SELECT email, dept_id FROM users WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(internal)?;
    Ok(Json(serde_json::json!({
        "id": id,
        "email": email,
        "dept_id": dept_id,
    })))
}

/// GET /api/admin/usage：用量报表（P2-C 扩展为三组聚合）
/// 返回 { users: [{id,email,name,dept_id,dept_name,month_tokens,month_cost,month_calls}],
///         models: [{model,tokens,cost,calls}],
///         departments: [{id,name,tokens,cost,calls}] }
pub async fn usage(
    State(st): State<AppState>,
    auth: AuthUser,
) -> Result<Json<serde_json::Value>, ApiErr> {
    require_admin(&auth)?;
    let conn = st.db.lock().map_err(|_| internal("db lock poisoned"))?;
    // 按成员
    let mut stmt = conn
        .prepare(
            "SELECT u.id, u.email, u.name, u.dept_id, COALESCE(d.name, ''), \
                    COALESCE(SUM(ur.tokens), 0), COALESCE(SUM(ur.cost), 0), COUNT(ur.id) \
             FROM users u \
             LEFT JOIN usage_records ur ON ur.user_id = u.id \
                 AND ur.time >= date('now', 'start of month') \
                 AND ur.time < date('now', 'start of month', '+1 month') \
             LEFT JOIN departments d ON d.id = u.dept_id \
             GROUP BY u.id ORDER BY u.id",
        )
        .map_err(internal)?;
    let mut users = Vec::new();
    {
        let rows = stmt
            .query_map([], |r| {
                Ok(serde_json::json!({
                    "id": r.get::<_, i64>(0)?,
                    "email": r.get::<_, String>(1)?,
                    "name": r.get::<_, String>(2)?,
                    "dept_id": r.get::<_, Option<i64>>(3)?,
                    "dept_name": r.get::<_, String>(4)?,
                    "month_tokens": r.get::<_, f64>(5)?,
                    "month_cost": r.get::<_, f64>(6)?,
                    "month_calls": r.get::<_, i64>(7)?,
                }))
            })
            .map_err(internal)?;
        for r in rows {
            users.push(r.map_err(internal)?);
        }
    }
    // 按模型
    let mut stmt = conn
        .prepare(
            "SELECT COALESCE(model, ''), COALESCE(SUM(tokens), 0), COALESCE(SUM(cost), 0), COUNT(*) \
             FROM usage_records WHERE time >= date('now', 'start of month') \
               AND time < date('now', 'start of month', '+1 month') \
             GROUP BY model ORDER BY SUM(cost) DESC",
        )
        .map_err(internal)?;
    let mut models = Vec::new();
    {
        let rows = stmt
            .query_map([], |r| {
                Ok(serde_json::json!({
                    "model": r.get::<_, String>(0)?,
                    "tokens": r.get::<_, f64>(1)?,
                    "cost": r.get::<_, f64>(2)?,
                    "calls": r.get::<_, i64>(3)?,
                }))
            })
            .map_err(internal)?;
        for r in rows {
            models.push(r.map_err(internal)?);
        }
    }
    // 按部门
    // 无部门（`d.name IS NULL`）用空串这个**语言中性**标记，显示文案归前端语言包
    //（C2133：响应**数据**字段里由后端自造的中文会被 `en` 界面原样渲染 ——
    // `I18n.mapErr` 只看 `error` 字段；前端用 `T("common.unassigned")` 兜底，
    // 与上面 `users[].dept_name` 的 `COALESCE(d.name, '')` 同一口径）
    let mut stmt = conn
        .prepare(
            "SELECT COALESCE(d.name, ''), COALESCE(SUM(ur.tokens), 0), COALESCE(SUM(ur.cost), 0), COUNT(ur.id) \
             FROM usage_records ur JOIN users u ON u.id = ur.user_id \
             LEFT JOIN departments d ON d.id = u.dept_id \
             WHERE ur.time >= date('now', 'start of month') \
               AND ur.time < date('now', 'start of month', '+1 month') \
             GROUP BY d.id ORDER BY SUM(ur.cost) DESC",
        )
        .map_err(internal)?;
    let mut departments = Vec::new();
    {
        let rows = stmt
            .query_map([], |r| {
                Ok(serde_json::json!({
                    "name": r.get::<_, String>(0)?,
                    "tokens": r.get::<_, f64>(1)?,
                    "cost": r.get::<_, f64>(2)?,
                    "calls": r.get::<_, i64>(3)?,
                }))
            })
            .map_err(internal)?;
        for r in rows {
            departments.push(r.map_err(internal)?);
        }
    }
    Ok(Json(serde_json::json!({
        "users": users,
        "models": models,
        "departments": departments,
    })))
}

/* ---------------- 共享概览（issue #456） ---------------- */

/// 一个聚合桶里三种状态的条数。
///
/// 三个值都是**真实状态**，没有合并：`off` 是软删（`PATCH /api/sharings/:id` 的
/// `status: "off"`），行还留着、也还能被改回 `on`，但它不供货 —— 所以照实计数，
/// 只是不算进 [`StatusCounts::live`]。
#[derive(Default, Clone)]
struct StatusCounts {
    on: i64,
    paused: i64,
    off: i64,
}

impl StatusCounts {
    fn add(&mut self, status: &str) {
        match status {
            "on" => self.on += 1,
            "paused" => self.paused += 1,
            // 认不出的状态按「不供货」计：宁可少报一条在供货，也不谎称它在供货
            _ => self.off += 1,
        }
    }

    /// 正在共享 = 已上架 + 已暂停（两者都还会被路由取用，见 `dao::LIVE_KEY_STATUSES` 之外
    /// 上架表自己的口径：`find_keys_by_model` 只取 `status = 'on'`，所以 `paused` 只是
    /// 「暂时不接流量」，行本身仍在货架上）
    fn live(&self) -> i64 {
        self.on + self.paused
    }

    fn to_json(&self) -> serde_json::Value {
        serde_json::json!({ "on": self.on, "paused": self.paused, "off": self.off })
    }
}

/// 一位共享者名下的一个模型
struct UserModel {
    provider: String,
    model: String,
    counts: StatusCounts,
}

/// 一位共享者的聚合行
struct ShareOwner {
    user_id: i64,
    email: String,
    name: String,
    dept_name: String,
    counts: StatusCounts,
    quota: f64,
    used: f64,
    /// 该成员最近一次**仍在货架上**的上架时间（`datetime('now')` 原样，序列化时才转 UTC ISO）
    last_created_at: String,
    models: Vec<UserModel>,
}

/// 一个模型上的一位共享者
struct ModelOwner {
    user_id: i64,
    email: String,
    name: String,
}

/// 一个 `(provider, model)` 的聚合行
struct SharedModel {
    provider: String,
    model: String,
    counts: StatusCounts,
    quota: f64,
    used: f64,
    owners: Vec<ModelOwner>,
}

/// GET /api/admin/sharings：共享概览 —— 哪些成员共享了模型、共享了哪些模型（issue #456）。
///
/// 数据源是 `keys`（**一行 = 一次上架**），`owner_id` 即共享者。宿主问的两个问题互为反面，
/// 所以两组聚合一次算完、一次返回（与同文件 `usage` 的 `{users, models, departments}` 同形）：
///
/// - `users`：按共享者聚合；`models` 是该成员名下的模型清单（`provider/model` + 三态条数）。
/// - `models`：按 `(provider, model)` 聚合；`owners` 是这个模型的共享者清单、`sharers` 是人数。
/// - `totals`：去重后的两个数与三种状态的 key 数。
///
/// **一条 SQL、零子查询**：逐行取回再在内存里聚合。`sharing_row` 的 N+1 教训
/// （rant 2026-09-14T21:15:02）在这里是同一个形状 —— 每行再查一次 `SUM` 会让 N 行变成 N 次
/// prepare。`keys` 表没有 `owner_id` 索引，但它是**上架表**（一个成员的共享条数是个位数），
/// 全表扫比多一个要动 `SCHEMA_VERSION` 的索引便宜。
///
/// **`off`（软删）怎么算**：两个清单只收「**还有至少一条非 `off` 的 key**」的成员与模型 ——
/// 一条下线的上架不供货。但三种状态在每一行上都照实计数，`totals.keys.off` 给出全库已下线
/// 条数 ⇒ 没有任何一行被隐藏，只是不再被算作「正在共享」。
///
/// **不读也不返回任何 key 值**：`encrypted_key` 这一列根本没进 `SELECT`（连解密脱敏都不做，
/// 那是 `sharing_row` 的事）。管理员在这里看到的是「谁 · 哪个模型 · 几条 · 用掉多少」。
///
/// 错误文案的语言中性：响应**数据**字段里没有中文字面量（空部门用空串，文案归前端语言包），
/// 与 `usage` 的 `COALESCE(d.name, '')` 同一口径 —— `i18n_pack` 有一条规则盯着这件事。
pub async fn sharings(
    State(st): State<AppState>,
    auth: AuthUser,
) -> Result<Json<serde_json::Value>, ApiErr> {
    require_admin(&auth)?;
    let conn = st.db.lock().map_err(|_| internal("db lock poisoned"))?;
    let mut stmt = conn
        .prepare(
            "SELECT k.owner_id, u.email, u.name, COALESCE(d.name, ''), \
                    k.provider, k.model, k.status, k.quota, k.used, k.created_at \
             FROM keys k JOIN users u ON u.id = k.owner_id \
             LEFT JOIN departments d ON d.id = u.dept_id \
             ORDER BY k.owner_id, k.provider, k.model, k.id",
        )
        .map_err(internal)?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, f64>(7)?,
                r.get::<_, f64>(8)?,
                r.get::<_, String>(9)?,
            ))
        })
        .map_err(internal)?;

    // 行已按 `(owner_id, provider, model, id)` 排好 ⇒ 两个 Vec 的首次出现顺序就是稳定顺序，
    // 最后再按「正在共享条数」重排一次（同样多时按 id / provider+model，保证同一份数据顺序固定）。
    let mut owners: Vec<ShareOwner> = Vec::new();
    let mut owner_at: HashMap<i64, usize> = HashMap::new();
    let mut models: Vec<SharedModel> = Vec::new();
    let mut model_at: HashMap<(String, String), usize> = HashMap::new();
    let mut totals = StatusCounts::default();

    for row in rows {
        let (owner_id, email, name, dept_name, provider, model, status, quota, used, created_at) =
            row.map_err(internal)?;
        // `off` 的行不供货 ⇒ 不进两个清单，但仍然计数（见本函数的文档）
        let live = status != "off";
        totals.add(&status);

        // ---- 按成员 ----
        let oi = match owner_at.get(&owner_id) {
            Some(i) => *i,
            None => {
                owners.push(ShareOwner {
                    user_id: owner_id,
                    email: email.clone(),
                    name: name.clone(),
                    dept_name: dept_name.clone(),
                    counts: StatusCounts::default(),
                    quota: 0.0,
                    used: 0.0,
                    last_created_at: String::new(),
                    models: Vec::new(),
                });
                owner_at.insert(owner_id, owners.len() - 1);
                owners.len() - 1
            }
        };
        let owner = &mut owners[oi];
        owner.counts.add(&status);
        owner.quota += quota;
        owner.used += used;
        // `created_at` 是 `datetime('now')` 的 `YYYY-MM-DD HH:MM:SS`，同格式可直接比字符串
        if live && created_at > owner.last_created_at {
            owner.last_created_at = created_at.clone();
        }
        match owner
            .models
            .iter_mut()
            .find(|m| m.provider == provider && m.model == model)
        {
            Some(m) => m.counts.add(&status),
            None => {
                let mut counts = StatusCounts::default();
                counts.add(&status);
                owner.models.push(UserModel {
                    provider: provider.clone(),
                    model: model.clone(),
                    counts,
                });
            }
        }

        // ---- 按模型 ----
        let key = (provider.clone(), model.clone());
        let mi = match model_at.get(&key) {
            Some(i) => *i,
            None => {
                models.push(SharedModel {
                    provider: provider.clone(),
                    model: model.clone(),
                    counts: StatusCounts::default(),
                    quota: 0.0,
                    used: 0.0,
                    owners: Vec::new(),
                });
                model_at.insert(key, models.len() - 1);
                models.len() - 1
            }
        };
        let sm = &mut models[mi];
        sm.counts.add(&status);
        sm.quota += quota;
        sm.used += used;
        // 共享者名单只收**还在供货**的行：某人把这个模型上的 key 全部下线后，他就不再是这个
        // 模型的共享者（模型本身若还有别人在供，仍留在清单里）。
        if live && !sm.owners.iter().any(|o| o.user_id == owner_id) {
            sm.owners.push(ModelOwner {
                user_id: owner_id,
                email: email.clone(),
                name: name.clone(),
            });
        }
    }

    // `off` 不再供货 ⇒ 摘掉「只有已下线行」的成员与模型（行本身仍被 `totals.keys.off` 记着）
    owners.retain(|o| o.counts.live() > 0);
    models.retain(|m| m.counts.live() > 0);
    owners.sort_by(|a, b| {
        b.counts
            .live()
            .cmp(&a.counts.live())
            .then(a.user_id.cmp(&b.user_id))
    });
    models.sort_by(|a, b| {
        b.counts
            .live()
            .cmp(&a.counts.live())
            .then(a.provider.cmp(&b.provider))
            .then(a.model.cmp(&b.model))
    });

    let users_json: Vec<serde_json::Value> = owners
        .iter()
        .map(|o| {
            let mut list: Vec<&UserModel> =
                o.models.iter().filter(|m| m.counts.live() > 0).collect();
            list.sort_by(|a, b| {
                b.counts
                    .live()
                    .cmp(&a.counts.live())
                    .then(a.provider.cmp(&b.provider))
                    .then(a.model.cmp(&b.model))
            });
            serde_json::json!({
                "user_id": o.user_id,
                "email": o.email,
                "name": o.name,
                "dept_name": o.dept_name,
                "keys": o.counts.to_json(),
                "keys_live": o.counts.live(),
                "quota": o.quota,
                "used": o.used,
                // 上架时间与共享列表同口径（UTC 带 Z）；没有仍在货架上的行时给 null
                "last_created_at": if o.last_created_at.is_empty() {
                    serde_json::Value::Null
                } else {
                    serde_json::Value::String(crate::dao::utc_iso(&o.last_created_at))
                },
                "models": list
                    .iter()
                    .map(|m| {
                        serde_json::json!({
                            "provider": m.provider,
                            "model": m.model,
                            "keys": m.counts.to_json(),
                            "keys_live": m.counts.live(),
                        })
                    })
                    .collect::<Vec<_>>(),
            })
        })
        .collect();

    let models_json: Vec<serde_json::Value> = models
        .iter()
        .map(|m| {
            serde_json::json!({
                "provider": m.provider,
                "model": m.model,
                "keys": m.counts.to_json(),
                "keys_live": m.counts.live(),
                "quota": m.quota,
                "used": m.used,
                "sharers": m.owners.len(),
                "owners": m
                    .owners
                    .iter()
                    .map(|o| {
                        serde_json::json!({
                            "user_id": o.user_id,
                            "email": o.email,
                            "name": o.name,
                        })
                    })
                    .collect::<Vec<_>>(),
            })
        })
        .collect();

    Ok(Json(serde_json::json!({
        "users": users_json,
        "models": models_json,
        "totals": {
            "users": owners.len(),
            "models": models.len(),
            "keys": totals.to_json(),
            "keys_live": totals.live(),
        },
    })))
}
