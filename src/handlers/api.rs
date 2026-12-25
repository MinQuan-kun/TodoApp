use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::json;
use worker::{Headers, Request, Response, ResponseBuilder, Result, RouteContext};

use crate::ai::gemini::{
    format_miku_html, resolve_gemini_key, run_miku_chat, ClientChatTurn, MikuChatContext,
};
use crate::auth::crypto::{
    generate_recovery_code, hash_password, normalize_recovery_code, random_uuid, verify_password,
};
use crate::auth::middleware::authenticate_request;
use crate::auth::token::{parse_tz_offset, sign_session_token, SessionClaims};
use crate::config::{gemini_model, session_secret, SESSION_TTL_SECS};
use crate::db::models::{
    format_iso_utc, normalize_notes, normalize_subtasks_list, parse_due_at_to_utc, AuthUser,
    DateFilter, Priority, ProjectRow, Recurrence, SortMode, SubtaskItem, TaskFilter, TaskRow,
};
use crate::db::projects::{
    create_project, get_project_by_id, list_projects, list_projects_since, soft_delete_project,
    update_project, upsert_project_lww,
};
use crate::db::tasks::{
    create_task, delete_task, list_tasks_filtered_api, list_tasks_since, update_task,
    upsert_task_lww, NewTaskInput, TaskQueryFilters, UpdateTaskInput,
};
use crate::db::users::{
    create_user, exists_by_email_or_username, find_user_by_email, find_user_by_id,
    reset_user_password_and_recovery, update_user_password, update_user_recovery_hash,
};

pub fn with_api_cors(mut resp: Response) -> Result<Response> {
    let headers = resp.headers_mut();
    headers.set("Access-Control-Allow-Origin", "*")?;
    headers.set(
        "Access-Control-Allow-Methods",
        "GET, POST, PUT, DELETE, OPTIONS",
    )?;
    headers.set(
        "Access-Control-Allow-Headers",
        "Content-Type, Authorization, X-Gemini-Api-Key",
    )?;
    Ok(resp)
}

pub fn api_preflight(_req: Request, _ctx: RouteContext<()>) -> Result<Response> {
    let headers = Headers::new();
    headers.set("Access-Control-Allow-Origin", "*")?;
    headers.set(
        "Access-Control-Allow-Methods",
        "GET, POST, PUT, DELETE, OPTIONS",
    )?;
    headers.set(
        "Access-Control-Allow-Headers",
        "Content-Type, Authorization, X-Gemini-Api-Key",
    )?;
    Ok(ResponseBuilder::new()
        .with_status(204)
        .with_headers(headers)
        .empty())
}

fn json_status<T: Serialize>(status: u16, value: &T) -> Result<Response> {
    let resp = Response::from_json(value)?.with_status(status);
    with_api_cors(resp)
}

fn api_error(status: u16, message: &str) -> Result<Response> {
    json_status(status, &json!({ "error": message }))
}

fn issue_bearer_token(user: &AuthUser, secret: &str) -> Result<String> {
    let now_secs = Utc::now().timestamp();
    let claims = SessionClaims {
        sub: user.id.clone(),
        username: user.username.clone(),
        email: user.email.clone(),
        exp: now_secs + SESSION_TTL_SECS,
    };
    sign_session_token(&claims, secret.as_bytes())
        .map_err(|e| worker::Error::RustError(e.to_string()))
}

#[derive(Deserialize)]
struct ApiRegisterReq {
    username: String,
    email: String,
    password: String,
}

#[derive(Deserialize)]
struct ApiLoginReq {
    email: String,
    password: String,
}

pub async fn api_register(mut req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let Ok(body) = req.json::<ApiRegisterReq>().await else {
        return api_error(400, "Dữ liệu đăng ký không hợp lệ.");
    };

    let username = body.username.trim().to_string();
    let email = body.email.trim().to_string();
    let password = body.password;

    if username.is_empty() || email.is_empty() || password.is_empty() {
        return api_error(400, "Vui lòng nhập đầy đủ thông tin.");
    }
    if password.chars().count() < 6 {
        return api_error(400, "Mật khẩu phải có ít nhất 6 ký tự.");
    }

    let db = ctx.d1("DB")?;
    if exists_by_email_or_username(&db, &email, &username).await? {
        return api_error(400, "Email hoặc Tên người dùng đã tồn tại.");
    }

    let password_hash = hash_password(&password).await?;
    let recovery_code = generate_recovery_code()?;
    let recovery_hash = hash_password(&normalize_recovery_code(&recovery_code)).await?;
    let user_id = random_uuid();
    let now_iso = format_iso_utc(Utc::now());
    let row = create_user(
        &db,
        &user_id,
        &username,
        &email,
        &password_hash,
        &recovery_hash,
        &now_iso,
    )
    .await?;

    let user = AuthUser {
        id: row.id,
        username: row.username,
        email: row.email,
    };
    let secret = session_secret(&ctx.env)?;
    let token = issue_bearer_token(&user, &secret)?;

    json_status(
        201,
        &json!({ "token": token, "user": user, "recovery_code": recovery_code }),
    )
}

