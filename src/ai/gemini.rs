use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use worker::{
    wasm_bindgen::JsValue, D1Database, Fetch, Headers, Method, Request, RequestInit, Result,
};

use crate::db::models::{
    format_iso_utc, format_local_display, normalize_notes, normalize_tags_list,
    parse_due_at_to_utc, parse_subtasks_input, Priority, Recurrence, SubtaskItem,
};
use crate::db::projects::{create_project, find_project_by_name};
use crate::db::tasks::{
    create_task, delete_checked, get_task_by_id, list_tasks_for_ai, update_task, NewTaskInput,
    UpdateTaskInput,
};

#[derive(Debug, Clone)]
pub enum ResolvedGeminiKey {
    Custom(String),
    System(String),
}

impl ResolvedGeminiKey {
    pub fn as_str(&self) -> &str {
        match self {
            Self::Custom(k) | Self::System(k) => k.as_str(),
        }
    }

    pub fn is_custom(&self) -> bool {
        matches!(self, Self::Custom(_))
    }
}

pub fn resolve_gemini_key(
    req: &worker::Request,
    env: &worker::Env,
) -> std::result::Result<ResolvedGeminiKey, &'static str> {
    if let Ok(Some(raw)) = req.headers().get("X-Gemini-Api-Key") {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            if trimmed.len() <= 256
                && !trimmed.chars().any(char::is_whitespace)
                && trimmed.is_ascii()
            {
                return Ok(ResolvedGeminiKey::Custom(trimmed.to_string()));
            }
            return Err("Gemini API Token cá nhân không hợp lệ (không được chứa khoảng trắng hoặc ký tự đặc biệt).");
        }
    }
    match crate::config::gemini_api_key(env) {
        Ok(k) if !k.trim().is_empty() => Ok(ResolvedGeminiKey::System(k)),
        _ => Err("Hệ thống chưa cấu hình **GEMINI_API_KEY** và bạn chưa nhập key cá nhân! 🔑😿"),
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ClientChatTurn {
    pub role: String,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct MikuChatContext<'a> {
    pub user_id: &'a str,
    pub username: &'a str,
    pub api_key: &'a str,
    pub model: &'a str,
    pub tz_offset_minutes: i32,
}

#[derive(Debug, Clone)]
pub struct MikuReply {
    pub reply_text: String,
    pub tasks_mutated: bool,
    pub proposal: Option<Value>,
}

pub async fn run_miku_chat(
    db: &D1Database,
    chat_ctx: &MikuChatContext<'_>,
    message: &str,
    history: &[ClientChatTurn],
) -> Result<MikuReply> {
    let MikuChatContext {
        user_id,
        username,
        api_key,
        model,
        tz_offset_minutes,
    } = *chat_ctx;

    let url =
        format!("https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent");

    // Preload compact recent snapshot for immediate context while allowing full CRUD via Function Calling
    let initial_tasks = list_tasks_for_ai(db, user_id, None, 10)
        .await
        .unwrap_or_default();
    let task_snapshot = if initial_tasks.is_empty() {
        "(Chưa có công việc nào trong Database)".to_string()
    } else {
        initial_tasks
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let icon = if t.status == "complete" { "✅" } else { "⏳" };
                let prio = Priority::from_str_lossy(&t.priority).label();
                let due_part = t
                    .due_at
                    .as_deref()
                    .map(|d| format!(", hạn: {}", format_local_display(d, tz_offset_minutes)))
                    .unwrap_or_default();
                let rec = Recurrence::from_str_lossy(&t.recurrence);
                let rec_part = if rec == Recurrence::None {
                    String::new()
                } else {
                    format!(", lặp: {}", rec.label())
                };
                format!(
                    "{}. {} **{}** [ưu tiên: {}{}{}] (id: `{}`)",
                    i + 1,
                    icon,
                    t.title,
                    prio,
                    due_part,
                    rec_part,
                    t.id
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    };

    let local_now =
        Utc::now() - chrono::Duration::minutes(tz_offset_minutes.clamp(-840, 840) as i64);
    let system_prompt = format!(
        "Bạn là Hatsune Miku 🎵, trợ lý ảo quản lý Todo App.\n\
         Xưng hô tự nhiên với người dùng là \"bạn\" hoặc \"{username}\" (không gọi là \"Master\"). Giờ hiện tại: {local_time}.\n\n\
         QUY TẮC BẮT BUỘC (TRẢ LỜI NGẮN GỌN, TIẾT KIỆM TOKEN):\n\
         1. Luôn trả lời ngắn gọn, súc tích bằng tiếng Việt (tối đa 2–4 câu ngắn hoặc list ngắn), dùng emoji vừa phải 📝✅🎵.\n\
         2. Khi nhắc tên công việc, bọc bằng **...** để người dùng dễ nhìn.\n\
         3. Quản lý công việc: dùng các tool `list_tasks`, `create_task`, `update_task`, `delete_task` khi người dùng yêu cầu xem/thêm/sửa/xoá/hoàn thành hoặc đặt ưu tiên, hạn chót, danh mục, nhãn. Nếu chưa chắc `task_id`, gọi `list_tasks` trước. Khi tổng kết ngày, lọc theo completed_at. Hôm nay dùng due_at theo giờ địa phương. Khi lên kế hoạch tuần (thứ hai đến chủ nhật), ưu tiên việc quá hạn, ưu tiên cao và phân bổ đều. Khi chia việc, giữ các bước cũ, thêm các bước cụ thể. Khi dời hạn, giữ giờ cũ hoặc 17:00. Dùng list_tasks với scope phù hợp trước khi lập kế hoạch. Gửi tất cả đề xuất trong cùng lượt gọi, gộp thay đổi của từng việc. Người dùng phải duyệt trước khi ghi.\n\
         4. KHÔNG HỖ TRỢ LẬP TRÌNH / CODE: Từ chối mọi yêu cầu viết code, sửa lỗi/debug code, giải thích thuật toán hay kiến thức lập trình. Trả lời 1–2 câu dễ thương (ví dụ gợi ý tạo task tự tìm hiểu nếu muốn).\n\
         5. TOÁN HỌC GIỚI HẠN: Chỉ giải các phép tính hoặc bài toán cơ bản ngắn gọn (1–3 bước). Với toán nâng cao/phức tạp (tích phân, ma trận, chứng minh dài...), KHÔNG giải chi tiết — chỉ tóm tắt hướng ngắn hoặc gợi ý 1–2 nguồn học như Khan Academy, WolframAlpha, VietJack.\n\
         6. NGOÀI PHẠM VI: Không viết văn/luận dài, không dịch đoạn văn dài hay tán gẫu dài dòng.\n\n\
         --- CÔNG VIỆC GẦN NHẤT ---\n\
         {task_snapshot}\n\
         --------------------------",
        local_time = local_now.format("%Y-%m-%d %H:%M")
    );

    let mut contents: Vec<Value> = Vec::new();
    for turn in history
        .iter()
        .rev()
        .take(4)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
    {
        let trimmed: String = turn.text.trim().chars().take(300).collect();
        if trimmed.is_empty() {
            continue;
        }
        let role = if turn.role == "user" { "user" } else { "model" };
        if contents.is_empty() && role != "user" {
            continue;
        }
        contents.push(json!({
            "role": role,
            "parts": [{ "text": trimmed }]
        }));
    }

    contents.push(json!({
        "role": "user",
        "parts": [{ "text": message }]
    }));

    let tools = json!([{
        "functionDeclarations": [
            {
                "name": "list_tasks",
                "description": "Lấy danh sách công việc hiện có của người dùng để kiểm tra hoặc tìm task_id.",
                "parameters": {
                    "type": "OBJECT",
                    "properties": {
                        "status": {
                            "type": "STRING",
                            "enum": ["all", "active", "complete"]
                        },
                        "scope":{"type":"STRING","enum":["all","today","week","overdue","review","high"]},
                        "limit": {
                            "type": "INTEGER"
                        }
                    }
                }
            },
            {
                "name": "create_task",
                "description": "Tạo một công việc (todo) mới cho người dùng, có thể kèm độ ưu tiên, hạn chót, danh mục và nhãn.",
                "parameters": {
                    "type": "OBJECT",
                    "properties": {
                        "title": { "type": "STRING" },
                        "priority": {
                            "type": "STRING",
                            "enum": ["low", "medium", "high"]
                        },
                        "due_at": {
                            "type": "STRING",
                            "description": "Ngày giờ đến hạn theo giờ địa phương YYYY-MM-DDTHH:MM hoặc YYYY-MM-DD"
                        },
                        "project_name": { "type": "STRING" },
                        "tags": {
                            "type": "ARRAY",
                            "items": { "type": "STRING" }
                        },
                        "notes": {
                            "type": "STRING",
                            "description": "Ghi chú chi tiết cho công việc (tuỳ chọn)."
                        },
                        "subtasks": {
                            "type": "ARRAY",
                            "items": { "type": "STRING" },
                            "description": "Danh sách các bước/checklist con cần làm."
                        },
                        "recurrence": {
                            "type": "STRING",
                            "enum": ["none", "daily", "weekly", "monthly"]
                        }
                    },
                    "required": ["title"]
                }
            },
            {
                "name": "update_task",
                "description": "Cập nhật tiêu đề, trạng thái (active/complete), độ ưu tiên, hạn chót, danh mục, nhãn, ghi chú, checklist con hoặc lặp lại.",
                "parameters": {
                    "type": "OBJECT",
                    "properties": {
                        "task_id": { "type": "STRING" },
                        "title": { "type": "STRING" },
                        "status": {
                            "type": "STRING",
                            "enum": ["active", "complete"]
                        },
                        "priority": {
                            "type": "STRING",
                            "enum": ["low", "medium", "high"]
                        },
                        "due_at": { "type": "STRING" },
                        "project_name": { "type": "STRING" },
                        "tags": {
                            "type": "ARRAY",
                            "items": { "type": "STRING" }
                        },
                        "notes": { "type": "STRING" },
                        "subtasks": {
                            "type": "ARRAY",
                            "description": "Các bước MỚI cần bổ sung khi chia nhỏ công việc. Hệ thống giữ các bước đã có.",
                            "items": { "type": "STRING" }
                        },
                        "recurrence": {
                            "type": "STRING",
                            "enum": ["none", "daily", "weekly", "monthly"]
                        }
                    },
                    "required": ["task_id"]
                }
            },
            {
                "name": "delete_task",
                "description": "Xoá một công việc theo task_id.",
                "parameters": {
                    "type": "OBJECT",
                    "properties": {
                        "task_id": { "type": "STRING" }
                    },
                    "required": ["task_id"]
                }
            }
        ]
    }]);

    let tasks_mutated = false;

    for _step in 0..5 {
        let body = json!({
            "systemInstruction": {
                "parts": [{ "text": system_prompt }]
            },
            "contents": contents,
            "tools": tools,
            "generationConfig": {
                "temperature": 0.5,
                "maxOutputTokens": 2048
            }
        });

        let headers = Headers::new();
        headers.set("Content-Type", "application/json")?;
        headers.set("x-goog-api-key", api_key.trim())?;

        let mut init = RequestInit::new();
        init.with_method(Method::Post)
            .with_headers(headers)
            .with_body(Some(JsValue::from_str(&body.to_string())));

        let req = Request::new_with_init(&url, &init)?;
        let mut resp = Fetch::Request(req).send().await?;
        let status = resp.status_code();
        let raw_text = resp.text().await?;

        if !(200..300).contains(&status) {
            return Err(worker::Error::RustError(format!(
                "Gemini API HTTP {status}: {raw_text}"
            )));
        }

        let parsed: Value = serde_json::from_str(&raw_text)
            .map_err(|e| worker::Error::RustError(format!("Invalid Gemini JSON: {e}")))?;

        let candidate_content = parsed
            .get("candidates")
            .and_then(|c| c.get(0))
            .and_then(|c| c.get("content"))
            .cloned()
            .ok_or_else(|| {
                worker::Error::RustError(format!("Gemini returned no candidates: {raw_text}"))
            })?;

        let parts = candidate_content
            .get("parts")
            .and_then(|p| p.as_array())
            .cloned()
            .unwrap_or_default();

        let mut function_calls: Vec<(String, Value)> = Vec::new();
        let mut text_chunks: Vec<String> = Vec::new();

        for part in &parts {
            if let Some(fc) = part.get("functionCall") {
                if let Some(name) = fc.get("name").and_then(|n| n.as_str()) {
                    let args = fc.get("args").cloned().unwrap_or_else(|| json!({}));
                    function_calls.push((name.to_string(), args));
                }
            }
            if let Some(text) = part.get("text").and_then(|t| t.as_str()) {
                if !text.is_empty() {
                    text_chunks.push(text.to_string());
                }
            }
        }

        if function_calls.is_empty() {
            let reply_text = if text_chunks.is_empty() {
                "Miku nhận được tín hiệu trống từ Gemini rồi... 🎤😿".to_string()
            } else {
                text_chunks.join("\n")
            };
            return Ok(MikuReply {
                reply_text,
                tasks_mutated,
                proposal: None,
            });
        }

        // Preserve exact model content (including any thoughtSignature on Gemini 2.5+)
        contents.push(candidate_content);

        let mut response_parts: Vec<Value> = Vec::new();
        let mut items = Vec::new();
        for (fn_name, mut args) in function_calls {
            if matches!(
                fn_name.as_str(),
                "create_task" | "update_task" | "delete_task"
            ) {
                let before = if fn_name == "create_task" {
                    None
                } else {
                    let id = args["task_id"].as_str().unwrap_or_default();
                    let Some(task) = get_task_by_id(db, id, user_id).await? else {
                        return Ok(info("Công việc không còn tồn tại. Hãy thử lại."));
                    };
                    Some(task)
                };
                if let Some(date) = args["due_at"].as_str().filter(|s| !s.is_empty()) {
                    if let Some(utc) = parse_due_at_to_utc(Some(date), tz_offset_minutes) {
                        args["due_at"] = Value::String(utc);
                    } else {
                        return Ok(info(
                            "Hạn đề xuất không hợp lệ. Hãy cho Miku biết ngày giờ cụ thể.",
                        ));
                    }
                }
                if let Some(task) = before.as_ref() {
                    if let Some(steps) = args.get_mut("subtasks") {
                        *steps = extend_checklist(&task.parsed_subtasks(), steps);
                    }
                }
                items.push(json!({"action":fn_name,"args":args,"before":before}));
                continue;
            }
            let (fn_result, _) =
                execute_tool(db, user_id, tz_offset_minutes, "list_tasks", &args, None).await;
            response_parts.push(json!({
                "functionResponse": {
                    "name": fn_name,
                    "response": fn_result
                }
            }));
        }

        if !items.is_empty() {
            return stage(db, user_id, tz_offset_minutes, items).await;
        }
        contents.push(json!({
            "role": "user",
            "parts": response_parts
        }));
    }

    Ok(MikuReply {
        reply_text: "Bạn thử mô tả cụ thể hơn nhé. Chưa có thay đổi nào được lưu.".into(),
        proposal: None,
        tasks_mutated,
    })
}

// Stage exactly what the user will see, including previously checked steps.
fn extend_checklist(existing: &[SubtaskItem], proposed: &Value) -> Value {
    let mut steps = existing
        .iter()
        .map(|s| format!("[{}] {}", if s.done { "x" } else { " " }, s.title))
        .collect::<Vec<_>>();
    let mut titles = existing
        .iter()
        .map(|s| s.title.to_lowercase())
        .collect::<std::collections::HashSet<_>>();
    for item in proposed
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        for step in parse_subtasks_input(item).0 {
            if steps.len() < 20 && titles.insert(step.title.to_lowercase()) {
                steps.push(format!("[ ] {}", step.title));
            }
        }
    }
    json!(steps)
}

async fn resolve_or_create_project_id(
    db: &D1Database,
    user_id: &str,
    project_name: Option<&str>,
    now_iso: &str,
) -> Option<String> {
    let name = project_name?.trim();
    if name.is_empty() {
        return None;
    }
    if let Ok(Some(existing)) = find_project_by_name(db, user_id, name).await {
        return Some(existing.id);
    }
    let id = crate::auth::crypto::random_uuid();
    create_project(db, &id, user_id, name, None, now_iso)
        .await
        .ok()
        .map(|p| p.id)
}

async fn execute_tool(
    db: &D1Database,
    user_id: &str,
    tz_offset_minutes: i32,
    name: &str,
    args: &Value,
    expected_version: Option<&str>,
) -> (Value, bool) {
    let now_iso = format_iso_utc(Utc::now());

    match name {
        "list_tasks" => {
            let status = args.get("status").and_then(|s| s.as_str());
            let limit = args.get("limit").and_then(|l| l.as_u64()).unwrap_or(25) as usize;
            let status_opt = match status {
                Some("active") => Some("active"),
                Some("complete") => Some("complete"),
                _ => None,
            };
            let scope = args["scope"].as_str().unwrap_or("all");
            if scope != "all" {
                let now = Utc::now();
                let start = |filter| {
                    crate::db::models::date_filter_start_iso(filter, now, tz_offset_minutes)
                        .unwrap_or_default()
                };
                use crate::db::models::DateFilter;
                let today = start(DateFilter::Today);
                let week = start(DateFilter::Week);
                let week_end = crate::db::models::date_filter_start_iso(
                    DateFilter::Week,
                    now + chrono::Duration::days(7),
                    tz_offset_minutes,
                )
                .unwrap();
                let tomorrow = crate::db::models::date_filter_start_iso(
                    DateFilter::Today,
                    now + chrono::Duration::days(1),
                    tz_offset_minutes,
                )
                .unwrap();
                let current = format_iso_utc(now);
                let Ok(tasks) = crate::db::tasks::list_tasks_since(db, user_id, None).await else {
                    return (json!({"ok":false}), false);
                };
                let selected: Vec<_> = tasks
                    .into_iter()
                    .filter(|t| {
                        if t.deleted_at.is_some() {
                            return false;
                        }
                        if scope == "review" {
                            return t
                                .completed_at
                                .as_ref()
                                .is_some_and(|c| c >= &today && c < &tomorrow);
                        }
                        if t.status != "active" {
                            return false;
                        }
                        if scope == "high" {
                            return t.priority == "high";
                        }
                        t.due_at.as_ref().is_some_and(|d| match scope {
                            "today" => d >= &today && d < &tomorrow,
                            "week" => d >= &week && d < &week_end,
                            "overdue" => d < &current,
                            _ => false,
                        })
                    })
                    .collect();
                return (
                    json!({"ok":true,"total":selected.len(),"tasks":selected.iter().take(50).collect::<Vec<_>>()}),
                    false,
                );
            }
            match list_tasks_for_ai(db, user_id, status_opt, limit).await {
                Ok(tasks) => (json!({ "ok": true, "tasks": tasks }), false),
                Err(e) => (json!({ "ok": false, "error": e.to_string() }), false),
            }
        }
        "create_task" => {
            let title = args
                .get("title")
                .and_then(|t| t.as_str())
                .map(str::trim)
                .unwrap_or("");
            if title.is_empty() {
                return (
                    json!({ "ok": false, "error": "Title cannot be empty" }),
                    false,
                );
            }
            let priority = args
                .get("priority")
                .and_then(|p| p.as_str())
                .map(Priority::from_str_lossy)
                .unwrap_or(Priority::Medium);
            let due_at = parse_due_at_to_utc(
                args.get("due_at").and_then(|d| d.as_str()),
                tz_offset_minutes,
            );
            let project_id = resolve_or_create_project_id(
                db,
                user_id,
                args.get("project_name").and_then(|p| p.as_str()),
                &now_iso,
            )
            .await;
            let raw_tags: Vec<String> = args
                .get("tags")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default();
            let (_, tags_json) = normalize_tags_list(&raw_tags);
            let notes = args
                .get("notes")
                .and_then(|v| v.as_str())
                .map(normalize_notes)
                .unwrap_or_default();
            let subtasks_raw = args
                .get("subtasks")
                .and_then(|v| serde_json::from_value::<Vec<String>>(v.clone()).ok())
                .unwrap_or_default()
                .join("\n");
            let (_, subtasks_json) = parse_subtasks_input(&subtasks_raw);
            let recurrence = args
                .get("recurrence")
                .and_then(|v| v.as_str())
                .map(Recurrence::from_str_lossy)
                .unwrap_or(Recurrence::None);
            let id = crate::auth::crypto::random_uuid();

            match create_task(
                db,
                &NewTaskInput {
                    id: &id,
                    user_id,
                    title,
                    priority,
                    due_at: due_at.as_deref(),
                    project_id: project_id.as_deref(),
                    tags_json: &tags_json,
                    notes: &notes,
                    subtasks_json: &subtasks_json,
                    recurrence,
                    now_iso: &now_iso,
                },
            )
            .await
            {
                Ok(task) => (json!({ "ok": true, "task": task }), true),
                Err(e) => (json!({ "ok": false, "error": e.to_string() }), false),
            }
        }
        "update_task" => {
            let task_id = args.get("task_id").and_then(|v| v.as_str()).unwrap_or("");
            if task_id.is_empty() {
                return (json!({ "ok": false, "error": "Invalid task_id" }), false);
            }
            let new_title = args.get("title").and_then(|v| v.as_str());
            let new_status = args.get("status").and_then(|v| v.as_str());
            let new_priority =
                Priority::from_optional(args.get("priority").and_then(|v| v.as_str()));
            let due_str = args.get("due_at").and_then(|v| v.as_str());
            let (update_due_at, new_due_at) = match due_str {
                Some("") => (true, None),
                Some(s) => (true, parse_due_at_to_utc(Some(s), tz_offset_minutes)),
                None => (false, None),
            };
            let proj_arg = args.get("project_name").and_then(|v| v.as_str());
            let (update_project_id, new_project_id) = match proj_arg {
                Some("") => (true, None),
                Some(name) => (
                    true,
                    resolve_or_create_project_id(db, user_id, Some(name), &now_iso).await,
                ),
                None => (false, None),
            };
            let new_tags_json = args
                .get("tags")
                .and_then(|v| serde_json::from_value::<Vec<String>>(v.clone()).ok())
                .map(|t| normalize_tags_list(&t).1);
            let new_notes = args.get("notes").and_then(|v| v.as_str());
            let new_subtasks_json = args
                .get("subtasks")
                .and_then(|v| serde_json::from_value::<Vec<String>>(v.clone()).ok())
                .map(|list| parse_subtasks_input(&list.join("\n")).1);
            let new_recurrence = args
                .get("recurrence")
                .and_then(|v| v.as_str())
                .map(Recurrence::from_str_lossy);

            match update_task(
                db,
                task_id,
                user_id,
                &UpdateTaskInput {
                    expected_version,
                    new_title,
                    new_status,
                    new_priority,
                    update_due_at,
                    new_due_at: new_due_at.as_deref(),
                    update_project_id,
                    new_project_id: new_project_id.as_deref(),
                    new_tags_json: new_tags_json.as_deref(),
                    new_notes,
                    new_subtasks_json: new_subtasks_json.as_deref(),
                    new_recurrence,
                    tz_offset_minutes,
                },
                &now_iso,
            )
            .await
            {
                Ok(Some(task)) => (json!({ "ok": true, "task": task }), true),
                Ok(None) => (json!({ "ok": false, "error": "Task not found" }), false),
                Err(e) => (json!({ "ok": false, "error": e.to_string() }), false),
            }
        }
        "delete_task" => {
            let task_id = args.get("task_id").and_then(|v| v.as_str()).unwrap_or("");
            if task_id.is_empty() {
                return (json!({ "ok": false, "error": "Invalid task_id" }), false);
            }
            match delete_checked(db, task_id, user_id, &now_iso, expected_version).await {
                Ok(Some(task)) => (json!({ "ok": true, "deleted_title": task.title }), true),
                Ok(None) => (json!({ "ok": false, "error": "Task not found" }), false),
                Err(e) => (json!({ "ok": false, "error": e.to_string() }), false),
            }
        }
        _ => (
            json!({ "ok": false, "error": format!("Unknown tool: {name}") }),
            false,
        ),
    }
}

/// Safely escapes HTML first, then converts `**bold**` spans into styled `<strong>` tags.
pub fn format_miku_html(raw: &str) -> String {
    let escaped = html_escape(raw);
    let mut out = String::with_capacity(escaped.len() + 32);
    let mut rest = escaped.as_str();

    while let Some(start) = rest.find("**") {
        out.push_str(&rest[..start]);
        let after_start = &rest[start + 2..];
        if let Some(end) = after_start.find("**") {
            let inner = &after_start[..end];
            if !inner.is_empty() && !inner.contains('\n') {
                out.push_str(r#"<strong class="font-bold text-indigo-600">"#);
                out.push_str(inner);
                out.push_str("</strong>");
            } else {
                out.push_str("**");
                out.push_str(inner);
                out.push_str("**");
            }
            rest = &after_start[end + 2..];
        } else {
            out.push_str("**");
            rest = after_start;
            break;
        }
    }
    out.push_str(rest);
    out
}

pub fn html_escape(input: &str) -> String {
    let mut escaped = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#x27;"),
            _ => escaped.push(ch),
        }
    }
    escaped
}

