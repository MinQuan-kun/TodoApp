use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use worker::{
    wasm_bindgen::JsValue, D1Database, Fetch, Headers, Method, Request, RequestInit, Result,
};

use crate::db::models::format_iso_utc;
use crate::db::tasks::{create_task, delete_task, list_tasks_for_ai, update_task};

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
                format!("{}. {} **{}** (id: `{}`)", i + 1, icon, t.title, t.id)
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
         3. Quản lý công việc: dùng các tool `list_tasks`, `create_task`, `set_task_status`, `rename_task`, `delete_task` khi người dùng yêu cầu xem/thêm/sửa/xoá/hoàn thành task. Nếu chưa chắc `task_id`, gọi `list_tasks` trước. Chỉ xác nhận sau khi tool trả `ok: true`.\n\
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
        // Ensure conversation starts with a user turn as required by Gemini API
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
                            "enum": ["all", "active", "complete"],
                            "description": "Lọc theo trạng thái công việc"
                        },
                        "limit": {
                            "type": "INTEGER",
                            "description": "Số lượng tối đa (1-50, mặc định 25)"
                        }
                    }
                }
            },
            {
                "name": "create_task",
                "description": "Tạo một công việc (todo) mới cho người dùng.",
                "parameters": {
                    "type": "OBJECT",
                    "properties": {
                        "title": {
                            "type": "STRING",
                            "description": "Nội dung công việc cần làm"
                        }
                    },
                    "required": ["title"]
                }
            },
            {
                "name": "set_task_status",
                "description": "Đánh dấu công việc đã hoàn thành (complete) hoặc đang làm (active).",
                "parameters": {
                    "type": "OBJECT",
                    "properties": {
                        "task_id": { "type": "STRING" },
                        "status": {
                            "type": "STRING",
                            "enum": ["active", "complete"]
                        }
                    },
                    "required": ["task_id", "status"]
                }
            },
            {
                "name": "rename_task",
                "description": "Đổi tên/nội dung của một công việc.",
                "parameters": {
                    "type": "OBJECT",
                    "properties": {
                        "task_id": { "type": "STRING" },
                        "title": { "type": "STRING" }
                    },
                    "required": ["task_id", "title"]
                }
            },
            {
                "name": "delete_task",
                "description": "Xoá hẳn một công việc theo task_id.",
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

    let mut tasks_mutated = false;

    for _step in 0..5 {
        let body = json!({
            "systemInstruction": {
                "parts": [{ "text": system_prompt }]
            },
            "contents": contents,
            "tools": tools,
            "generationConfig": {
                "temperature": 0.5,
                "maxOutputTokens": 260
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
            });
        }

        // Preserve exact model content (including any thoughtSignature on Gemini 2.5+)
        contents.push(candidate_content);

        let mut response_parts: Vec<Value> = Vec::new();
        for (fn_name, args) in function_calls {
            let (fn_result, did_mutate) = execute_tool(db, user_id, &fn_name, &args).await;
            if did_mutate {
                tasks_mutated = true;
            }
            response_parts.push(json!({
                "functionResponse": {
                    "name": fn_name,
                    "response": fn_result
                }
            }));
        }

        contents.push(json!({
            "role": "user",
            "parts": response_parts
        }));
    }

    Ok(MikuReply {
        reply_text: "Miku đã xử lý xong các thao tác cho bạn rồi nha! 🎵✅".to_string(),
        tasks_mutated,
    })
}

async fn execute_tool(db: &D1Database, user_id: &str, name: &str, args: &Value) -> (Value, bool) {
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
            let id = crate::auth::crypto::random_uuid();
            match create_task(db, &id, user_id, title, &now_iso).await {
                Ok(task) => (json!({ "ok": true, "task": task }), true),
                Err(e) => (json!({ "ok": false, "error": e.to_string() }), false),
            }
        }
        "set_task_status" => {
            let task_id = args.get("task_id").and_then(|v| v.as_str()).unwrap_or("");
            let status = args.get("status").and_then(|v| v.as_str()).unwrap_or("");
            if task_id.is_empty() || (status != "active" && status != "complete") {
                return (
                    json!({ "ok": false, "error": "Invalid task_id or status" }),
                    false,
                );
            }
            match update_task(db, task_id, user_id, None, Some(status), &now_iso).await {
                Ok(Some(task)) => (json!({ "ok": true, "task": task }), true),
                Ok(None) => (json!({ "ok": false, "error": "Task not found" }), false),
                Err(e) => (json!({ "ok": false, "error": e.to_string() }), false),
            }
        }
        "rename_task" => {
            let task_id = args.get("task_id").and_then(|v| v.as_str()).unwrap_or("");
            let title = args
                .get("title")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .unwrap_or("");
            if task_id.is_empty() || title.is_empty() {
                return (
                    json!({ "ok": false, "error": "Invalid task_id or empty title" }),
                    false,
                );
            }
            match update_task(db, task_id, user_id, Some(title), None, &now_iso).await {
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
            match delete_task(db, task_id, user_id).await {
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

#[cfg(test)]
mod tests {
    use super::*;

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
