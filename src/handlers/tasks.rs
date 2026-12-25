use chrono::Utc;
use serde::Deserialize;
use worker::{Request, Response, Result, RouteContext};

use crate::auth::crypto::random_uuid;
use crate::auth::middleware::authenticate_request;
use crate::auth::token::parse_tz_offset;
use crate::db::models::{format_iso_utc, DateFilter, TaskFilter};
use crate::db::tasks::{
    create_task, delete_task, get_task_by_id, query_workspace_tasks, update_task,
};
use crate::handlers::{
    build_hx_trigger, html_response, parse_form_body, redirect_or_htmx_login, redirect_to,
};
use crate::views::{build_page_items, HomeTemplate, TaskView, TaskWorkspaceTemplate};

#[derive(Deserialize, Default)]
struct WorkspaceQuery {
    filter: Option<String>,
    date: Option<String>,
    page: Option<usize>,
}

#[derive(Deserialize)]
struct CreateTaskForm {
    title: String,
    filter: Option<String>,
    date: Option<String>,
}

#[derive(Deserialize)]
struct UpdateTitleForm {
    title: String,
}

fn parse_query_state(req: &Request) -> (TaskFilter, DateFilter, usize) {
    let q: WorkspaceQuery = req.query().unwrap_or_default();
    let filter = TaskFilter::from_str_lossy(q.filter.as_deref().unwrap_or("all"));
    let date = DateFilter::from_str_lossy(q.date.as_deref().unwrap_or("today"));
    let page = q.page.unwrap_or(1).max(1);
    (filter, date, page)
}

fn req_tz_offset(req: &Request) -> i32 {
    let cookie = req.headers().get("Cookie").ok().flatten();
    parse_tz_offset(cookie.as_deref())
}

async fn render_workspace_response(
    ctx: &RouteContext<()>,
    user_id: &str,
    filter: TaskFilter,
    date_filter: DateFilter,
    page: usize,
    tz_offset: i32,
    toast: Option<(&str, &str)>,
) -> Result<Response> {
    let db = ctx.d1("DB")?;
    let data = query_workspace_tasks(
        &db,
        user_id,
        date_filter,
        filter,
        page,
        Utc::now(),
        tz_offset,
    )
    .await?;

    let page_items = build_page_items(data.page, data.total_pages);
    let tasks = data
        .tasks
        .into_iter()
        .enumerate()
        .map(|(i, row)| TaskView::from_row(row, i, tz_offset))
        .collect();

    let tpl = TaskWorkspaceTemplate {
        filter: filter.as_str().to_string(),
        date_filter: date_filter.as_str().to_string(),
        page: data.page,
        total_pages: data.total_pages,
        page_items,
        active_count: data.active_count,
        complete_count: data.complete_count,
        tasks,
    };

    let mut resp = html_response(&tpl, 200)?;
    if toast.is_some() {
        resp.headers_mut()
            .set("HX-Trigger", &build_hx_trigger(toast, false))?;
    }
    Ok(resp)
}

pub async fn get_home(req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let Some(user) = authenticate_request(&req, &ctx.env) else {
        return redirect_to("/login", None);
    };

    let (filter, date_filter, page) = parse_query_state(&req);
    let tz_offset = req_tz_offset(&req);
    let db = ctx.d1("DB")?;
    let data = query_workspace_tasks(
        &db,
        &user.id,
        date_filter,
        filter,
        page,
        Utc::now(),
        tz_offset,
    )
    .await?;

    let page_items = build_page_items(data.page, data.total_pages);
    let tasks = data
        .tasks
        .into_iter()
        .enumerate()
        .map(|(i, row)| TaskView::from_row(row, i, tz_offset))
        .collect();

    html_response(
        &HomeTemplate {
            show_bot: true,
            username: user.username,
            filter: filter.as_str().to_string(),
            date_filter: date_filter.as_str().to_string(),
            page: data.page,
            total_pages: data.total_pages,
            page_items,
            active_count: data.active_count,
            complete_count: data.complete_count,
            tasks,
        },
        200,
    )
}

pub async fn get_tasks_partial(req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let Some(user) = authenticate_request(&req, &ctx.env) else {
        return redirect_or_htmx_login(&req);
    };

    let (filter, date_filter, page) = parse_query_state(&req);
    let tz_offset = req_tz_offset(&req);
    render_workspace_response(&ctx, &user.id, filter, date_filter, page, tz_offset, None).await
}

