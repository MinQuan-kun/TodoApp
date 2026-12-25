use chrono::Utc;
use worker::{Env, Request};

use crate::auth::token::{extract_cookie, verify_session_token};
use crate::config::{session_secret, SESSION_COOKIE_NAME};
use crate::db::models::AuthUser;

pub fn extract_bearer_token(auth_header: Option<&str>) -> Option<&str> {
    let raw = auth_header?.trim();
    let (scheme, token) = raw.split_once(' ')?;
    if scheme.eq_ignore_ascii_case("bearer") {
        let trimmed = token.trim();
        if !trimmed.is_empty() {
            return Some(trimmed);
        }
    }
    None
}

pub fn authenticate_request(req: &Request, env: &Env) -> Option<AuthUser> {
    let auth_header = req.headers().get("Authorization").ok().flatten();
    let cookie_header = req.headers().get("Cookie").ok().flatten();

    let token = extract_bearer_token(auth_header.as_deref())
        .map(ToString::to_string)
        .or_else(|| extract_cookie(cookie_header.as_deref(), SESSION_COOKIE_NAME))?;

    let secret = session_secret(env).ok()?;
    let now_secs = Utc::now().timestamp();
    let claims = verify_session_token(&token, secret.as_bytes(), now_secs)?;

    Some(AuthUser {
        id: claims.sub,
        username: claims.username,
        email: claims.email,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_bearer_token_case_insensitively() {
        assert_eq!(
            extract_bearer_token(Some("Bearer abc.def")),
            Some("abc.def")
        );
        assert_eq!(
            extract_bearer_token(Some("bearer   xyz.123  ")),
            Some("xyz.123")
        );
        assert_eq!(extract_bearer_token(Some("Basic abc")), None);
        assert_eq!(extract_bearer_token(Some("Bearer ")), None);
    }
}
