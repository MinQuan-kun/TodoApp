use worker::{Env, Request};

pub const SESSION_COOKIE_NAME: &str = "todo_session";
pub const TZ_COOKIE_NAME: &str = "tz_offset";
pub const SESSION_TTL_SECS: i64 = 30 * 24 * 60 * 60; // 30 days

pub fn session_secret(env: &Env) -> worker::Result<String> {
    if let Ok(secret) = env.secret("SESSION_SECRET") {
        return Ok(secret.to_string());
    }
    if let Ok(secret) = env.secret("JWT_SECRET") {
        return Ok(secret.to_string());
    }
    if let Ok(var) = env.var("SESSION_SECRET") {
        return Ok(var.to_string());
    }
    Err(worker::Error::RustError(
        "Missing SESSION_SECRET secret in Worker environment".into(),
    ))
}

pub fn gemini_api_key(env: &Env) -> worker::Result<String> {
    if let Ok(secret) = env.secret("GEMINI_API_KEY") {
        return Ok(secret.to_string());
    }
    if let Ok(var) = env.var("GEMINI_API_KEY") {
        return Ok(var.to_string());
    }
    Err(worker::Error::RustError(
        "Missing GEMINI_API_KEY secret in Worker environment".into(),
    ))
}

pub fn gemini_model(env: &Env) -> String {
    env.var("GEMINI_MODEL")
        .map(|v| v.to_string())
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "gemini-3.5-flash-lite".to_string())
}

pub fn is_https_request(req: &Request) -> bool {
    if let Ok(Some(proto)) = req.headers().get("x-forwarded-proto") {
        if proto.eq_ignore_ascii_case("https") {
            return true;
        }
    }
    req.url()
        .map(|u| u.scheme().eq_ignore_ascii_case("https"))
        .unwrap_or(false)
}