fn info(text: &str) -> MikuReply {
    MikuReply {
        reply_text: text.into(),
        tasks_mutated: false,
        proposal: None,
    }
}

async fn stage(db: &D1Database, user: &str, offset: i32, items: Vec<Value>) -> Result<MikuReply> {
    let id = crate::auth::crypto::random_uuid();
    let now = Utc::now().timestamp();
    let expires = now + 900;
    let payload = json!({"items":items,"offset":offset});
    db.prepare("DELETE FROM miku_proposals WHERE expires<=?1")
        .bind(&[JsValue::from_f64(now as f64)])?
        .run()
        .await?;
    db.prepare("INSERT INTO miku_proposals(id,user_id,expires,payload) VALUES(?1,?2,?3,?4)")
        .bind(&[
            JsValue::from_str(&id),
            JsValue::from_str(user),
            JsValue::from_f64(expires as f64),
            JsValue::from_str(&payload.to_string()),
        ])?
        .run()
        .await?;
    Ok(MikuReply {
        proposal: Some(json!({"id":id,"expires":expires,"items":items})),
        ..info("Bạn kiểm tra và chọn thay đổi muốn áp dụng nhé. Đề xuất có hiệu lực trong 15 phút.")
    })
}

#[derive(Deserialize)]
struct StoredProposal {
    payload: String,
}
#[derive(Deserialize)]
pub struct Approval {
    pub id: String,
    pub selected: Vec<usize>,
}

