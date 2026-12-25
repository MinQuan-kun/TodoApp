use std::collections::HashMap;

use chrono::Utc;
use serde::Deserialize;
use worker::{Request, Response, Result, RouteContext};

use crate::auth::crypto::random_uuid;
use crate::auth::middleware::authenticate_request;
use crate::auth::token::parse_tz_offset;
use crate::db::models::{
    format_iso_utc, normalize_notes, parse_due_at_to_utc, parse_subtasks_input, parse_tags_input,
    DateFilter, Priority, Recurrence, SortMode, TaskFilter,
};
use crate::db::projects::{create_project, get_project_by_id, list_projects, soft_delete_project};
use crate::db::tasks::{
    create_task, delete_task, get_task_by_id, query_workspace_tasks, toggle_subtask, update_task,
    NewTaskInput, TaskQueryFilters, UpdateTaskInput,
};
use crate::handlers::{build_hx_trigger, html_response, parse_form_body, redirect_or_htmx_login};
use crate::views::{
    build_page_items, HomeTemplate, LandingTemplate, ProjectView, TaskView, TaskWorkspaceTemplate,
};

#[derive(Deserialize, Default, Clone)]
struct WorkspaceQuery {
    filter: Option<String>,
    date: Option<String>,
    priority: Option<String>,
    project: Option<String>,
    tag: Option<String>,
    q: Option<String>,
    sort: Option<String>,
    page: Option<usize>,
}

#[derive(Clone)]
struct WorkspaceState {
    filter: TaskFilter,
    date: DateFilter,
    priority: Option<Priority>,
    project: String,
    tag: String,
    search: String,
    sort: SortMode,
    page: usize,
}

impl WorkspaceState {
    fn from_query(q: &WorkspaceQuery) -> Self {
        Self {
            filter: TaskFilter::from_str_lossy(q.filter.as_deref().unwrap_or("all")),
            date: DateFilter::from_str_lossy(q.date.as_deref().unwrap_or("all")),
            priority: Priority::from_optional(q.priority.as_deref()),
            project: q.project.as_deref().unwrap_or("").trim().to_string(),
            tag: q.tag.as_deref().unwrap_or("").trim().to_string(),
            search: q.q.as_deref().unwrap_or("").trim().to_string(),
            sort: SortMode::from_str_lossy(q.sort.as_deref().unwrap_or("newest")),
            page: q.page.unwrap_or(1).max(1),
        }
    }

    fn priority_str(&self) -> String {
        self.priority
            .map(|p| p.as_str().to_string())
            .unwrap_or_default()
    }
}

#[derive(Deserialize)]
struct CreateTaskForm {
    title: String,
    priority: Option<String>,
    due_at: Option<String>,
    project_id: Option<String>,
    tags: Option<String>,
    notes: Option<String>,
    subtasks: Option<String>,
    recurrence: Option<String>,
    filter: Option<String>,
    date: Option<String>,
    #[serde(rename = "priority_filter")]
    priority_filter: Option<String>,
    project: Option<String>,
    tag: Option<String>,
    q: Option<String>,
    sort: Option<String>,
}

#[derive(Deserialize)]
struct UpdateTaskForm {
    title: String,
    priority: Option<String>,
    due_at: Option<String>,
    project_id: Option<String>,
    tags: Option<String>,
    notes: Option<String>,
    subtasks: Option<String>,
    recurrence: Option<String>,
}

#[derive(Deserialize)]
struct CreateProjectForm {
    name: String,
    color: Option<String>,
    filter: Option<String>,
    date: Option<String>,
    priority: Option<String>,
    project: Option<String>,
    tag: Option<String>,
    q: Option<String>,
    sort: Option<String>,
}

fn parse_query_state(req: &Request) -> WorkspaceState {
    let q: WorkspaceQuery = req.query().unwrap_or_default();
    WorkspaceState::from_query(&q)
}

fn req_tz_offset(req: &Request) -> i32 {
    let cookie = req.headers().get("Cookie").ok().flatten();
    parse_tz_offset(cookie.as_deref())
}

