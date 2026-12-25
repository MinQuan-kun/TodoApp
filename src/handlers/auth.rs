use chrono::Utc;
use serde::Deserialize;
use worker::{Request, Response, Result, RouteContext};

use crate::auth::crypto::{
    generate_recovery_code, hash_password, normalize_recovery_code, random_uuid, verify_password,
};
use crate::auth::middleware::authenticate_request;
use crate::auth::token::{
    build_clear_session_cookie, build_session_cookie, sign_session_token, SessionClaims,
};
use crate::config::{is_https_request, session_secret, SESSION_TTL_SECS};
use crate::db::models::format_iso_utc;
use crate::db::users::{
    create_user, exists_by_email_or_username, find_user_by_email, find_user_by_id,
    reset_user_password_and_recovery, update_user_password, update_user_recovery_hash,
};
use crate::handlers::{html_response, html_response_with_cookie, parse_form_body, redirect_to};
use crate::views::{
    AccountTemplate, ForgotPasswordTemplate, LoginTemplate, RecoveryCodeTemplate, RegisterTemplate,
};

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

#[derive(Deserialize)]
struct ForgotPasswordForm {
    email: String,
    recovery_code: String,
    new_password: String,
}

#[derive(Deserialize)]
struct ChangePasswordForm {
    current_password: String,
    new_password: String,
}

#[derive(Deserialize)]
struct RegenerateRecoveryForm {
    current_password: String,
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
            notice: None,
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
                    notice: None,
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
                notice: None,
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
                notice: None,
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
    let recovery_code = generate_recovery_code()?;
    let recovery_hash = hash_password(&normalize_recovery_code(&recovery_code)).await?;
    let user_id = random_uuid();
    let now_iso = format_iso_utc(Utc::now());
    let user = create_user(
        &db,
        &user_id,
        &username,
        &email,
        &password_hash,
        &recovery_hash,
        &now_iso,
    )
    .await?;

    let secret = session_secret(&ctx.env)?;
    let now_secs = Utc::now().timestamp();
    let claims = SessionClaims {
        sub: user.id,
        username: user.username.clone(),
        email: user.email,
        exp: now_secs + SESSION_TTL_SECS,
    };

    let token = sign_session_token(&claims, secret.as_bytes())
        .map_err(|e| worker::Error::RustError(e.to_string()))?;
    let cookie = build_session_cookie(&token, is_https_request(&req), SESSION_TTL_SECS);
    html_response_with_cookie(
        &RecoveryCodeTemplate {
            show_bot: false,
            username: user.username,
            recovery_code,
        },
        200,
        Some(&cookie),
    )
}

pub async fn get_forgot_password(req: Request, ctx: RouteContext<()>) -> Result<Response> {
    if authenticate_request(&req, &ctx.env).is_some() {
        return redirect_to("/account", None);
    }
    html_response(
        &ForgotPasswordTemplate {
            show_bot: false,
            email: String::new(),
            error: None,
            new_recovery_code: None,
        },
        200,
    )
}

pub async fn post_forgot_password(mut req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let form: ForgotPasswordForm = match parse_form_body(&mut req).await {
        Ok(f) => f,
        Err(_) => {
            return html_response(
                &ForgotPasswordTemplate {
                    show_bot: false,
                    email: String::new(),
                    error: Some("Dữ liệu khôi phục không hợp lệ.".into()),
                    new_recovery_code: None,
                },
                400,
            );
        }
    };

    let email = form.email.trim().to_string();
    let normalized_code = normalize_recovery_code(&form.recovery_code);
    if email.is_empty() || normalized_code.is_empty() {
        return html_response(
            &ForgotPasswordTemplate {
                show_bot: false,
                email,
                error: Some("Vui lòng nhập Email và Mã khôi phục.".into()),
                new_recovery_code: None,
            },
            400,
        );
    }
    if form.new_password.chars().count() < 6 {
        return html_response(
            &ForgotPasswordTemplate {
                show_bot: false,
                email,
                error: Some("Mật khẩu mới phải có ít nhất 6 ký tự.".into()),
                new_recovery_code: None,
            },
            400,
        );
    }

    let db = ctx.d1("DB")?;
    let user_opt = find_user_by_email(&db, &email).await?;
    let valid = match user_opt.as_ref().and_then(|u| u.recovery_hash.as_deref()) {
        Some(rhash) => verify_password(&normalized_code, rhash)
            .await
            .unwrap_or(false),
        None => false,
    };

    let Some(user) = user_opt.filter(|_| valid) else {
        return html_response(
            &ForgotPasswordTemplate {
                show_bot: false,
                email,
                error: Some(
                    "Email hoặc Mã khôi phục không đúng (hoặc tài khoản chưa tạo mã).".into(),
                ),
                new_recovery_code: None,
            },
            401,
        );
    };

    let new_pw_hash = hash_password(&form.new_password).await?;
    let next_recovery_code = generate_recovery_code()?;
    let next_recovery_hash = hash_password(&normalize_recovery_code(&next_recovery_code)).await?;
    reset_user_password_and_recovery(&db, &user.id, &new_pw_hash, &next_recovery_hash).await?;

    html_response(
        &ForgotPasswordTemplate {
            show_bot: false,
            email,
            error: None,
            new_recovery_code: Some(next_recovery_code),
        },
        200,
    )
}