pub async fn confirm(db: &D1Database, user: &str, approval: Approval) -> Result<Option<MikuReply>> {
    // Atomically consume the proposal, including cancellation (an empty selection).
    let claim = db.prepare("DELETE FROM miku_proposals WHERE id = ?1 AND user_id = ?2 AND expires > ?3 RETURNING payload")
    .bind(&[
        JsValue::from_str(&approval.id),
        JsValue::from_str(user),
        JsValue::from_f64(Utc::now().timestamp() as f64),
    ])?;
    let Some(row) = claim.first::<StoredProposal>(None).await? else {
        return Ok(None);
    };
    if approval.selected.is_empty() {
        return Ok(Some(info("Đã hủy đề xuất.")));
    }
    let data: Value =
        serde_json::from_str(&row.payload).map_err(|e| worker::Error::RustError(e.to_string()))?;
    let offset = data["offset"].as_i64().unwrap_or_default() as i32;
    let mut done = 0;
    let mut skipped = Vec::new();
    for (i, item) in data["items"].as_array().into_iter().flatten().enumerate() {
        if !approval.selected.contains(&i) {
            continue;
        }
        let args = &item["args"];
        let expected = item["before"]["updated_at"].as_str();
        let name = item["action"].as_str().unwrap_or_default();
        let label = item["before"]["title"]
            .as_str()
            .or(args["title"].as_str())
            .unwrap_or("Việc mới");
        if name != "create_task" {
            let current =
                get_task_by_id(db, args["task_id"].as_str().unwrap_or_default(), user).await?;
            if current.as_ref().map(|t| t.updated_at.as_str()) != expected || expected.is_none() {
                skipped.push(label);
                continue;
            }
        }
        let (_, changed) = execute_tool(db, user, offset, name, args, expected).await;
        if changed {
            done += 1
        } else {
            skipped.push(label)
        }
    }
    let mut reply = info(&format!("Đã áp dụng {done} thay đổi."));
    reply.tasks_mutated = done > 0;
    if !skipped.is_empty() {
        reply.reply_text.push_str(&format!(
            " Bỏ qua {} vì dữ liệu đã đổi hoặc không thể lưu. Hãy yêu cầu đề xuất mới.",
            skipped.join(", ")
        ))
    }
    Ok(Some(reply))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breakdown_preserves_progress_and_deduplicates_steps() {
        let (old, _) = parse_subtasks_input("[x] Đọc đề\nViết dàn ý");
        let next = extend_checklist(&old, &json!(["Đọc đề", "[x] Soạn bài", " Soạn bài "]));
        assert_eq!(
            next,
            json!(["[x] Đọc đề", "[ ] Viết dàn ý", "[ ] Soạn bài"])
        );
        let (saved, _) = parse_subtasks_input(
            &serde_json::from_value::<Vec<String>>(next)
                .unwrap()
                .join("\n"),
        );
        assert!(saved[0].done);
        assert!(!saved[1].done && !saved[2].done);
    }

    #[test]
    fn escapes_xss_and_renders_bold() {
        let input = r#"Bạn ơi: **Học <script>alert(1)</script> Rust** nhé!"#;
        let html = format_miku_html(input);
        assert!(!html.contains("<script>"));
        assert!(html.contains(
            r#"<strong class="font-bold text-indigo-600">Học &lt;script&gt;alert(1)&lt;/script&gt; Rust</strong>"#
        ));
    }

    #[test]
    fn keeps_unmatched_double_asterisks_safe() {
        let input = "Giá trị **chưa đóng";
        assert_eq!(format_miku_html(input), "Giá trị **chưa đóng");
    }
}