struct LoadedWorkspace {
    state: WorkspaceState,
    active_count: usize,
    complete_count: usize,
    overdue_count: usize,
    total_pages: usize,
    page_items: Vec<crate::views::PageItem>,
    projects: Vec<ProjectView>,
    all_tags: Vec<String>,
    tasks: Vec<TaskView>,
}

async fn load_workspace(
    ctx: &RouteContext<()>,
    user_id: &str,
    mut state: WorkspaceState,
    tz_offset: i32,
) -> Result<LoadedWorkspace> {
    let db = ctx.d1("DB")?;
    let now_utc = Utc::now();

    let project_rows = list_projects(&db, user_id).await?;
    let projects: Vec<ProjectView> = project_rows.into_iter().map(ProjectView::from).collect();
    let projects_by_id: HashMap<String, ProjectView> =
        projects.iter().map(|p| (p.id.clone(), p.clone())).collect();

    if !state.project.is_empty() && !projects_by_id.contains_key(&state.project) {
        state.project.clear();
    }

    let filters = TaskQueryFilters {
        date_filter: Some(state.date),
        task_filter: Some(state.filter),
        priority: state.priority,
        project_id: (!state.project.is_empty()).then_some(state.project.as_str()),
        tag: (!state.tag.is_empty()).then_some(state.tag.as_str()),
        search: (!state.search.is_empty()).then_some(state.search.as_str()),
        sort: Some(state.sort),
    };

    let data =
        query_workspace_tasks(&db, user_id, &filters, state.page, now_utc, tz_offset).await?;
    state.page = data.page;

    let page_items = build_page_items(data.page, data.total_pages);
    let tasks = data
        .tasks
        .into_iter()
        .enumerate()
        .map(|(i, row)| TaskView::from_row(row, i, tz_offset, now_utc, &projects_by_id))
        .collect();

    Ok(LoadedWorkspace {
        state,
        active_count: data.active_count,
        complete_count: data.complete_count,
        overdue_count: data.overdue_count,
        total_pages: data.total_pages,
        page_items,
        projects,
        all_tags: data.all_tags,
        tasks,
    })
}

async fn render_workspace_response(
    ctx: &RouteContext<()>,
    user_id: &str,
    state: WorkspaceState,
    tz_offset: i32,
    toast: Option<(&str, &str)>,
) -> Result<Response> {
    let loaded = load_workspace(ctx, user_id, state, tz_offset).await?;
    let st = loaded.state;

    let tpl = TaskWorkspaceTemplate {
        filter: st.filter.as_str().to_string(),
        date_filter: st.date.as_str().to_string(),
        priority_filter: st.priority_str(),
        project_filter: st.project,
        tag_filter: st.tag,
        search_query: st.search,
        sort_mode: st.sort.as_str().to_string(),
        page: st.page,
        total_pages: loaded.total_pages,
        page_items: loaded.page_items,
        active_count: loaded.active_count,
        complete_count: loaded.complete_count,
        overdue_count: loaded.overdue_count,
        projects: loaded.projects,
        all_tags: loaded.all_tags,
        tasks: loaded.tasks,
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
        return html_response(&LandingTemplate { show_bot: false }, 200);
    };

    let state = parse_query_state(&req);
    let tz_offset = req_tz_offset(&req);
    let loaded = load_workspace(&ctx, &user.id, state, tz_offset).await?;
    let st = loaded.state;

    html_response(
        &HomeTemplate {
            show_bot: true,
            username: user.username,
            filter: st.filter.as_str().to_string(),
            date_filter: st.date.as_str().to_string(),
            priority_filter: st.priority_str(),
            project_filter: st.project,
            tag_filter: st.tag,
            search_query: st.search,
            sort_mode: st.sort.as_str().to_string(),
            page: st.page,
            total_pages: loaded.total_pages,
            page_items: loaded.page_items,
            active_count: loaded.active_count,
            complete_count: loaded.complete_count,
            overdue_count: loaded.overdue_count,
            projects: loaded.projects,
            all_tags: loaded.all_tags,
            tasks: loaded.tasks,
        },
        200,
    )
}

