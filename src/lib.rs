pub mod ai;
pub mod auth;
pub mod config;
pub mod db;
pub mod handlers;
pub mod views;

use worker::{console_error, event, Env, Request, Response, Result, RouteContext, Router};

use crate::auth::middleware::authenticate_request;
use crate::handlers::html_response;
use crate::views::NotFoundTemplate;

fn robots_txt(_req: Request, _ctx: RouteContext<()>) -> Result<Response> {
    handlers::static_response(
        b"User-agent: *\nAllow: /\nSitemap: https://todoapp-rust.minquan-kun.workers.dev/sitemap.xml\n",
        "text/plain; charset=utf-8",
        3600,
    )
}

fn sitemap_xml(_req: Request, _ctx: RouteContext<()>) -> Result<Response> {
    handlers::static_response(
        br#"<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
  <url><loc>https://todoapp-rust.minquan-kun.workers.dev/</loc></url>
  <url><loc>https://todoapp-rust.minquan-kun.workers.dev/login</loc></url>
  <url><loc>https://todoapp-rust.minquan-kun.workers.dev/register</loc></url>
</urlset>
"#,
        "application/xml; charset=utf-8",
        3600,
    )
}

fn google_verification(_req: Request, _ctx: RouteContext<()>) -> Result<Response> {
    handlers::static_response(
        b"google-site-verification: googlef9b00d38264b4b16.html",
        "text/html; charset=utf-8",
        3600,
    )
}

#[event(fetch)]
async fn fetch(req: Request, env: Env, _ctx: worker::Context) -> Result<Response> {
    let router = Router::new();

    let res = router
        // Web SSR + HTMX routes (HEAD supported for crawler validation)
        .get_async("/", handlers::tasks::get_home)
        .head_async("/", handlers::tasks::get_home)
        .get_async("/login", handlers::auth::get_login)
        .head_async("/login", handlers::auth::get_login)
        .post_async("/login", handlers::auth::post_login)
        .get_async("/register", handlers::auth::get_register)
        .head_async("/register", handlers::auth::get_register)
        .post_async("/register", handlers::auth::post_register)
        .get_async("/forgot-password", handlers::auth::get_forgot_password)
        .head_async("/forgot-password", handlers::auth::get_forgot_password)
        .post_async("/forgot-password", handlers::auth::post_forgot_password)
        .get_async("/account", handlers::auth::get_account)
        .post_async("/account/password", handlers::auth::post_change_password)
        .post_async(
            "/account/recovery",
            handlers::auth::post_regenerate_recovery,
        )
        .post_async("/logout", handlers::auth::post_logout)
        .get_async("/tasks/partial", handlers::tasks::get_tasks_partial)
        .post_async("/tasks", handlers::tasks::post_create_task)
        .put_async("/tasks/:id/toggle", handlers::tasks::put_toggle_task)
        .put_async(
            "/tasks/:id/subtasks/:sid/toggle",
            handlers::tasks::put_toggle_subtask,
        )
        .put_async("/tasks/:id", handlers::tasks::put_update_task)
        .delete_async("/tasks/:id", handlers::tasks::delete_task_handler)
        .post_async("/projects", handlers::tasks::post_create_project)
        .delete_async("/projects/:id", handlers::tasks::delete_project_handler)
        .post_async("/chat", handlers::chat::post_chat)
        // JSON REST & Sync API for Desktop (Bearer JWT)
        .options("/api/*rest", handlers::api::api_preflight)
        .post_async("/api/auth/register", handlers::api::api_register)
        .post_async("/api/auth/login", handlers::api::api_login)
        .post_async(
            "/api/auth/reset-password",
            handlers::api::api_reset_password,
        )
        .post_async(
            "/api/auth/change-password",
            handlers::api::api_change_password,
        )
        .post_async(
            "/api/auth/recovery-code",
            handlers::api::api_regenerate_recovery,
        )
        .get_async("/api/auth/me", handlers::api::api_me)
        .get_async("/api/projects", handlers::api::api_list_projects)
        .post_async("/api/projects", handlers::api::api_create_project)
        .put_async("/api/projects/:id", handlers::api::api_update_project)
        .delete_async("/api/projects/:id", handlers::api::api_delete_project)
        .get_async("/api/tasks", handlers::api::api_list_tasks)
        .post_async("/api/tasks", handlers::api::api_create_task)
        .put_async("/api/tasks/:id", handlers::api::api_update_task)
        .delete_async("/api/tasks/:id", handlers::api::api_delete_task)
        .post_async("/api/sync", handlers::api::api_sync)
        .get_async("/api/workspace", handlers::api::workspace)
        .post_async("/api/tasks/:id/restore", handlers::api::restore)
        .post_async("/api/chat/preview", handlers::api::api_chat)
        .post_async("/api/chat/confirm", handlers::api::api_confirm)
        .post_async("/api/chat", handlers::api::api_chat)
        .get("/robots.txt", robots_txt)
        .head("/robots.txt", robots_txt)
        .get("/sitemap.xml", sitemap_xml)
        .head("/sitemap.xml", sitemap_xml)
        .get("/googlef9b00d38264b4b16.html", google_verification)
        .head("/googlef9b00d38264b4b16.html", google_verification)
        .get("/health", |_req, _ctx| {
            Response::from_json(&serde_json::json!({ "ok": true }))
        })
        .or_else_any_method_async("/*catchall", |req, ctx| async move {
            let show_bot = authenticate_request(&req, &ctx.env).is_some();
            html_response(&NotFoundTemplate { show_bot }, 404)
        })
        .run(req, env)
        .await;

    match res {
        Ok(resp) => handlers::apply_security_headers(resp),
        Err(err) => {
            console_error!("Worker request error: {err}");
            Err(err)
        }
    }
}
