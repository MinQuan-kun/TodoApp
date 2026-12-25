use chrono::Utc;
use worker::{Env, Request};

use crate::auth::token::{extract_cookie, verify_session_token};
use crate::config::{session_secret, SESSION_COOKIE_NAME};
use crate::db::models::AuthUser;

pub fn authenticate_request(req: &Request, env: &Env) -> Option<AuthUser> {
    let cookie_header = req.headers().get("Cookie").ok().flatten();
    let token = extract_cookie(cookie_header.as_deref(), SESSION_COOKIE_NAME)?;
    let secret = session_secret(env).ok()?;
    let now_secs = Utc::now().timestamp();
    let claims = verify_session_token(&token, secret.as_bytes(), now_secs)?;

    Some(AuthUser {
        id: claims.sub,
        username: claims.username,
        email: claims.email,
    })
}