pub async fn get_tasks_partial(req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let Some(user) = authenticate_request(&req, &ctx.env) else {
        return redirect_or_htmx_login(&req);
    };

    let state = parse_query_state(&req);
    let tz_offset = req_tz_offset(&req);
    render_workspace_response(&ctx, &user.id, state, tz_offset, None).await
}

pub async fn post_create_task(mut req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let Some(user) = authenticate_request(&req, &ctx.env) else {
        return redirect_or_htmx_login(&req);
    };

    let tz_offset = req_tz_offset(&req);
    let form: CreateTaskForm = parse_form_body(&mut req).await?;

    let state = WorkspaceState {
        filter: TaskFilter::from_str_lossy(form.filter.as_deref().unwrap_or("all")),
        date: DateFilter::from_str_lossy(form.date.as_deref().unwrap_or("all")),
        priority: Priority::from_optional(form.priority_filter.as_deref()),
        project: form.project.as_deref().unwrap_or("").trim().to_string(),
        tag: form.tag.as_deref().unwrap_or("").trim().to_string(),
        search: form.q.as_deref().unwrap_or("").trim().to_string(),
        sort: SortMode::from_str_lossy(form.sort.as_deref().unwrap_or("newest")),
        page: 1,
    };

    let title = form.title.trim();
    if title.is_empty() {
        return render_workspace_response(
            &ctx,
            &user.id,
            state,
            tz_offset,
            Some(("Bạn cần nhập nội dung của nhiệm vụ.", "error")),
        )
        .await;
    }

    let db = ctx.d1("DB")?;
    let project_id = match form
        .project_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(pid) if get_project_by_id(&db, pid, &user.id).await?.is_some() => Some(pid),
        _ => None,
    };

    let priority = form
        .priority
        .as_deref()
        .map(Priority::from_str_lossy)
        .unwrap_or(Priority::Medium);
    let due_at = parse_due_at_to_utc(form.due_at.as_deref(), tz_offset);
    let (_, tags_json) = parse_tags_input(form.tags.as_deref().unwrap_or(""));
    let notes = form
        .notes
        .as_deref()
        .map(normalize_notes)
        .unwrap_or_default();
    let (_, subtasks_json) = parse_subtasks_input(form.subtasks.as_deref().unwrap_or(""));
    let recurrence = form
        .recurrence
        .as_deref()
        .map(Recurrence::from_str_lossy)
        .unwrap_or(Recurrence::None);

    let task_id = random_uuid();
    let now_iso = format_iso_utc(Utc::now());
    create_task(
        &db,
        &NewTaskInput {
            id: &task_id,
            user_id: &user.id,
            title,
            priority,
            due_at: due_at.as_deref(),
            project_id,
            tags_json: &tags_json,
            notes: &notes,
            subtasks_json: &subtasks_json,
            recurrence,
            now_iso: &now_iso,
        },
    )
    .await?;

    let msg = format!("Nhiệm vụ \"{title}\" đã được thêm vào.");
    render_workspace_response(&ctx, &user.id, state, tz_offset, Some((&msg, "success"))).await
}