pub async fn get_account(req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let Some(auth) = authenticate_request(&req, &ctx.env) else {
        return redirect_to("/login", None);
    };
    let db = ctx.d1("DB")?;
    let has_recovery = find_user_by_id(&db, &auth.id)
        .await?
        .and_then(|u| u.recovery_hash)
        .is_some();

    html_response(
        &AccountTemplate {
            show_bot: false,
            username: auth.username,
            email: auth.email,
            has_recovery,
            error: None,
            notice: None,
            new_recovery_code: None,
        },
        200,
    )
}

pub async fn post_change_password(mut req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let Some(auth) = authenticate_request(&req, &ctx.env) else {
        return redirect_to("/login", None);
    };
    let db = ctx.d1("DB")?;
    let user = find_user_by_id(&db, &auth.id).await?;
    let has_recovery = user
        .as_ref()
        .and_then(|u| u.recovery_hash.as_ref())
        .is_some();

    let form: ChangePasswordForm = parse_form_body(&mut req).await?;
    if form.new_password.chars().count() < 6 {
        return html_response(
            &AccountTemplate {
                show_bot: false,
                username: auth.username,
                email: auth.email,
                has_recovery,
                error: Some("Mật khẩu mới phải có ít nhất 6 ký tự.".into()),
                notice: None,
                new_recovery_code: None,
            },
            400,
        );
    }

    let valid = match &user {
        Some(u) => verify_password(&form.current_password, &u.password_hash)
            .await
            .unwrap_or(false),
        None => false,
    };
    if !valid {
        return html_response(
            &AccountTemplate {
                show_bot: false,
                username: auth.username,
                email: auth.email,
                has_recovery,
                error: Some("Mật khẩu hiện tại không đúng.".into()),
                notice: None,
                new_recovery_code: None,
            },
            401,
        );
    }

    let new_hash = hash_password(&form.new_password).await?;
    update_user_password(&db, &auth.id, &new_hash).await?;

    html_response(
        &AccountTemplate {
            show_bot: false,
            username: auth.username,
            email: auth.email,
            has_recovery,
            error: None,
            notice: Some("Đã đổi mật khẩu thành công!".into()),
            new_recovery_code: None,
        },
        200,
    )
}

pub async fn post_regenerate_recovery(mut req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let Some(auth) = authenticate_request(&req, &ctx.env) else {
        return redirect_to("/login", None);
    };
    let db = ctx.d1("DB")?;
    let user = find_user_by_id(&db, &auth.id).await?;
    let has_recovery = user
        .as_ref()
        .and_then(|u| u.recovery_hash.as_ref())
        .is_some();

    let form: RegenerateRecoveryForm = parse_form_body(&mut req).await?;
    let valid = match &user {
        Some(u) => verify_password(&form.current_password, &u.password_hash)
            .await
            .unwrap_or(false),
        None => false,
    };
    if !valid {
        return html_response(
            &AccountTemplate {
                show_bot: false,
                username: auth.username,
                email: auth.email,
                has_recovery,
                error: Some("Mật khẩu hiện tại không đúng.".into()),
                notice: None,
                new_recovery_code: None,
            },
            401,
        );
    }

    let code = generate_recovery_code()?;
    let hash = hash_password(&normalize_recovery_code(&code)).await?;
    update_user_recovery_hash(&db, &auth.id, &hash).await?;

    html_response(
        &AccountTemplate {
            show_bot: false,
            username: auth.username,
            email: auth.email,
            has_recovery: true,
            error: None,
            notice: Some("Đã tạo Mã khôi phục mới (mã cũ không còn hiệu lực).".into()),
            new_recovery_code: Some(code),
        },
        200,
    )
}

pub async fn post_logout(req: Request, _ctx: RouteContext<()>) -> Result<Response> {
    let clear_cookie = build_clear_session_cookie(is_https_request(&req));
    redirect_to("/login", Some(&clear_cookie))
}
