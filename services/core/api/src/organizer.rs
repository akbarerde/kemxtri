//! The organizer dashboard's API: profiles, published prices and quotes, on
//! PostgreSQL through the `kemxtri-organizer` module.

pub mod documents;
mod inspect;
mod onboarding;
mod review;
mod verification;
mod web;
pub(crate) use web::{latest_prices, quote_items_valid};

use crate::config::Config;
use axum::{
    Json, Router,
    extract::DefaultBodyLimit,
    http::{HeaderValue, StatusCode, header},
    response::Response,
    routing::{any, get, post, put},
};
use kemxtri_kernel::work_calendar::PilotWorkCalendar;
use kemxtri_postgres::Pool;
use serde_json::json;
use std::sync::Arc;

type Error = (StatusCode, Json<serde_json::Value>);
type Reply = Result<Response, Error>;

#[derive(Clone)]
struct Organizer {
    pool: Pool,
    site: Arc<crate::config::Site>,
    max_document_bytes: usize,
    /// Review deadlines count business days on this calendar (WIB).
    calendar: Arc<PilotWorkCalendar>,
}

/// Review rounds are due three business days after a complete submission.
const REVIEW_BUSINESS_DAYS: u32 = 3;

/// The deadline of a round submitted at `at_ms` (Unix milliseconds), on the pilot
/// work calendar in WIB, or `None` beyond the calendar's range.
pub fn review_due_ms(calendar: &PilotWorkCalendar, at_ms: i64) -> Option<i64> {
    let event =
        time::OffsetDateTime::from_unix_timestamp_nanos(i128::from(at_ms) * 1_000_000).ok()?;
    let due = calendar.due_at(event, REVIEW_BUSINESS_DAYS)?;
    i64::try_from(due.unix_timestamp_nanos() / 1_000_000).ok()
}

pub fn router(pool: Pool, config: &Config) -> Router {
    let state = Organizer {
        pool,
        site: Arc::new(config.sites.organizer.clone()),
        max_document_bytes: config.organizer_document_max_bytes,
        calendar: Arc::new(PilotWorkCalendar::new(
            config.organizer_holidays.iter().copied(),
        )),
    };
    let max_upload = config.organizer_document_max_bytes + 1;
    Router::new()
        // Console builds from before hub stage 5 still sync with these paths.
        .route("/api/console/{*path}", any(update_console))
        .route("/api/organizer/prices", get(web::prices))
        .route("/api/organizer/quote", post(web::quote))
        .route("/api/organizer/contact", get(web::contact))
        .route(
            "/api/organizer/profile",
            get(web::profile).post(web::save_profile),
        )
        .route(
            "/api/organizer/language",
            get(web::language).post(web::set_language),
        )
        .route(
            "/api/v1/organizers",
            get(onboarding::list).post(onboarding::start),
        )
        .route(
            "/v1/organizers",
            get(onboarding::list).post(onboarding::start),
        )
        .route(
            "/api/v1/organizers/{organizer}/verification",
            get(verification::read).patch(verification::save),
        )
        .route(
            "/api/v1/organizers/{organizer}/submit-verification",
            post(verification::submit),
        )
        .route(
            "/api/v1/organizers/{organizer}/verification/documents/{document}",
            get(verification::download).layer(DefaultBodyLimit::max(1024)),
        )
        .route("/api/v1/organizer-verification/queue", get(review::list))
        .route(
            "/api/v1/organizer-verification/reviewers",
            get(review::reviewers),
        )
        .route(
            "/api/v1/organizer-verification/applications/{application}/rounds/{round}/reviewer",
            put(review::assign),
        )
        .route(
            "/api/v1/organizer-verification/applications/{application}/rounds/{round}/decision",
            post(review::decide),
        )
        .route(
            "/api/v1/organizer-verification/applications/{application}/documents/{document}",
            get(review::proof).layer(DefaultBodyLimit::max(1024)),
        )
        .layer(DefaultBodyLimit::max(1024 * 1024))
        // A proof may be larger than a form. Only this route accepts a larger body,
        // and a file one byte over the limit is still refused by its size.
        .route(
            "/api/v1/organizers/{organizer}/verification/documents/{document}",
            put(verification::upload).layer(DefaultBodyLimit::max(max_upload)),
        )
        .layer(axum::middleware::map_response(
            |mut response: Response| async move {
                response
                    .headers_mut()
                    .entry(header::CACHE_CONTROL)
                    .or_insert(HeaderValue::from_static("no-store"));
                response
            },
        ))
        .with_state(state)
}

fn internal(err: impl std::fmt::Display) -> Error {
    eprintln!("Organizer operation failed: {err}");
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(json!({"error":"database"})),
    )
}

fn invalid() -> Error {
    (
        StatusCode::UNPROCESSABLE_ENTITY,
        Json(json!({"key":"error.organizer.invalidRequest","params":{}})),
    )
}

/// Old Console builds still call the device-token sync; the server no longer
/// has it, and Console now publishes prices over RPC.
async fn update_console() -> Error {
    (
        StatusCode::GONE,
        Json(json!({"key":"error.organizer.updateConsole","params":{}})),
    )
}

#[cfg(test)]
mod tests {
    use time::{Date, Month, UtcOffset};

    use super::*;

    fn ms(day: u8, hour: u8) -> i64 {
        Date::from_calendar_date(2026, Month::July, day)
            .unwrap()
            .with_hms(hour, 0, 0)
            .unwrap()
            .assume_offset(UtcOffset::from_hms(7, 0, 0).unwrap())
            .unix_timestamp()
            * 1000
    }

    #[test]
    fn review_is_due_three_business_days_later_at_the_same_wib_time() {
        let plain = PilotWorkCalendar::new([]);
        // Friday 20:00 WIB is due Wednesday 20:00 WIB, outside service hours too.
        assert_eq!(review_due_ms(&plain, ms(3, 20)), Some(ms(8, 20)));
        // With Monday off (collective leave) the third business day is Thursday.
        let leave =
            PilotWorkCalendar::new([Date::from_calendar_date(2026, Month::July, 6).unwrap()]);
        assert_eq!(review_due_ms(&leave, ms(3, 20)), Some(ms(9, 20)));
        // An instant the calendar cannot represent has no deadline.
        assert_eq!(review_due_ms(&plain, i64::MAX), None);
    }
}