pub async fn put_toggle_task(req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let Some(user) = authenticate_request(&req, &ctx.env) else {
        return redirect_or_htmx_login(&req);
    };

    let task_id = ctx
        .param("id")
        .cloned()
        .ok_or_else(|| worker::Error::RustError("Missing task id".into()))?;
    let state = parse_query_state(&req);
    let tz_offset = req_tz_offset(&req);
    let db = ctx.d1("DB")?;

    let Some(existing) = get_task_by_id(&db, &task_id, &user.id).await? else {
        return render_workspace_response(
            &ctx,
            &user.id,
            state,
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
    update_task(
        &db,
        &task_id,
        &user.id,
        &UpdateTaskInput {
            new_status: Some(next_status),
            tz_offset_minutes: tz_offset,
            ..Default::default()
        },
        &now_iso,
    )
    .await?;

    let msg = if next_status == "complete" {
        if Recurrence::from_str_lossy(&existing.recurrence) != Recurrence::None {
            format!("\"{}\" đã xong và đã tạo kỳ lặp tiếp theo.", existing.title)
        } else {
            format!("\"{}\" đã hoàn thành.", existing.title)
        }
    } else {
        format!("\"{}\" đã đổi sang đang làm.", existing.title)
    };

    render_workspace_response(&ctx, &user.id, state, tz_offset, Some((&msg, "success"))).await
}

pub async fn put_toggle_subtask(req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let Some(user) = authenticate_request(&req, &ctx.env) else {
        return redirect_or_htmx_login(&req);
    };
    let task_id = ctx
        .param("id")
        .cloned()
        .ok_or_else(|| worker::Error::RustError("Missing task id".into()))?;
    let subtask_id = ctx
        .param("sid")
        .cloned()
        .ok_or_else(|| worker::Error::RustError("Missing subtask id".into()))?;
    let state = parse_query_state(&req);
    let tz_offset = req_tz_offset(&req);
    let db = ctx.d1("DB")?;
    let now_iso = format_iso_utc(Utc::now());

    if toggle_subtask(&db, &task_id, &user.id, &subtask_id, &now_iso)
        .await?
        .is_none()
    {
        return render_workspace_response(
            &ctx,
            &user.id,
            state,
            tz_offset,
            Some(("Không tìm thấy nhiệm vụ.", "error")),
        )
        .await;
    }

    render_workspace_response(&ctx, &user.id, state, tz_offset, None).await
}

pub async fn put_update_task(mut req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let Some(user) = authenticate_request(&req, &ctx.env) else {
        return redirect_or_htmx_login(&req);
    };

    let task_id = ctx
        .param("id")
        .cloned()
        .ok_or_else(|| worker::Error::RustError("Missing task id".into()))?;
    let state = parse_query_state(&req);
    let tz_offset = req_tz_offset(&req);
    let form: UpdateTaskForm = parse_form_body(&mut req).await?;
    let title = form.title.trim();

    if title.is_empty() {
        return render_workspace_response(
            &ctx,
            &user.id,
            state,
            tz_offset,
            Some(("Tiêu đề nhiệm vụ không được để trống.", "error")),
        )
        .await;
    }

    let db = ctx.d1("DB")?;
    let (update_due_at, new_due_at) = match form.due_at.as_deref() {
        Some(raw) => (true, parse_due_at_to_utc(Some(raw), tz_offset)),
        None => (false, None),
    };
    let (update_project_id, new_project_id) = match form.project_id.as_deref().map(str::trim) {
        Some("") => (true, None),
        Some(pid) if get_project_by_id(&db, pid, &user.id).await?.is_some() => (true, Some(pid)),
        Some(_) => (true, None),
        None => (false, None),
    };
    let new_tags_json = form.tags.as_deref().map(|t| parse_tags_input(t).1);
    let new_subtasks_json = form.subtasks.as_deref().map(|s| parse_subtasks_input(s).1);
    let new_recurrence = form.recurrence.as_deref().map(Recurrence::from_str_lossy);

    let now_iso = format_iso_utc(Utc::now());
    let updated = update_task(
        &db,
        &task_id,
        &user.id,
        &UpdateTaskInput {
            new_title: Some(title),
            new_priority: Priority::from_optional(form.priority.as_deref()),
            update_due_at,
            new_due_at: new_due_at.as_deref(),
            update_project_id,
            new_project_id,
            new_tags_json: new_tags_json.as_deref(),
            new_notes: form.notes.as_deref(),
            new_subtasks_json: new_subtasks_json.as_deref(),
            new_recurrence,
            tz_offset_minutes: tz_offset,
            ..Default::default()
        },
        &now_iso,
    )
    .await?;

    let toast = match updated {
        Some(t) => (format!("Đã cập nhật \"{}\".", t.title), "success"),
        None => ("Không tìm thấy nhiệm vụ.".to_string(), "error"),
    };

    render_workspace_response(&ctx, &user.id, state, tz_offset, Some((&toast.0, toast.1))).await
}

pub async fn delete_task_handler(req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let Some(user) = authenticate_request(&req, &ctx.env) else {
        return redirect_or_htmx_login(&req);
    };

    let task_id = ctx
        .param("id")
        .cloned()
        .ok_or_else(|| worker::Error::RustError("Missing task id".into()))?;
    let state = parse_query_state(&req);
    let tz_offset = req_tz_offset(&req);
    let db = ctx.d1("DB")?;
    let now_iso = format_iso_utc(Utc::now());

    let deleted = delete_task(&db, &task_id, &user.id, &now_iso).await?;
    let toast = if deleted.is_some() {
        ("Nhiệm vụ đã xoá.", "success")
    } else {
        ("Không tìm thấy nhiệm vụ.", "error")
    };

    render_workspace_response(&ctx, &user.id, state, tz_offset, Some(toast)).await
}

pub async fn post_create_project(mut req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let Some(user) = authenticate_request(&req, &ctx.env) else {
        return redirect_or_htmx_login(&req);
    };

    let tz_offset = req_tz_offset(&req);
    let form: CreateProjectForm = parse_form_body(&mut req).await?;
    let mut state = WorkspaceState {
        filter: TaskFilter::from_str_lossy(form.filter.as_deref().unwrap_or("all")),
        date: DateFilter::from_str_lossy(form.date.as_deref().unwrap_or("all")),
        priority: Priority::from_optional(form.priority.as_deref()),
        project: form.project.as_deref().unwrap_or("").trim().to_string(),
        tag: form.tag.as_deref().unwrap_or("").trim().to_string(),
        search: form.q.as_deref().unwrap_or("").trim().to_string(),
        sort: SortMode::from_str_lossy(form.sort.as_deref().unwrap_or("newest")),
        page: 1,
    };

    let name = form.name.trim();
    if name.is_empty() {
        return render_workspace_response(
            &ctx,
            &user.id,
            state,
            tz_offset,
            Some(("Tên danh mục không được để trống.", "error")),
        )
        .await;
    }

    let db = ctx.d1("DB")?;
    let id = random_uuid();
    let now_iso = format_iso_utc(Utc::now());
    let created = create_project(&db, &id, &user.id, name, form.color.as_deref(), &now_iso).await?;
    state.project = created.id;

    let msg = format!("Đã tạo danh mục \"{}\".", created.name);
    let mut resp =
        render_workspace_response(&ctx, &user.id, state, tz_offset, Some((&msg, "success")))
            .await?;
    resp.headers_mut().set(
        "HX-Trigger",
        &build_hx_trigger(Some((&msg, "success")), false),
    )?;
    Ok(resp)
}

pub async fn delete_project_handler(req: Request, ctx: RouteContext<()>) -> Result<Response> {
    let Some(user) = authenticate_request(&req, &ctx.env) else {
        return redirect_or_htmx_login(&req);
    };

    let project_id = ctx
        .param("id")
        .cloned()
        .ok_or_else(|| worker::Error::RustError("Missing project id".into()))?;
    let mut state = parse_query_state(&req);
    let tz_offset = req_tz_offset(&req);
    let db = ctx.d1("DB")?;
    let now_iso = format_iso_utc(Utc::now());

    let deleted = soft_delete_project(&db, &project_id, &user.id, &now_iso).await?;
    if state.project == project_id {
        state.project.clear();
    }
    let toast = if deleted.is_some() {
        ("Đã xoá danh mục.", "success")
    } else {
        ("Không tìm thấy danh mục.", "error")
    };

    render_workspace_response(&ctx, &user.id, state, tz_offset, Some(toast)).await
}