pub async fn api_login(mut req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let Ok(body) = req.json::<ApiLoginReq>().await else {
        return api_error(400, "Dữ liệu đăng nhập không hợp lệ.");
    };

    let email = body.email.trim().to_string();
    if email.is_empty() || body.password.is_empty() {
        return api_error(400, "Vui lòng nhập đầy đủ Email và Mật khẩu.");
    }

    let db = ctx.d1("DB")?;
    let user_opt = find_user_by_email(&db, &email).await?;
    let valid = match &user_opt {
        Some(u) => verify_password(&body.password, &u.password_hash)
            .await
            .unwrap_or(false),
        None => false,
    };

    let Some(row) = user_opt.filter(|_| valid) else {
        return api_error(401, "Email hoặc mật khẩu không hợp lệ.");
    };

    let user = AuthUser {
        id: row.id,
        username: row.username,
        email: row.email,
    };
    let secret = session_secret(&ctx.env)?;
    let token = issue_bearer_token(&user, &secret)?;

    json_status(200, &json!({ "token": token, "user": user }))
}

pub async fn api_me(req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let Some(user) = authenticate_request(&req, &ctx.env) else {
        return api_error(401, "Chưa đăng nhập hoặc token hết hạn.");
    };
    let db = ctx.d1("DB")?;
    let has_recovery = find_user_by_id(&db, &user.id)
        .await?
        .and_then(|u| u.recovery_hash)
        .is_some();
    json_status(200, &json!({ "user": user, "has_recovery": has_recovery }))
}

#[derive(Deserialize)]
struct ApiChangePasswordReq {
    current_password: String,
    new_password: String,
}

#[derive(Deserialize)]
struct ApiRecoveryReq {
    current_password: String,
}

#[derive(Deserialize)]
struct ApiResetPasswordReq {
    email: String,
    recovery_code: String,
    new_password: String,
}

pub async fn api_change_password(mut req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let Some(auth) = authenticate_request(&req, &ctx.env) else {
        return api_error(401, "Unauthorized");
    };
    let Ok(body) = req.json::<ApiChangePasswordReq>().await else {
        return api_error(400, "JSON không hợp lệ.");
    };
    if body.new_password.chars().count() < 6 {
        return api_error(400, "Mật khẩu mới phải có ít nhất 6 ký tự.");
    }
    let db = ctx.d1("DB")?;
    let Some(user) = find_user_by_id(&db, &auth.id).await? else {
        return api_error(404, "Không tìm thấy tài khoản.");
    };
    if !verify_password(&body.current_password, &user.password_hash)
        .await
        .unwrap_or(false)
    {
        return api_error(401, "Mật khẩu hiện tại không đúng.");
    }
    let new_hash = hash_password(&body.new_password).await?;
    update_user_password(&db, &auth.id, &new_hash).await?;
    json_status(200, &json!({ "ok": true }))
}

pub async fn api_regenerate_recovery(mut req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let Some(auth) = authenticate_request(&req, &ctx.env) else {
        return api_error(401, "Unauthorized");
    };
    let Ok(body) = req.json::<ApiRecoveryReq>().await else {
        return api_error(400, "JSON không hợp lệ.");
    };
    let db = ctx.d1("DB")?;
    let Some(user) = find_user_by_id(&db, &auth.id).await? else {
        return api_error(404, "Không tìm thấy tài khoản.");
    };
    if !verify_password(&body.current_password, &user.password_hash)
        .await
        .unwrap_or(false)
    {
        return api_error(401, "Mật khẩu hiện tại không đúng.");
    }
    let code = generate_recovery_code()?;
    let hash = hash_password(&normalize_recovery_code(&code)).await?;
    update_user_recovery_hash(&db, &auth.id, &hash).await?;
    json_status(200, &json!({ "ok": true, "recovery_code": code }))
}

