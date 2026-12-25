use serde::Deserialize;
use worker::{console_error, Request, Response, Result, RouteContext};

use crate::ai::gemini::{
    format_miku_html, resolve_gemini_key, run_miku_chat, ClientChatTurn, MikuChatContext,
};
use crate::auth::middleware::authenticate_request;
use crate::auth::token::parse_tz_offset;
use crate::config::gemini_model;
use crate::handlers::{build_hx_trigger, html_response, parse_form_body, redirect_or_htmx_login};
use crate::views::ChatMessageTemplate;

#[derive(Deserialize)]
struct ChatForm {
    message: String,
    history: Option<String>,
}

pub async fn post_chat(mut req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let Some(user) = authenticate_request(&req, &ctx.env) else {
        return redirect_or_htmx_login(&req);
    };

    let cookie = req.headers().get("Cookie").ok().flatten();
    let tz_offset = parse_tz_offset(cookie.as_deref());
    let resolved_key = resolve_gemini_key(&req, &ctx.env);
    let form: ChatForm = parse_form_body(&mut req).await?;
    let message = form.message.trim();

    if message.is_empty() {
        return html_response(
            &ChatMessageTemplate {
                reply_html: "Bạn muốn hỏi gì nè? 😿".to_string(),
            },
            200,
        );
    }

    if message.chars().count() > 500 {
        return html_response(
            &ChatMessageTemplate {
                reply_html: format_miku_html(
                    "Tin nhắn dài quá rồi (tối đa **500 ký tự** thôi nha để tiết kiệm năng lượng cho Miku)! 📝✨",
                ),
            },
            200,
        );
    }

    let resolved = match resolved_key {
        Ok(k) => k,
        Err(msg) => {
            return html_response(
                &ChatMessageTemplate {
                    reply_html: format_miku_html(msg),
                },
                200,
            );
        }
    };

    let history: Vec<ClientChatTurn> = form
        .history
        .as_deref()
        .and_then(|raw| serde_json::from_str(raw).ok())
        .unwrap_or_default();

    let model = gemini_model(&ctx.env);
    let db = ctx.d1("DB")?;
    let chat_ctx = MikuChatContext {
        user_id: &user.id,
        username: &user.username,
        api_key: resolved.as_str(),
        model: &model,
        tz_offset_minutes: tz_offset,
    };

    match run_miku_chat(&db, &chat_ctx, message, &history).await {
        Ok(miku_reply) => {
            let mut reply_html = format_miku_html(&miku_reply.reply_text);
            if let Some(proposal) = miku_reply.proposal {
                reply_html.push_str(&format!(
                    r#"<div data-proposal="{}"></div>"#,
                    crate::ai::gemini::html_escape(&proposal.to_string())
                ));
            }
            let mut resp = html_response(&ChatMessageTemplate { reply_html }, 200)?;
            if miku_reply.tasks_mutated {
                resp.headers_mut().set(
                    "HX-Trigger",
                    &build_hx_trigger(
                        Some(("Miku đã cập nhật danh sách công việc!", "info")),
                        true,
                    ),
                )?;
            }
            Ok(resp)
        }
        Err(err) => {
            console_error!("Gemini chat error: {err}");
            let msg = if resolved.is_custom() && err.to_string().contains("Gemini API HTTP 40") {
                "Gemini Token cá nhân của bạn không hợp lệ hoặc hết hạn mức. Kiểm tra lại key nhé! 🔑😿"
            } else {
                "Miku bị lỗi khi kết nối tới Gemini rồi... 🎤😿"
            };
            html_response(
                &ChatMessageTemplate {
                    reply_html: format_miku_html(msg),
                },
                200,
            )
        }
    }
}
