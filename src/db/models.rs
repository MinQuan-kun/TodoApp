use chrono::{DateTime, Datelike, Duration, Months, NaiveDateTime, NaiveTime, TimeZone, Utc};
use serde::{Deserialize, Serialize};

pub const PAGE_LIMIT: usize = 6;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserRow {
    pub id: String,
    pub username: String,
    pub email: String,
    pub password_hash: String,
    pub recovery_hash: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthUser {
    pub id: String,
    pub username: String,
    pub email: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectRow {
    pub id: String,
    pub user_id: String,
    pub name: String,
    pub color: String,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SubtaskItem {
    pub id: String,
    pub title: String,
    pub done: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskRow {
    pub id: String,
    pub user_id: String,
    pub title: String,
    pub status: String,
    #[serde(default = "default_priority")]
    pub priority: String,
    pub due_at: Option<String>,
    pub project_id: Option<String>,
    #[serde(default = "default_tags_json")]
    pub tags_json: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default = "default_tags_json")]
    pub subtasks_json: String,
    #[serde(default = "default_recurrence")]
    pub recurrence: String,
    pub completed_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
}

fn default_priority() -> String {
    "medium".to_string()
}

fn default_tags_json() -> String {
    "[]".to_string()
}

fn default_recurrence() -> String {
    "none".to_string()
}

impl TaskRow {
    pub fn parsed_tags(&self) -> Vec<String> {
        serde_json::from_str::<Vec<String>>(&self.tags_json).unwrap_or_default()
    }

    pub fn parsed_subtasks(&self) -> Vec<SubtaskItem> {
        serde_json::from_str::<Vec<SubtaskItem>>(&self.subtasks_json).unwrap_or_default()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Recurrence {
    #[default]
    None,
    Daily,
    Weekly,
    Monthly,
}

impl Recurrence {
    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "daily" | "ngay" | "hằng ngày" | "hang ngay" => Self::Daily,
            "weekly" | "tuan" | "hằng tuần" | "hang tuan" => Self::Weekly,
            "monthly" | "thang" | "hằng tháng" | "hang thang" => Self::Monthly,
            _ => Self::None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Daily => "daily",
            Self::Weekly => "weekly",
            Self::Monthly => "monthly",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "Không lặp",
            Self::Daily => "Hằng ngày",
            Self::Weekly => "Hằng tuần",
            Self::Monthly => "Hằng tháng",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Priority {
    High,
    #[default]
    Medium,
    Low,
}

impl Priority {
    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "high" | "cao" => Self::High,
            "low" | "thap" | "thấp" => Self::Low,
            _ => Self::Medium,
        }
    }

    pub fn from_optional(s: Option<&str>) -> Option<Self> {
        let val = s?.trim().to_ascii_lowercase();
        match val.as_str() {
            "high" | "cao" => Some(Self::High),
            "medium" | "tb" | "trung binh" | "trung bình" => Some(Self::Medium),
            "low" | "thap" | "thấp" => Some(Self::Low),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::High => "high",
            Self::Medium => "medium",
            Self::Low => "low",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::High => "Cao",
            Self::Medium => "Trung bình",
            Self::Low => "Thấp",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortMode {
    Newest,
    Due,
    Priority,
}

impl SortMode {
    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "due" => Self::Due,
            "priority" => Self::Priority,
            _ => Self::Newest,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Newest => "newest",
            Self::Due => "due",
            Self::Priority => "priority",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskFilter {
    All,
    Active,
    Completed,
}

impl TaskFilter {
    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "active" => Self::Active,
            "completed" | "complete" => Self::Completed,
            _ => Self::All,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Active => "active",
            Self::Completed => "completed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateFilter {
    Today,
    CreatedToday,
    Unscheduled,
    Week,
    Month,
    Overdue,
    Upcoming,
    All,
}

impl DateFilter {
    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "week" => Self::Week,
            "month" => Self::Month,
            "overdue" => Self::Overdue,
            "upcoming" => Self::Upcoming,
            "created_today" => Self::CreatedToday,
            "unscheduled" => Self::Unscheduled,
            "all" => Self::All,
            _ => Self::Today,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Today => "today",
            Self::CreatedToday => "created_today",
            Self::Unscheduled => "unscheduled",
            Self::Week => "week",
            Self::Month => "month",
            Self::Overdue => "overdue",
            Self::Upcoming => "upcoming",
            Self::All => "all",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Today => "Hôm nay",
            Self::CreatedToday => "Tạo hôm nay",
            Self::Unscheduled => "Chưa đặt hạn",
            Self::Week => "Tuần này",
            Self::Month => "Tháng này",
            Self::Overdue => "Quá hạn",
            Self::Upcoming => "Sắp tới",
            Self::All => "Tất cả",
        }
    }
}

pub fn normalize_project_color(raw: Option<&str>) -> String {
    let candidate = raw.unwrap_or("#8b5cf6").trim();
    if candidate.len() == 7
        && candidate.starts_with('#')
        && candidate[1..].chars().all(|c| c.is_ascii_hexdigit())
    {
        candidate.to_ascii_lowercase()
    } else {
        "#8b5cf6".to_string()
    }
}

pub fn normalize_tags_list(input: &[String]) -> (Vec<String>, String) {
    let mut result: Vec<String> = Vec::new();
    for item in input {
        for piece in item.split(',') {
            let cleaned = piece.trim().trim_start_matches('#').trim();
            if cleaned.is_empty() {
                continue;
            }
            let truncated: String = cleaned.chars().take(24).collect();
            if !result.iter().any(|t| t.eq_ignore_ascii_case(&truncated)) {
                result.push(truncated);
                if result.len() >= 8 {
                    break;
                }
            }
        }
        if result.len() >= 8 {
            break;
        }
    }
    let json = serde_json::to_string(&result).unwrap_or_else(|_| "[]".to_string());
    (result, json)
}

pub fn parse_tags_input(raw: &str) -> (Vec<String>, String) {
    let trimmed = raw.trim();
    if trimmed.starts_with('[') {
        if let Ok(vec) = serde_json::from_str::<Vec<String>>(trimmed) {
            return normalize_tags_list(&vec);
        }
    }
    let vec = vec![trimmed.to_string()];
    normalize_tags_list(&vec)
}

pub fn normalize_notes(raw: &str) -> String {
    raw.trim().chars().take(2000).collect()
}

pub fn normalize_subtasks_list(input: &[SubtaskItem]) -> (Vec<SubtaskItem>, String) {
    let mut result: Vec<SubtaskItem> = Vec::new();
    for (idx, item) in input.iter().enumerate() {
        let title: String = item.title.trim().chars().take(200).collect();
        if title.is_empty() {
            continue;
        }
        let id = if item.id.trim().is_empty() {
            format!("st-{}", idx + 1)
        } else {
            item.id.trim().chars().take(64).collect()
        };
        result.push(SubtaskItem {
            id,
            title,
            done: item.done,
        });
        if result.len() >= 20 {
            break;
        }
    }
    let json = serde_json::to_string(&result).unwrap_or_else(|_| "[]".to_string());
    (result, json)
}

pub fn parse_subtasks_input(raw: &str) -> (Vec<SubtaskItem>, String) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return (Vec::new(), "[]".to_string());
    }
    if trimmed.starts_with('[') {
        if let Ok(items) = serde_json::from_str::<Vec<SubtaskItem>>(trimmed) {
            return normalize_subtasks_list(&items);
        }
    }
    let items: Vec<SubtaskItem> = trimmed
        .lines()
        .enumerate()
        .filter_map(|(i, line)| {
            let line = line.trim();
            if line.is_empty() {
                return None;
            }
            let (done, rest) = if let Some(s) = line
                .strip_prefix("[x]")
                .or_else(|| line.strip_prefix("[X]"))
            {
                (true, s.trim())
            } else if let Some(s) = line.strip_prefix("[ ]") {
                (false, s.trim())
            } else if let Some(s) = line
                .strip_prefix("- [x]")
                .or_else(|| line.strip_prefix("- [X]"))
            {
                (true, s.trim())
            } else if let Some(s) = line.strip_prefix("- [ ]") {
                (false, s.trim())
            } else {
                (false, line.trim_start_matches(['-', '*', ' ']))
            };
            (!rest.is_empty()).then(|| SubtaskItem {
                id: format!("st-{}", i + 1),
                title: rest.to_string(),
                done,
            })
        })
        .collect();
    normalize_subtasks_list(&items)
}

pub fn next_occurrence_utc(
    current_due_at: Option<&str>,
    recurrence: Recurrence,
    tz_offset_minutes: i32,
    now_utc: DateTime<Utc>,
) -> Option<String> {
    if recurrence == Recurrence::None {
        return None;
    }
    let anchor_utc = current_due_at
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or(now_utc);

    let clamped = tz_offset_minutes.clamp(-840, 840) as i64;
    let offset_dur = Duration::minutes(clamped);
    let local_naive = (anchor_utc - offset_dur).naive_utc();

    let next_local = match recurrence {
        Recurrence::Daily => local_naive + Duration::days(1),
        Recurrence::Weekly => local_naive + Duration::days(7),
        Recurrence::Monthly => {
            let next_date = local_naive
                .date()
                .checked_add_months(Months::new(1))
                .unwrap_or(local_naive.date() + Duration::days(30));
            next_date.and_time(local_naive.time())
        }
        Recurrence::None => return None,
    };

    Some(format_iso_utc(
        Utc.from_utc_datetime(&(next_local + offset_dur)),
    ))
}

/// Parses either RFC3339 UTC timestamp or local HTML `datetime-local` (`YYYY-MM-DDTHH:MM`)
/// into canonical UTC ISO-8601 (`...Z`).
pub fn parse_due_at_to_utc(raw: Option<&str>, tz_offset_minutes: i32) -> Option<String> {
    let trimmed = raw?.trim();
    if trimmed.is_empty() {
        return None;
    }

    if let Ok(dt) = DateTime::parse_from_rfc3339(trimmed) {
        return Some(format_iso_utc(dt.with_timezone(&Utc)));
    }

    let clamped = tz_offset_minutes.clamp(-840, 840) as i64;
    let offset_dur = Duration::minutes(clamped);

    for fmt in ["%Y-%m-%dT%H:%M:%S", "%Y-%m-%dT%H:%M", "%Y-%m-%d %H:%M"] {
        if let Ok(naive) = NaiveDateTime::parse_from_str(trimmed, fmt) {
            let utc_naive = naive + offset_dur;
            return Some(format_iso_utc(Utc.from_utc_datetime(&utc_naive)));
        }
    }

    if let Ok(date) = chrono::NaiveDate::parse_from_str(trimmed, "%Y-%m-%d") {
        let local_end = date.and_time(NaiveTime::from_hms_opt(23, 59, 0)?);
        let utc_naive = local_end + offset_dur;
        return Some(format_iso_utc(Utc.from_utc_datetime(&utc_naive)));
    }

    None
}

pub fn format_due_input_local(iso_utc: Option<&str>, tz_offset_minutes: i32) -> String {
    let Some(raw) = iso_utc else {
        return String::new();
    };
    let clamped = tz_offset_minutes.clamp(-840, 840) as i64;
    match DateTime::parse_from_rfc3339(raw) {
        Ok(dt) => {
            let local = dt.with_timezone(&Utc) - Duration::minutes(clamped);
            local.format("%Y-%m-%dT%H:%M").to_string()
        }
        Err(_) => String::new(),
    }
}

pub fn is_task_overdue(due_at: Option<&str>, status: &str, now_utc: DateTime<Utc>) -> bool {
    if status == "complete" {
        return false;
    }
    let Some(raw) = due_at else {
        return false;
    };
    DateTime::parse_from_rfc3339(raw)
        .map(|dt| dt.with_timezone(&Utc) < now_utc)
        .unwrap_or(false)
}

/// Computes the inclusive UTC start timestamp (ISO-8601 `...Z`) for created_at-based filters
/// (`Today`, `Week`, `Month`) using JavaScript's `Date.getTimezoneOffset()` convention (`UTC - local`).
pub fn date_filter_start_iso(
    filter: DateFilter,
    now_utc: DateTime<Utc>,
    tz_offset_minutes: i32,
) -> Option<String> {
    match filter {
        DateFilter::Unscheduled | DateFilter::All | DateFilter::Overdue | DateFilter::Upcoming => {
            return None
        }
        DateFilter::Today | DateFilter::CreatedToday | DateFilter::Week | DateFilter::Month => {}
    }

    let clamped_offset = tz_offset_minutes.clamp(-840, 840) as i64;
    let offset_dur = Duration::minutes(clamped_offset);

    let local_dt = (now_utc - offset_dur).naive_utc();
    let local_date = local_dt.date();

    let start_local_date = match filter {
        DateFilter::Today | DateFilter::CreatedToday => local_date,
        DateFilter::Week => {
            let days_from_monday = local_date.weekday().num_days_from_monday() as i64;
            local_date - Duration::days(days_from_monday)
        }
        DateFilter::Month => local_date.with_day(1).unwrap_or(local_date),
        DateFilter::Unscheduled | DateFilter::All | DateFilter::Overdue | DateFilter::Upcoming => {
            return None
        }
    };

    let start_local_dt = start_local_date.and_time(NaiveTime::MIN);
    let start_utc_naive = start_local_dt + offset_dur;
    let start_utc = Utc.from_utc_datetime(&start_utc_naive);
    Some(format_iso_utc(start_utc))
}

pub fn format_iso_utc(dt: DateTime<Utc>) -> String {
    dt.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()
}

pub fn format_local_display(iso_utc: &str, tz_offset_minutes: i32) -> String {
    let clamped_offset = tz_offset_minutes.clamp(-840, 840) as i64;
    match DateTime::parse_from_rfc3339(iso_utc) {
        Ok(dt) => {
            let local = dt.with_timezone(&Utc) - Duration::minutes(clamped_offset);
            local.format("%d/%m/%Y %H:%M").to_string()
        }
        Err(_) => iso_utc.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn today_start_in_gmt_plus_7() {
        let now = Utc.with_ymd_and_hms(2026, 12, 25, 18, 0, 0).unwrap();
        let start = date_filter_start_iso(DateFilter::Today, now, -420).unwrap();
        assert_eq!(start, "2026-12-25T17:00:00.000Z");
    }

    #[test]
    fn week_start_monday_in_gmt_plus_7() {
        let now = Utc.with_ymd_and_hms(2026, 12, 25, 10, 0, 0).unwrap();
        let start = date_filter_start_iso(DateFilter::Week, now, -420).unwrap();
        assert_eq!(start, "2026-12-20T17:00:00.000Z");
    }

    #[test]
    fn month_start_in_gmt_plus_7() {
        let now = Utc.with_ymd_and_hms(2026, 12, 1, 0, 30, 0).unwrap();
        let start = date_filter_start_iso(DateFilter::Month, now, -420).unwrap();
        assert_eq!(start, "2026-11-30T17:00:00.000Z");
    }

    #[test]
    fn all_filter_returns_none() {
        let now = Utc.with_ymd_and_hms(2026, 12, 25, 10, 0, 0).unwrap();
        assert!(date_filter_start_iso(DateFilter::All, now, -420).is_none());
    }

    #[test]
    fn parses_tags_and_dedups_cleanly() {
        let (tags, json) = parse_tags_input(" #work, Urgent , work, , study ");
        assert_eq!(tags, vec!["work", "Urgent", "study"]);
        assert_eq!(json, r#"["work","Urgent","study"]"#);
    }

    #[test]
    fn parses_local_datetime_to_utc() {
        let utc = parse_due_at_to_utc(Some("2026-12-26T09:30"), -420).unwrap();
        assert_eq!(utc, "2026-12-26T02:30:00.000Z");
        assert_eq!(format_due_input_local(Some(&utc), -420), "2026-12-26T09:30");
    }

    #[test]
    fn advances_recurring_due_dates_cleanly() {
        let jan31 = Utc.with_ymd_and_hms(2026, 1, 31, 2, 0, 0).unwrap();
        let next_m = next_occurrence_utc(
            Some("2026-01-31T02:00:00.000Z"),
            Recurrence::Monthly,
            -420,
            jan31,
        )
        .unwrap();
        assert_eq!(next_m, "2026-02-28T02:00:00.000Z");

        let next_d = next_occurrence_utc(
            Some("2026-01-31T02:00:00.000Z"),
            Recurrence::Daily,
            -420,
            jan31,
        )
        .unwrap();
        assert_eq!(next_d, "2026-02-01T02:00:00.000Z");
    }

    #[test]
    fn parses_subtasks_from_lines_and_json() {
        let (items, _) = parse_subtasks_input("- [x] Mua vé\n[ ] Đặt phòng\nChuẩn bị hành lý");
        assert_eq!(items.len(), 3);
        assert!(items[0].done);
        assert!(!items[1].done);
        assert_eq!(items[2].title, "Chuẩn bị hành lý");
    }
}
