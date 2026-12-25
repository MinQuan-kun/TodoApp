use std::collections::HashMap;

use askama::Template;
use chrono::{DateTime, Utc};

use crate::db::models::{
    format_due_input_local, format_local_display, is_task_overdue, Priority, ProjectRow,
    Recurrence, SubtaskItem, TaskRow,
};

#[derive(Debug, Clone)]
pub enum PageItem {
    Number(usize),
    Ellipsis,
}

#[derive(Debug, Clone)]
pub struct ProjectView {
    pub id: String,
    pub name: String,
    pub color: String,
}

impl From<ProjectRow> for ProjectView {
    fn from(row: ProjectRow) -> Self {
        Self {
            id: row.id,
            name: row.name,
            color: row.color,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TaskView {
    pub id: String,
    pub title: String,
    pub is_complete: bool,
    pub priority: String,
    pub priority_label: String,
    pub due_display: Option<String>,
    pub due_input: String,
    pub is_overdue: bool,
    pub project_id: String,
    pub project_name: Option<String>,
    pub project_color: Option<String>,
    pub tags: Vec<String>,
    pub tags_csv: String,
    pub notes: String,
    pub subtasks: Vec<SubtaskItem>,
    pub subtasks_text: String,
    pub subtasks_done: usize,
    pub subtasks_total: usize,
    pub recurrence: String,
    pub recurrence_label: Option<String>,
    pub created_display: String,
    pub completed_display: Option<String>,
    pub anim_delay_ms: usize,
}

impl TaskView {
    pub fn from_row(
        row: TaskRow,
        index: usize,
        tz_offset_minutes: i32,
        now_utc: DateTime<Utc>,
        projects_by_id: &HashMap<String, ProjectView>,
    ) -> Self {
        let tags = row.parsed_tags();
        let tags_csv = tags.join(", ");
        let subtasks = row.parsed_subtasks();
        let subtasks_done = subtasks.iter().filter(|s| s.done).count();
        let subtasks_total = subtasks.len();
        let subtasks_text = subtasks
            .iter()
            .map(|s| format!("{} {}", if s.done { "[x]" } else { "[ ]" }, s.title))
            .collect::<Vec<_>>()
            .join("\n");
        let rec = Recurrence::from_str_lossy(&row.recurrence);
        let recurrence_label = (rec != Recurrence::None).then(|| rec.label().to_string());
        let notes = row.notes;
        let is_complete = row.status == "complete";
        let prio = Priority::from_str_lossy(&row.priority);
        let due_display = row
            .due_at
            .as_deref()
            .map(|d| format_local_display(d, tz_offset_minutes));
        let due_input = format_due_input_local(row.due_at.as_deref(), tz_offset_minutes);
        let is_overdue = is_task_overdue(row.due_at.as_deref(), &row.status, now_utc);
        let proj = row
            .project_id
            .as_deref()
            .and_then(|pid| projects_by_id.get(pid));
        let created_display = format_local_display(&row.created_at, tz_offset_minutes);
        let completed_display = row
            .completed_at
            .as_deref()
            .map(|c| format_local_display(c, tz_offset_minutes));

        Self {
            id: row.id,
            title: row.title,
            is_complete,
            priority: prio.as_str().to_string(),
            priority_label: prio.label().to_string(),
            due_display,
            due_input,
            is_overdue,
            project_id: row.project_id.unwrap_or_default(),
            project_name: proj.map(|p| p.name.clone()),
            project_color: proj.map(|p| p.color.clone()),
            tags,
            tags_csv,
            notes,
            subtasks,
            subtasks_text,
            subtasks_done,
            subtasks_total,
            recurrence: rec.as_str().to_string(),
            recurrence_label,
            created_display,
            completed_display,
            anim_delay_ms: index * 40,
        }
    }
}

pub fn build_page_items(page: usize, total_pages: usize) -> Vec<PageItem> {
    let mut items = Vec::new();
    if total_pages <= 1 {
        return items;
    }

    if total_pages < 4 {
        for p in 1..=total_pages {
            items.push(PageItem::Number(p));
        }
    } else if page < 2 {
        items.push(PageItem::Number(1));
        items.push(PageItem::Number(2));
        items.push(PageItem::Number(3));
        items.push(PageItem::Ellipsis);
        items.push(PageItem::Number(total_pages));
    } else if page >= total_pages - 1 {
        items.push(PageItem::Number(1));
        items.push(PageItem::Ellipsis);
        items.push(PageItem::Number(total_pages - 2));
        items.push(PageItem::Number(total_pages - 1));
        items.push(PageItem::Number(total_pages));
    } else {
        items.push(PageItem::Number(1));
        items.push(PageItem::Ellipsis);
        items.push(PageItem::Number(page));
        items.push(PageItem::Ellipsis);
        items.push(PageItem::Number(total_pages));
    }

    items
}

#[derive(Template)]
#[template(path = "landing.html")]
pub struct LandingTemplate {
    pub show_bot: bool,
}

#[derive(Template)]
#[template(path = "login.html")]
pub struct LoginTemplate {
    pub show_bot: bool,
    pub email: String,
    pub error: Option<String>,
    pub notice: Option<String>,
}

#[derive(Template)]
#[template(path = "recovery_code.html")]
pub struct RecoveryCodeTemplate {
    pub show_bot: bool,
    pub username: String,
    pub recovery_code: String,
}

#[derive(Template)]
#[template(path = "forgot_password.html")]
pub struct ForgotPasswordTemplate {
    pub show_bot: bool,
    pub email: String,
    pub error: Option<String>,
    pub new_recovery_code: Option<String>,
}

#[derive(Template)]
#[template(path = "account.html")]
pub struct AccountTemplate {
    pub show_bot: bool,
    pub username: String,
    pub email: String,
    pub has_recovery: bool,
    pub error: Option<String>,
    pub notice: Option<String>,
    pub new_recovery_code: Option<String>,
}

#[derive(Template)]
#[template(path = "register.html")]
pub struct RegisterTemplate {
    pub show_bot: bool,
    pub username: String,
    pub email: String,
    pub error: Option<String>,
}

#[derive(Template)]
#[template(path = "home.html")]
pub struct HomeTemplate {
    pub show_bot: bool,
    pub username: String,
    pub filter: String,
    pub date_filter: String,
    pub priority_filter: String,
    pub project_filter: String,
    pub tag_filter: String,
    pub search_query: String,
    pub sort_mode: String,
    pub page: usize,
    pub total_pages: usize,
    pub page_items: Vec<PageItem>,
    pub active_count: usize,
    pub complete_count: usize,
    pub overdue_count: usize,
    pub projects: Vec<ProjectView>,
    pub all_tags: Vec<String>,
    pub tasks: Vec<TaskView>,
}

#[derive(Template)]
#[template(path = "partials/task_workspace.html")]
pub struct TaskWorkspaceTemplate {
    pub filter: String,
    pub date_filter: String,
    pub priority_filter: String,
    pub project_filter: String,
    pub tag_filter: String,
    pub search_query: String,
    pub sort_mode: String,
    pub page: usize,
    pub total_pages: usize,
    pub page_items: Vec<PageItem>,
    pub active_count: usize,
    pub complete_count: usize,
    pub overdue_count: usize,
    pub projects: Vec<ProjectView>,
    pub all_tags: Vec<String>,
    pub tasks: Vec<TaskView>,
}

#[derive(Template)]
#[template(path = "partials/chat_message.html")]
pub struct ChatMessageTemplate {
    pub reply_html: String,
}

#[derive(Template)]
#[template(path = "not_found.html")]
pub struct NotFoundTemplate {
    pub show_bot: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pagination_items_match_expected_shapes() {
        let small = build_page_items(1, 3);
        assert_eq!(small.len(), 3);

        let start = build_page_items(1, 6);
        assert!(matches!(
            start.as_slice(),
            [
                PageItem::Number(1),
                PageItem::Number(2),
                PageItem::Number(3),
                PageItem::Ellipsis,
                PageItem::Number(6)
            ]
        ));

        let middle = build_page_items(3, 6);
        assert!(matches!(
            middle.as_slice(),
            [
                PageItem::Number(1),
                PageItem::Ellipsis,
                PageItem::Number(3),
                PageItem::Ellipsis,
                PageItem::Number(6)
            ]
        ));

        let end = build_page_items(6, 6);
        assert!(matches!(
            end.as_slice(),
            [
                PageItem::Number(1),
                PageItem::Ellipsis,
                PageItem::Number(4),
                PageItem::Number(5),
                PageItem::Number(6)
            ]
        ));
    }

    #[test]
    fn landing_template_renders_without_bot_and_links_auth() {
        let html = LandingTemplate { show_bot: false }.render().unwrap();
        assert_eq!(html.matches("href=\"/login\"").count(), 1);
        assert_eq!(html.matches("href=\"/register\"").count(), 1);
        assert!(!html.contains("id=\"miku-widget\""));
    }
}
