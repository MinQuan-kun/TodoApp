pub mod ai;
pub mod auth;
pub mod config;
pub mod db;
pub mod handlers;
pub mod views;

use worker::{console_error, event, Env, Request, Response, Result, Router};

use crate::auth::middleware::authenticate_request;
use crate::handlers::html_response;
use crate::views::NotFoundTemplate;

#[event(fetch)]
async fn fetch(req: Request, env: Env, _ctx: worker::Context) -> Result<Response> {
    let router = Router::new();

    let res = router
        .get_async("/", handlers::tasks::get_home)
        .get_async("/login", handlers::auth::get_login)
        .post_async("/login", handlers::auth::post_login)
        .get_async("/register", handlers::auth::get_register)
        .post_async("/register", handlers::auth::post_register)
        .post_async("/logout", handlers::auth::post_logout)
        .get_async("/tasks/partial", handlers::tasks::get_tasks_partial)
        .post_async("/tasks", handlers::tasks::post_create_task)
        .put_async("/tasks/:id/toggle", handlers::tasks::put_toggle_task)
        .put_async("/tasks/:id", handlers::tasks::put_update_task)
        .delete_async("/tasks/:id", handlers::tasks::delete_task_handler)
        .post_async("/chat", handlers::chat::post_chat)
        .get("/health", |_req, _ctx| {
            Response::from_json(&serde_json::json!({ "ok": true }))
        })
        .or_else_any_method_async("/*catchall", |req, ctx| async move {
            let show_bot = authenticate_request(&req, &ctx.env).is_some();
            html_response(&NotFoundTemplate { show_bot }, 404)
        })
        .run(req, env)
        .await;

    if let Err(ref err) = res {
        console_error!("Worker request error: {err}");
    }
    res
}
