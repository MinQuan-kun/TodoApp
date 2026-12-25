use chrono::{DateTime, Datelike, Duration, NaiveTime, TimeZone, Utc};
use serde::{Deserialize, Serialize};

pub const PAGE_LIMIT: usize = 4;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserRow {
    pub id: String,
    pub username: String,
    pub email: String,
    pub password_hash: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthUser {
    pub id: String,
    pub username: String,
    pub email: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskRow {
    pub id: String,
    pub user_id: String,
    pub title: String,
    pub status: String,
    pub completed_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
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
    Week,
    Month,
    All,
}

impl DateFilter {
    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "week" => Self::Week,
            "month" => Self::Month,
            "all" => Self::All,
            _ => Self::Today,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Today => "today",
            Self::Week => "week",
            Self::Month => "month",
            Self::All => "all",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Today => "Hôm nay",
            Self::Week => "Tuần này",
            Self::Month => "Tháng này",
            Self::All => "Tất cả",
        }
    }
}

/// Computes the inclusive UTC start timestamp (ISO-8601 `...Z`) for the given date filter
/// using JavaScript's `Date.getTimezoneOffset()` convention (`UTC - local` in minutes, e.g. `-420` for GMT+7).
pub fn date_filter_start_iso(
    filter: DateFilter,
    now_utc: DateTime<Utc>,
    tz_offset_minutes: i32,
) -> Option<String> {
    if filter == DateFilter::All {
        return None;
    }

    // Clamp to valid timezone offset range (-14h to +14h)
    let clamped_offset = tz_offset_minutes.clamp(-840, 840) as i64;
    let offset_dur = Duration::minutes(clamped_offset);

    // local = utc - tz_offset (since JS tz_offset = utc - local)
    let local_dt = (now_utc - offset_dur).naive_utc();
    let local_date = local_dt.date();

    let start_local_date = match filter {
        DateFilter::Today => local_date,
        DateFilter::Week => {
            let days_from_monday = local_date.weekday().num_days_from_monday() as i64;
            local_date - Duration::days(days_from_monday)
        }
        DateFilter::Month => local_date.with_day(1).unwrap_or(local_date),
        DateFilter::All => return None,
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
        // 2026-12-25 18:00:00 UTC == 2026-12-26 01:00:00 GMT+7
        let now = Utc.with_ymd_and_hms(2026, 12, 25, 18, 0, 0).unwrap();
        let start = date_filter_start_iso(DateFilter::Today, now, -420).unwrap();
        // Local midnight 2026-12-26 00:00:00 GMT+7 == 2026-12-25 17:00:00 UTC
        assert_eq!(start, "2026-12-25T17:00:00.000Z");
    }

    #[test]
    fn week_start_monday_in_gmt_plus_7() {
        // 2026-12-25 is Friday; Monday is 2026-12-21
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
}
