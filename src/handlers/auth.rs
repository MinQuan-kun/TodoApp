use chrono::Utc;
use serde::Deserialize;
use worker::{Request, Response, Result, RouteContext};

use crate::auth::crypto::{hash_password, random_uuid, verify_password};
use crate::auth::middleware::authenticate_request;
use crate::auth::token::{
    build_clear_session_cookie, build_session_cookie, sign_session_token, SessionClaims,
};
use crate::config::{is_https_request, session_secret, SESSION_TTL_SECS};
use crate::db::models::format_iso_utc;
use crate::db::users::{create_user, exists_by_email_or_username, find_user_by_email};
use crate::handlers::{html_response, parse_form_body, redirect_to};
use crate::views::{LoginTemplate, RegisterTemplate};

#[derive(Deserialize)]
struct LoginForm {
    email: String,
    password: String,
}

#[derive(Deserialize)]
struct RegisterForm {
    username: String,
    email: String,
    password: String,
}

pub async fn get_login(req: Request, ctx: RouteContext<()>) -> Result<Response> {
    if authenticate_request(&req, &ctx.env).is_some() {
        return redirect_to("/", None);
    }

    html_response(
        &LoginTemplate {
            show_bot: false,
            email: String::new(),
            error: None,
        },
        200,
    )
}

pub async fn post_login(mut req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let form: LoginForm = match parse_form_body(&mut req).await {
        Ok(f) => f,
        Err(_) => {
            return html_response(
                &LoginTemplate {
                    show_bot: false,
                    email: String::new(),
                    error: Some("Dữ liệu đăng nhập không hợp lệ.".into()),
                },
                400,
            );
        }
    };

    let email = form.email.trim().to_string();
    let password = form.password;
    if email.is_empty() || password.is_empty() {
        return html_response(
            &LoginTemplate {
                show_bot: false,
                email,
                error: Some("Vui lòng nhập đầy đủ Email và Mật khẩu.".into()),
            },
            400,
        );
    }

    let db = ctx.d1("DB")?;
    let user = find_user_by_email(&db, &email).await?;
    let valid = match &user {
        Some(u) => verify_password(&password, &u.password_hash)
            .await
            .unwrap_or(false),
        None => false,
    };

    let Some(user) = user.filter(|_| valid) else {
        return html_response(
            &LoginTemplate {
                show_bot: false,
                email,
                error: Some("Email hoặc mật khẩu không hợp lệ.".into()),
            },
            401,
        );
    };

    let secret = session_secret(&ctx.env)?;
    let now_secs = Utc::now().timestamp();
    let claims = SessionClaims {
        sub: user.id,
        username: user.username,
        email: user.email,
        exp: now_secs + SESSION_TTL_SECS,
    };

    let token = sign_session_token(&claims, secret.as_bytes())
        .map_err(|e| worker::Error::RustError(e.to_string()))?;
    let cookie = build_session_cookie(&token, is_https_request(&req), SESSION_TTL_SECS);
    redirect_to("/", Some(&cookie))
}

pub async fn get_register(req: Request, ctx: RouteContext<()>) -> Result<Response> {
    if authenticate_request(&req, &ctx.env).is_some() {
        return redirect_to("/", None);
    }

    html_response(
        &RegisterTemplate {
            show_bot: false,
            username: String::new(),
            email: String::new(),
            error: None,
        },
        200,
    )
}

pub async fn post_register(mut req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let form: RegisterForm = match parse_form_body(&mut req).await {
        Ok(f) => f,
        Err(_) => {
            return html_response(
                &RegisterTemplate {
                    show_bot: false,
                    username: String::new(),
                    email: String::new(),
                    error: Some("Dữ liệu đăng ký không hợp lệ.".into()),
                },
                400,
            );
        }
    };

    let username = form.username.trim().to_string();
    let email = form.email.trim().to_string();
    let password = form.password;

    if username.is_empty() || email.is_empty() || password.is_empty() {
        return html_response(
            &RegisterTemplate {
                show_bot: false,
                username,
                email,
                error: Some("Vui lòng nhập đầy đủ thông tin.".into()),
            },
            400,
        );
    }

    if password.chars().count() < 6 {
        return html_response(
            &RegisterTemplate {
                show_bot: false,
                username,
                email,
                error: Some("Mật khẩu phải có ít nhất 6 ký tự.".into()),
            },
            400,
        );
    }

    let db = ctx.d1("DB")?;
    if exists_by_email_or_username(&db, &email, &username).await? {
        return html_response(
            &RegisterTemplate {
                show_bot: false,
                username,
                email,
                error: Some("Email hoặc Tên người dùng đã tồn tại.".into()),
            },
            400,
        );
    }

    let password_hash = hash_password(&password).await?;
    let user_id = random_uuid();
    let now_iso = format_iso_utc(Utc::now());
    let user = create_user(&db, &user_id, &username, &email, &password_hash, &now_iso).await?;

    let secret = session_secret(&ctx.env)?;
    let now_secs = Utc::now().timestamp();
    let claims = SessionClaims {
        sub: user.id,
        username: user.username,
        email: user.email,
        exp: now_secs + SESSION_TTL_SECS,
    };

    let token = sign_session_token(&claims, secret.as_bytes())
        .map_err(|e| worker::Error::RustError(e.to_string()))?;
    let cookie = build_session_cookie(&token, is_https_request(&req), SESSION_TTL_SECS);
    redirect_to("/", Some(&cookie))
}

pub async fn post_logout(req: Request, _ctx: RouteContext<()>) -> Result<Response> {
    let clear_cookie = build_clear_session_cookie(is_https_request(&req));
    redirect_to("/login", Some(&clear_cookie))
}