pub async fn api_reset_password(mut req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let Ok(body) = req.json::<ApiResetPasswordReq>().await else {
        return api_error(400, "JSON không hợp lệ.");
    };
    let email = body.email.trim().to_string();
    let normalized = normalize_recovery_code(&body.recovery_code);
    if email.is_empty() || normalized.is_empty() {
        return api_error(400, "Vui lòng nhập đầy đủ Email và Mã khôi phục.");
    }
    if body.new_password.chars().count() < 6 {
        return api_error(400, "Mật khẩu mới phải có ít nhất 6 ký tự.");
    }
    let db = ctx.d1("DB")?;
    let user_opt = find_user_by_email(&db, &email).await?;
    let valid = match user_opt.as_ref().and_then(|u| u.recovery_hash.as_deref()) {
        Some(rhash) => verify_password(&normalized, rhash).await.unwrap_or(false),
        None => false,
    };
    let Some(user) = user_opt.filter(|_| valid) else {
        return api_error(401, "Email hoặc Mã khôi phục không đúng.");
    };
    let new_pw_hash = hash_password(&body.new_password).await?;
    let next_code = generate_recovery_code()?;
    let next_hash = hash_password(&normalize_recovery_code(&next_code)).await?;
    reset_user_password_and_recovery(&db, &user.id, &new_pw_hash, &next_hash).await?;
    json_status(200, &json!({ "ok": true, "recovery_code": next_code }))
}

#[derive(Deserialize)]
struct ApiProjectReq {
    name: Option<String>,
    color: Option<String>,
}

pub async fn api_list_projects(req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let Some(user) = authenticate_request(&req, &ctx.env) else {
        return api_error(401, "Unauthorized");
    };
    let db = ctx.d1("DB")?;
    let projects = list_projects(&db, &user.id).await?;
    json_status(200, &json!({ "projects": projects }))
}

pub async fn api_create_project(mut req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let Some(user) = authenticate_request(&req, &ctx.env) else {
        return api_error(401, "Unauthorized");
    };
    let Ok(body) = req.json::<ApiProjectReq>().await else {
        return api_error(400, "JSON không hợp lệ.");
    };
    let name = body.name.as_deref().map(str::trim).unwrap_or("");
    if name.is_empty() {
        return api_error(400, "Tên danh mục không được để trống.");
    }
    let db = ctx.d1("DB")?;
    let id = random_uuid();
    let now_iso = format_iso_utc(Utc::now());
    let project = create_project(&db, &id, &user.id, name, body.color.as_deref(), &now_iso).await?;
    json_status(201, &json!({ "project": project }))
}

pub async fn api_update_project(mut req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let Some(user) = authenticate_request(&req, &ctx.env) else {
        return api_error(401, "Unauthorized");
    };
    let Some(project_id) = ctx.param("id").cloned() else {
        return api_error(400, "Thiếu ID danh mục.");
    };
    let Ok(body) = req.json::<ApiProjectReq>().await else {
        return api_error(400, "JSON không hợp lệ.");
    };
    let db = ctx.d1("DB")?;
    let now_iso = format_iso_utc(Utc::now());
    let Some(project) = update_project(
        &db,
        &project_id,
        &user.id,
        body.name.as_deref(),
        body.color.as_deref(),
        &now_iso,
    )
    .await?
    else {
        return api_error(404, "Không tìm thấy danh mục.");
    };
    json_status(200, &json!({ "project": project }))
}

pub async fn api_delete_project(req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let Some(user) = authenticate_request(&req, &ctx.env) else {
        return api_error(401, "Unauthorized");
    };
    let Some(project_id) = ctx.param("id").cloned() else {
        return api_error(400, "Thiếu ID danh mục.");
    };
    let db = ctx.d1("DB")?;
    let now_iso = format_iso_utc(Utc::now());
    let Some(project) = soft_delete_project(&db, &project_id, &user.id, &now_iso).await? else {
        return api_error(404, "Không tìm thấy danh mục.");
    };
    json_status(200, &json!({ "project": project }))
}

#[derive(Deserialize, Default)]
struct ApiTaskListQuery {
    q: Option<String>,
    status: Option<String>,
    priority: Option<String>,
    project_id: Option<String>,
    tag: Option<String>,
    due: Option<String>,
    sort: Option<String>,
}

#[derive(Deserialize)]
struct ApiCreateTaskReq {
    title: String,
    priority: Option<String>,
    due_at: Option<String>,
    project_id: Option<String>,
    tags: Option<Vec<String>>,
    notes: Option<String>,
    subtasks: Option<Vec<SubtaskItem>>,
    recurrence: Option<String>,
}

