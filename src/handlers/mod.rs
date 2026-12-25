pub mod api;
pub mod auth;
pub mod chat;
pub mod tasks;

use askama::Template;
use serde::de::DeserializeOwned;
use serde_json::{json, Map, Value};
use worker::{Headers, Request, Response, ResponseBuilder, Result};

pub fn apply_security_headers(mut resp: Response) -> Result<Response> {
    let headers = resp.headers_mut();
    headers.set("X-Content-Type-Options", "nosniff")?;
    headers.set("X-Frame-Options", "DENY")?;
    headers.set("Referrer-Policy", "strict-origin-when-cross-origin")?;
    headers.set(
        "Permissions-Policy",
        "camera=(), microphone=(), geolocation=()",
    )?;
    Ok(resp)
}

pub fn static_response(
    body: &'static [u8],
    content_type: &str,
    max_age_secs: u32,
) -> Result<Response> {
    let headers = Headers::new();
    headers.set("Content-Type", content_type)?;
    headers.set("Cache-Control", &format!("public, max-age={max_age_secs}"))?;
    Ok(ResponseBuilder::new()
        .with_status(200)
        .with_headers(headers)
        .fixed(body.to_vec()))
}

pub fn html_response<T: Template>(tpl: &T, status: u16) -> Result<Response> {
    html_response_with_cookie(tpl, status, None)
}

pub fn html_response_with_cookie<T: Template>(
    tpl: &T,
    status: u16,
    set_cookie: Option<&str>,
) -> Result<Response> {
    let body = tpl
        .render()
        .map_err(|e| worker::Error::RustError(format!("Template render error: {e}")))?;
    let headers = Headers::new();
    headers.set("Content-Type", "text/html; charset=utf-8")?;
    headers.set("Cache-Control", "no-store")?;
    if let Some(cookie) = set_cookie {
        headers.append("Set-Cookie", cookie)?;
    }
    Ok(ResponseBuilder::new()
        .with_status(status)
        .with_headers(headers)
        .fixed(body.into_bytes()))
}

pub fn redirect_to(path: &str, set_cookie: Option<&str>) -> Result<Response> {
    let headers = Headers::new();
    headers.set("Location", path)?;
    headers.set("Cache-Control", "no-store")?;
    if let Some(cookie) = set_cookie {
        headers.append("Set-Cookie", cookie)?;
    }
    Ok(ResponseBuilder::new()
        .with_status(302)
        .with_headers(headers)
        .empty())
}

pub fn redirect_or_htmx_login(req: &Request) -> Result<Response> {
    let is_htmx = req
        .headers()
        .get("HX-Request")
        .ok()
        .flatten()
        .map(|v| v == "true")
        .unwrap_or(false);

    if is_htmx {
        let headers = Headers::new();
        headers.set("HX-Redirect", "/login")?;
        Ok(ResponseBuilder::new()
            .with_status(401)
            .with_headers(headers)
            .empty())
    } else {
        redirect_to("/login", None)
    }
}

pub async fn parse_form_body<T: DeserializeOwned>(req: &mut Request) -> Result<T> {
    let raw = req.text().await?;
    serde_urlencoded::from_str(&raw)
        .map_err(|e| worker::Error::RustError(format!("Invalid form body: {e}")))
}

pub fn build_hx_trigger(toast: Option<(&str, &str)>, tasks_changed: bool) -> String {
    let mut map = Map::new();
    if tasks_changed {
        map.insert("tasksChanged".to_string(), Value::Bool(true));
    }
    if let Some((message, kind)) = toast {
        map.insert(
            "showToast".to_string(),
            json!({
                "message": message,
                "type": kind,
            }),
        );
    }
    escape_non_ascii_json(&Value::Object(map).to_string())
}

/// Escapes non-ASCII characters as `\uXXXX` so `HX-Trigger` stays strictly HTTP-header ASCII safe.
fn escape_non_ascii_json(json: &str) -> String {
    let mut out = String::with_capacity(json.len());
    for ch in json.chars() {
        if ch.is_ascii() {
            out.push(ch);
        } else {
            let mut buf = [0u16; 2];
            for unit in ch.encode_utf16(&mut buf) {
                use std::fmt::Write;
                let _ = write!(out, "\\u{unit:04x}");
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hx_trigger_header_is_pure_ascii_and_valid_json() {
        let raw = build_hx_trigger(Some(("Nhiệm vụ đã xoá.", "success")), true);
        assert!(raw.is_ascii());
        let parsed: Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(parsed["tasksChanged"], Value::Bool(true));
        assert_eq!(parsed["showToast"]["message"], "Nhiệm vụ đã xoá.");
    }
}
