//! 用户反馈 API（宿主 2026-12-28）：普通用户直接提交，管理员集中查看与处理。
//!
//! - POST   /api/feedback              任何登录用户提交（{content}；空 / 超长被拒）
//! - GET    /api/feedback              用户看自己的反馈（含状态与管理员回复）
//! - GET    /api/admin/feedback        管理员看全部（可选 ?status=open|resolved）
//! - PATCH  /api/admin/feedback/:id    管理员改状态（open / resolved）或回复
//! - DELETE /api/admin/feedback/:id    管理员删除一条反馈

use axum::extract::{Query, State};
use axum::Json;
use rusqlite::params;
use serde::Deserialize;

use crate::routes::{internal, ApiErr, AppState, AuthUser};

/// 反馈内容长度上限（按字符数，不是字节数）。
const MAX_CONTENT_CHARS: usize = 2000;

/// 提交请求
#[derive(Debug, Deserialize)]
pub struct CreateReq {
    pub content: String,
}

/// 管理端列表查询参数
#[derive(Debug, Default, Deserialize)]
pub struct ListQuery {
    #[serde(default)]
    pub status: String,
}

/// 管理端更新请求（两个字段都可省略；省略即保持原值）
#[derive(Debug, Default, Deserialize)]
pub struct PatchReq {
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub reply: Option<String>,
}

/// POST /api/feedback：用户提交一条反馈
pub async fn create(
    State(st): State<AppState>,
    auth: AuthUser,
    Json(req): Json<CreateReq>,
) -> Result<Json<serde_json::Value>, ApiErr> {
    let content = req.content.trim().to_string();
    if content.is_empty() {
        return Err((
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "反馈内容不能为空" })),
        ));
    }
    if content.chars().count() > MAX_CONTENT_CHARS {
        return Err((
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "反馈内容不能超过 2000 字" })),
        ));
    }
    let conn = st.db.lock().map_err(|_| internal("db lock poisoned"))?;
    conn.execute(
        "INSERT INTO feedback (user_id, content) VALUES (?1, ?2)",
        params![auth.user_id, content],
    )
    .map_err(internal)?;
    let id = conn.last_insert_rowid();
    let (created_at, updated_at): (String, String) = conn
        .query_row(
            "SELECT created_at, updated_at FROM feedback WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(internal)?;
    Ok(Json(serde_json::json!({
        "id": id,
        "content": content,
        "status": "open",
        "reply": "",
        "created_at": crate::dao::utc_iso(&created_at),
        "updated_at": crate::dao::utc_iso(&updated_at),
    })))
}

/// GET /api/feedback：用户看自己的反馈（最新在前）
pub async fn list(
    State(st): State<AppState>,
    auth: AuthUser,
) -> Result<Json<Vec<serde_json::Value>>, ApiErr> {
    let conn = st.db.lock().map_err(|_| internal("db lock poisoned"))?;
    let mut stmt = conn
        .prepare(
            "SELECT id, content, status, reply, created_at, updated_at \
             FROM feedback WHERE user_id = ?1 ORDER BY id DESC",
        )
        .map_err(internal)?;
    let rows = stmt
        .query_map([auth.user_id], |r| {
            Ok(serde_json::json!({
                "id": r.get::<_, i64>(0)?,
                "content": r.get::<_, String>(1)?,
                "status": r.get::<_, String>(2)?,
                "reply": r.get::<_, String>(3)?,
                "created_at": crate::dao::utc_iso(&r.get::<_, String>(4)?),
                "updated_at": crate::dao::utc_iso(&r.get::<_, String>(5)?),
            }))
        })
        .map_err(internal)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(internal)?;
    Ok(Json(rows))
}

/// 管理端列表的取列与行映射（两条 SQL 只差 WHERE，列序必须一致）
const ADMIN_COLS: &str = "SELECT f.id, f.user_id, u.email, u.name, f.content, f.status, f.reply, \
                          f.created_at, f.updated_at \
                          FROM feedback f JOIN users u ON u.id = f.user_id";