#[derive(Deserialize)]
struct ApiUpdateTaskReq {
    expected_version: Option<String>,
    title: Option<String>,
    status: Option<String>,
    priority: Option<String>,
    due_at: Option<Option<String>>,
    project_id: Option<Option<String>>,
    tags: Option<Vec<String>>,
    notes: Option<String>,
    subtasks: Option<Vec<SubtaskItem>>,
    recurrence: Option<String>,
    tz_offset_minutes: Option<i32>,
}

pub async fn api_list_tasks(req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let Some(user) = authenticate_request(&req, &ctx.env) else {
        return api_error(401, "Unauthorized");
    };
    let query: ApiTaskListQuery = req.query().unwrap_or_default();
    let cookie = req.headers().get("Cookie").ok().flatten();
    let tz_offset = parse_tz_offset(cookie.as_deref());

    let filters = TaskQueryFilters {
        date_filter: Some(
            query
                .due
                .as_deref()
                .map(DateFilter::from_str_lossy)
                .unwrap_or(DateFilter::All),
        ),
        task_filter: Some(
            query
                .status
                .as_deref()
                .map(TaskFilter::from_str_lossy)
                .unwrap_or(TaskFilter::All),
        ),
        priority: Priority::from_optional(query.priority.as_deref()),
        project_id: query.project_id.as_deref(),
        tag: query.tag.as_deref(),
        search: query.q.as_deref(),
        sort: Some(
            query
                .sort
                .as_deref()
                .map(SortMode::from_str_lossy)
                .unwrap_or(SortMode::Newest),
        ),
    };

    let db = ctx.d1("DB")?;
    let tasks = list_tasks_filtered_api(&db, &user.id, &filters, Utc::now(), tz_offset).await?;
    json_status(200, &json!({ "tasks": tasks }))
}

pub async fn api_create_task(mut req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let Some(user) = authenticate_request(&req, &ctx.env) else {
        return api_error(401, "Unauthorized");
    };
    let Ok(body) = req.json::<ApiCreateTaskReq>().await else {
        return api_error(400, "JSON không hợp lệ.");
    };
    let title = body.title.trim();
    if title.is_empty() {
        return api_error(400, "Tiêu đề không được để trống.");
    }

    let db = ctx.d1("DB")?;
    let project_id = match body
        .project_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(pid) if get_project_by_id(&db, pid, &user.id).await?.is_some() => Some(pid),
        _ => None,
    };

    let priority = body
        .priority
        .as_deref()
        .map(Priority::from_str_lossy)
        .unwrap_or(Priority::Medium);
    let due_at = parse_due_at_to_utc(body.due_at.as_deref(), 0);
    let tags = body.tags.unwrap_or_default();
    let (_, tags_json) = crate::db::models::normalize_tags_list(&tags);
    let notes = body
        .notes
        .as_deref()
        .map(normalize_notes)
        .unwrap_or_default();
    let subtasks = body.subtasks.unwrap_or_default();
    let (_, subtasks_json) = normalize_subtasks_list(&subtasks);
    let recurrence = body
        .recurrence
        .as_deref()
        .map(Recurrence::from_str_lossy)
        .unwrap_or(Recurrence::None);
    let id = random_uuid();
    let now_iso = format_iso_utc(Utc::now());

    let task = create_task(
        &db,
        &NewTaskInput {
            id: &id,
            user_id: &user.id,
            title,
            priority,
            due_at: due_at.as_deref(),
            project_id,
            tags_json: &tags_json,
            notes: &notes,
            subtasks_json: &subtasks_json,
            recurrence,
            now_iso: &now_iso,
        },
    )
    .await?;

    json_status(201, &json!({ "task": task }))
}

