use askama::Template;

use crate::db::models::{format_local_display, TaskRow};

#[derive(Debug, Clone)]
pub enum PageItem {
    Number(usize),
    Ellipsis,
}

#[derive(Debug, Clone)]
pub struct TaskView {
    pub id: String,
    pub title: String,
    pub is_complete: bool,
    pub created_display: String,
    pub completed_display: Option<String>,
    pub anim_delay_ms: usize,
}

impl TaskView {
    pub fn from_row(row: TaskRow, index: usize, tz_offset_minutes: i32) -> Self {
        let is_complete = row.status == "complete";
        let created_display = format_local_display(&row.created_at, tz_offset_minutes);
        let completed_display = row
            .completed_at
            .as_deref()
            .map(|c| format_local_display(c, tz_offset_minutes));
        Self {
            id: row.id,
            title: row.title,
            is_complete,
            created_display,
            completed_display,
            anim_delay_ms: index * 50,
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
#[template(path = "login.html")]
pub struct LoginTemplate {
    pub show_bot: bool,
    pub email: String,
    pub error: Option<String>,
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
    pub page: usize,
    pub total_pages: usize,
    pub page_items: Vec<PageItem>,
    pub active_count: usize,
    pub complete_count: usize,
    pub tasks: Vec<TaskView>,
}

#[derive(Template)]
#[template(path = "partials/task_workspace.html")]
pub struct TaskWorkspaceTemplate {
    pub filter: String,
    pub date_filter: String,
    pub page: usize,
    pub total_pages: usize,
    pub page_items: Vec<PageItem>,
    pub active_count: usize,
    pub complete_count: usize,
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
}