fn admin_row(r: &rusqlite::Row) -> rusqlite::Result<serde_json::Value> {
    Ok(serde_json::json!({
        "id": r.get::<_, i64>(0)?,
        "user_id": r.get::<_, i64>(1)?,
        "email": r.get::<_, String>(2)?,
        "name": r.get::<_, String>(3)?,
        "content": r.get::<_, String>(4)?,
        "status": r.get::<_, String>(5)?,
        "reply": r.get::<_, String>(6)?,
        "created_at": crate::dao::utc_iso(&r.get::<_, String>(7)?),
        "updated_at": crate::dao::utc_iso(&r.get::<_, String>(8)?),
    }))
}

/// GET /api/admin/feedback：管理员看全部反馈（?status= 过滤；带成员邮箱 / 昵称）
pub async fn admin_list(
    State(st): State<AppState>,
    auth: AuthUser,
    Query(q): Query<ListQuery>,
) -> Result<Json<Vec<serde_json::Value>>, ApiErr> {
    crate::routes::org::require_admin(&auth)?;
    let status = q.status.trim().to_string();
    let conn = st.db.lock().map_err(|_| internal("db lock poisoned"))?;
    let rows = if status.is_empty() {
        let sql = format!("{ADMIN_COLS} ORDER BY f.id DESC");
        let mut stmt = conn.prepare(&sql).map_err(internal)?;
        let out = stmt
            .query_map([], admin_row)
            .map_err(internal)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(internal)?;
        out
    } else {
        let sql = format!("{ADMIN_COLS} WHERE f.status = ?1 ORDER BY f.id DESC");
        let mut stmt = conn.prepare(&sql).map_err(internal)?;
        let out = stmt
            .query_map([&status], admin_row)
            .map_err(internal)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(internal)?;
        out
    };
    Ok(Json(rows))
}

/// PATCH /api/admin/feedback/:id：改状态（open / resolved）或回复
pub async fn admin_patch(
    State(st): State<AppState>,
    auth: AuthUser,
    axum::extract::Path(id): axum::extract::Path<i64>,
    Json(req): Json<PatchReq>,
) -> Result<Json<serde_json::Value>, ApiErr> {
    crate::routes::org::require_admin(&auth)?;
    let conn = st.db.lock().map_err(|_| internal("db lock poisoned"))?;
    let row: Option<(String, String)> = conn
        .query_row(
            "SELECT status, reply FROM feedback WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .ok();
    let Some((cur_status, cur_reply)) = row else {
        return Err((
            axum::http::StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": "反馈不存在" })),
        ));
    };
    let status = match req.status.as_deref().map(str::trim) {
        None | Some("") => cur_status,
        Some(s @ ("open" | "resolved")) => s.to_string(),
        Some(_) => {
            return Err((
                axum::http::StatusCode::BAD_REQUEST,
                Json(serde_json::json!({ "error": "状态只能是 open 或 resolved" })),
            ))
        }
    };
    let reply = match req.reply {
        Some(v) => v.trim().to_string(),
        None => cur_reply,
    };
    conn.execute(
        "UPDATE feedback SET status = ?1, reply = ?2, handled_by = ?3, updated_at = datetime('now') WHERE id = ?4",
        params![status, reply, auth.user_id, id],
    )
    .map_err(internal)?;
    Ok(Json(serde_json::json!({
        "id": id,
        "status": status,
        "reply": reply,
        "handled_by": auth.user_id,
    })))
}

/// DELETE /api/admin/feedback/:id：管理员删除一条反馈
pub async fn admin_remove(
    State(st): State<AppState>,
    auth: AuthUser,
    axum::extract::Path(id): axum::extract::Path<i64>,
) -> Result<Json<serde_json::Value>, ApiErr> {
    crate::routes::org::require_admin(&auth)?;
    let conn = st.db.lock().map_err(|_| internal("db lock poisoned"))?;
    let n = conn
        .execute("DELETE FROM feedback WHERE id = ?1", [id])
        .map_err(internal)?;
    if n == 0 {
        return Err((
            axum::http::StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": "反馈不存在" })),
        ));
    }
    Ok(Json(serde_json::json!({ "id": id, "deleted": true })))
}