pub async fn api_update_task(mut req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let Some(user) = authenticate_request(&req, &ctx.env) else {
        return api_error(401, "Unauthorized");
    };
    let Some(task_id) = ctx.param("id").cloned() else {
        return api_error(400, "Thiếu ID công việc.");
    };
    let Ok(body) = req.json::<ApiUpdateTaskReq>().await else {
        return api_error(400, "JSON không hợp lệ.");
    };

    let db = ctx.d1("DB")?;
    let (update_due_at, new_due_at) = match body.due_at {
        Some(opt) => (true, parse_due_at_to_utc(opt.as_deref(), 0)),
        None => (false, None),
    };

    let (update_project_id, new_project_id) = match body.project_id {
        Some(Some(pid)) => {
            let trimmed = pid.trim().to_string();
            if !trimmed.is_empty() && get_project_by_id(&db, &trimmed, &user.id).await?.is_some() {
                (true, Some(trimmed))
            } else {
                (true, None)
            }
        }
        Some(None) => (true, None),
        None => (false, None),
    };

    let new_tags_json = body
        .tags
        .map(|list| crate::db::models::normalize_tags_list(&list).1);
    let new_subtasks_json = body.subtasks.map(|list| normalize_subtasks_list(&list).1);
    let new_recurrence = body.recurrence.as_deref().map(Recurrence::from_str_lossy);
    let now_iso = format_iso_utc(Utc::now());

    let Some(task) = update_task(
        &db,
        &task_id,
        &user.id,
        &UpdateTaskInput {
            expected_version: body.expected_version.as_deref(),
            new_title: body.title.as_deref(),
            new_status: body.status.as_deref(),
            new_priority: Priority::from_optional(body.priority.as_deref()),
            update_due_at,
            new_due_at: new_due_at.as_deref(),
            update_project_id,
            new_project_id: new_project_id.as_deref(),
            new_tags_json: new_tags_json.as_deref(),
            new_notes: body.notes.as_deref(),
            new_subtasks_json: new_subtasks_json.as_deref(),
            new_recurrence,
            tz_offset_minutes: body.tz_offset_minutes.unwrap_or(-420),
        },
        &now_iso,
    )
    .await?
    else {
        return api_error(404, "Không tìm thấy công việc.");
    };

    json_status(200, &json!({ "task": task }))
}

pub async fn api_delete_task(req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let Some(user) = authenticate_request(&req, &ctx.env) else {
        return api_error(401, "Unauthorized");
    };
    let Some(task_id) = ctx.param("id").cloned() else {
        return api_error(400, "Thiếu ID công việc.");
    };
    let db = ctx.d1("DB")?;
    let now_iso = format_iso_utc(Utc::now());
    let Some(task) = delete_task(&db, &task_id, &user.id, &now_iso).await? else {
        return api_error(404, "Không tìm thấy công việc.");
    };
    json_status(200, &json!({ "task": task }))
}

#[derive(Deserialize, Default)]
struct ApiSyncReq {
    last_sync_at: Option<String>,
    #[serde(default)]
    projects: Vec<ProjectRow>,
    #[serde(default)]
    tasks: Vec<TaskRow>,
}

pub async fn api_sync(mut req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let Some(user) = authenticate_request(&req, &ctx.env) else {
        return api_error(401, "Unauthorized");
    };
    let Ok(body) = req.json::<ApiSyncReq>().await else {
        return api_error(400, "Payload sync không hợp lệ.");
    };

    let db = ctx.d1("DB")?;
    let server_time = format_iso_utc(Utc::now());

    for project in &body.projects {
        if project.id.trim().is_empty() || project.name.trim().is_empty() {
            continue;
        }
        upsert_project_lww(&db, project, &user.id).await?;
    }

    for mut task in body.tasks {
        if task.id.trim().is_empty() || task.title.trim().is_empty() {
            continue;
        }
        if let Some(ref pid) = task.project_id {
            if get_project_by_id(&db, pid, &user.id).await?.is_none() {
                task.project_id = None;
            }
        }
        upsert_task_lww(&db, &task, &user.id).await?;
    }

    let projects = list_projects_since(&db, &user.id, body.last_sync_at.as_deref()).await?;
    let tasks = list_tasks_since(&db, &user.id, body.last_sync_at.as_deref()).await?;

    json_status(
        200,
        &json!({
            "server_time": server_time,
            "projects": projects,
            "tasks": tasks,
        }),
    )
}

#[derive(Deserialize)]
struct ApiChatReq {
    message: String,
    #[serde(default)]
    history: Vec<ClientChatTurn>,
    tz_offset_minutes: Option<i32>,
}