pub async fn post_create_task(mut req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let Some(user) = authenticate_request(&req, &ctx.env) else {
        return redirect_or_htmx_login(&req);
    };

    let tz_offset = req_tz_offset(&req);
    let form: CreateTaskForm = parse_form_body(&mut req).await?;
    let filter = TaskFilter::from_str_lossy(form.filter.as_deref().unwrap_or("all"));
    let date_filter = DateFilter::from_str_lossy(form.date.as_deref().unwrap_or("today"));

    let title = form.title.trim();
    if title.is_empty() {
        return render_workspace_response(
            &ctx,
            &user.id,
            filter,
            date_filter,
            1,
            tz_offset,
            Some(("Bạn cần nhập nội dung của nhiệm vụ.", "error")),
        )
        .await;
    }

    let db = ctx.d1("DB")?;
    let task_id = random_uuid();
    let now_iso = format_iso_utc(Utc::now());
    create_task(&db, &task_id, &user.id, title, &now_iso).await?;

    let msg = format!("Nhiệm vụ \"{title}\" đã được thêm vào.");
    render_workspace_response(
        &ctx,
        &user.id,
        filter,
        date_filter,
        1,
        tz_offset,
        Some((&msg, "success")),
    )
    .await
}

pub async fn put_toggle_task(req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let Some(user) = authenticate_request(&req, &ctx.env) else {
        return redirect_or_htmx_login(&req);
    };

    let task_id = ctx
        .param("id")
        .cloned()
        .ok_or_else(|| worker::Error::RustError("Missing task id".into()))?;
    let (filter, date_filter, page) = parse_query_state(&req);
    let tz_offset = req_tz_offset(&req);
    let db = ctx.d1("DB")?;

    let Some(existing) = get_task_by_id(&db, &task_id, &user.id).await? else {
        return render_workspace_response(
            &ctx,
            &user.id,
            filter,
            date_filter,
            page,
            tz_offset,
            Some(("Không tìm thấy nhiệm vụ.", "error")),
        )
        .await;
    };

    let next_status = if existing.status == "active" {
        "complete"
    } else {
        "active"
    };
    let now_iso = format_iso_utc(Utc::now());
    update_task(&db, &task_id, &user.id, None, Some(next_status), &now_iso).await?;

    let msg = if next_status == "complete" {
        format!("\"{}\" đã hoàn thành.", existing.title)
    } else {
        format!("\"{}\" đã đổi sang đang làm.", existing.title)
    };

    render_workspace_response(
        &ctx,
        &user.id,
        filter,
        date_filter,
        page,
        tz_offset,
        Some((&msg, "success")),
    )
    .await
}

pub async fn put_update_task(mut req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let Some(user) = authenticate_request(&req, &ctx.env) else {
        return redirect_or_htmx_login(&req);
    };

    let task_id = ctx
        .param("id")
        .cloned()
        .ok_or_else(|| worker::Error::RustError("Missing task id".into()))?;
    let (filter, date_filter, page) = parse_query_state(&req);
    let tz_offset = req_tz_offset(&req);
    let form: UpdateTitleForm = parse_form_body(&mut req).await?;
    let title = form.title.trim();

    if title.is_empty() {
        return render_workspace_response(
            &ctx,
            &user.id,
            filter,
            date_filter,
            page,
            tz_offset,
            Some(("Tiêu đề nhiệm vụ không được để trống.", "error")),
        )
        .await;
    }

    let db = ctx.d1("DB")?;
    let now_iso = format_iso_utc(Utc::now());
    let updated = update_task(&db, &task_id, &user.id, Some(title), None, &now_iso).await?;

    let toast = match updated {
        Some(t) => (format!("Nhiệm vụ đã đổi thành \"{}\".", t.title), "success"),
        None => ("Không tìm thấy nhiệm vụ.".to_string(), "error"),
    };

    render_workspace_response(
        &ctx,
        &user.id,
        filter,
        date_filter,
        page,
        tz_offset,
        Some((&toast.0, toast.1)),
    )
    .await
}

pub async fn delete_task_handler(req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let Some(user) = authenticate_request(&req, &ctx.env) else {
        return redirect_or_htmx_login(&req);
    };

    let task_id = ctx
        .param("id")
        .cloned()
        .ok_or_else(|| worker::Error::RustError("Missing task id".into()))?;
    let (filter, date_filter, page) = parse_query_state(&req);
    let tz_offset = req_tz_offset(&req);
    let db = ctx.d1("DB")?;

    let deleted = delete_task(&db, &task_id, &user.id).await?;
    let toast = if deleted.is_some() {
        ("Nhiệm vụ đã xoá.", "success")
    } else {
        ("Không tìm thấy nhiệm vụ.", "error")
    };

    render_workspace_response(
        &ctx,
        &user.id,
        filter,
        date_filter,
        page,
        tz_offset,
        Some(toast),
    )
    .await
}