pub async fn api_chat(mut req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let Some(user) = authenticate_request(&req, &ctx.env) else {
        return api_error(401, "Unauthorized");
    };
    let resolved_key = resolve_gemini_key(&req, &ctx.env);
    let Ok(body) = req.json::<ApiChatReq>().await else {
        return api_error(400, "JSON chat không hợp lệ.");
    };
    let message = body.message.trim();
    if message.is_empty() {
        return api_error(400, "Bạn muốn hỏi gì nè?");
    }
    if message.chars().count() > 500 {
        let msg = "Tin nhắn dài quá rồi (tối đa **500 ký tự** thôi nha để tiết kiệm năng lượng cho Miku)! 📝✨";
        return json_status(
            200,
            &json!({
                "reply_text": msg,
                "reply_html": format_miku_html(msg),
                "tasks_mutated": false,
            }),
        );
    }

    let resolved = match resolved_key {
        Ok(k) => k,
        Err(msg) => {
            return json_status(
                200,
                &json!({
                    "reply_text": msg,
                    "reply_html": format_miku_html(msg),
                    "tasks_mutated": false,
                }),
            );
        }
    };

    let model = gemini_model(&ctx.env);
    let db = ctx.d1("DB")?;
    let tz_offset = body.tz_offset_minutes.unwrap_or(-420);
    let chat_ctx = MikuChatContext {
        user_id: &user.id,
        username: &user.username,
        api_key: resolved.as_str(),
        model: &model,
        tz_offset_minutes: tz_offset,
    };

    match run_miku_chat(&db, &chat_ctx, message, &body.history).await {
        Ok(reply) => json_status(
            200,
            &json!({
                "reply_text": reply.reply_text,
                "reply_html": format_miku_html(&reply.reply_text),
                "tasks_mutated": reply.tasks_mutated,
                "proposal": reply.proposal,
            }),
        ),
        Err(err) => {
            worker::console_error!("API Gemini chat error: {err}");
            let msg = if resolved.is_custom() && err.to_string().contains("Gemini API HTTP 40") {
                "Gemini Token cá nhân của bạn không hợp lệ hoặc hết hạn mức. Kiểm tra lại key nhé! 🔑😿"
            } else {
                "Miku bị lỗi khi kết nối tới Gemini rồi... 🎤😿"
            };
            json_status(
                200,
                &json!({
                    "reply_text": msg,
                    "reply_html": format_miku_html(msg),
                    "tasks_mutated": false,
                }),
            )
        }
    }
}

#[derive(Deserialize, Default)]
struct SnapshotQuery {
    start: Option<String>,
    end: Option<String>,
}
pub async fn workspace(req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let Some(user) = authenticate_request(&req, &ctx.env) else {
        return api_error(401, "Unauthorized");
    };
    let db = ctx.d1("DB")?;
    let q: SnapshotQuery = req.query().unwrap_or_default();
    let tasks = match (q.start, q.end) {
        (None, None) => list_tasks_since(&db, &user.id, None).await?,
        (Some(a), Some(b)) if a < b => {
            crate::db::tasks::planner_tasks(&db, &user.id, &a, &b).await?
        }
        _ => return api_error(400, "Khoảng ngày không hợp lệ."),
    };
    let projects = list_projects(&db, &user.id).await?;
    json_status(200, &json!({"tasks":tasks,"projects":projects}))
}
pub async fn restore(req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let Some(user) = authenticate_request(&req, &ctx.env) else {
        return api_error(401, "Unauthorized");
    };
    let id = ctx.param("id").cloned().unwrap_or_default();
    let db = ctx.d1("DB")?;
    use worker::wasm_bindgen::JsValue;
    let res = db
        .prepare(
            "UPDATE tasks SET deleted_at = NULL, updated_at = ?1
        WHERE id = ?2 AND user_id = ?3 AND julianday(deleted_at) > julianday('now','-30 days')",
        )
        .bind(&[
            JsValue::from_str(&format_iso_utc(Utc::now())),
            JsValue::from_str(&id),
            JsValue::from_str(&user.id),
        ])?
        .run()
        .await?;
    if res.meta()?.and_then(|m| m.changes) == Some(0) {
        return api_error(404, "Việc đã hết hạn khôi phục.");
    }
    json_status(200, &json!({"ok":true}))
}

pub async fn api_confirm(mut req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let Some(user) = authenticate_request(&req, &ctx.env) else {
        return api_error(401, "Unauthorized");
    };
    let Ok(body) = req.json::<crate::ai::gemini::Approval>().await else {
        return api_error(400, "Lựa chọn không hợp lệ.");
    };
    match crate::ai::gemini::confirm(&ctx.d1("DB")?, &user.id, body).await? {
        Some(reply) => json_status(
            200,
            &json!({"reply_text":reply.reply_text,"tasks_mutated":reply.tasks_mutated}),
        ),
        None => api_error(
            409,
            "Đề xuất đã hết hạn hoặc đã xử lý. Hãy yêu cầu đề xuất mới.",
        ),
    }
}
