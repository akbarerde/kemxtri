use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use kemxtri_kernel::clock::{Clock, SystemClock};
use kemxtri_organizer::{Organizer as Organizers, OrganizerError, ProfileInput};
use kemxtri_organizer_core::price::{PriceItem, PriceTable, price_order};
use kemxtri_postgres::{Audit, Tx, error::CommandError, run};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{Error, Organizer, Reply, internal, invalid};
use crate::{
    auth::{authenticate, cookie},
    config::optional,
    rpc::{Actor, UserKind},
};

pub(super) async fn prices(State(organizer): State<Organizer>) -> Reply {
    let table = run(&organizer.pool, latest_prices).await.map_err(failed)?;
    Ok(Json(table).into_response())
}

pub(super) async fn quote(
    State(organizer): State<Organizer>,
    Json(items): Json<Vec<PriceItem>>,
) -> Reply {
    if !quote_items_valid(&items) {
        return Err(invalid());
    }
    let table = run(&organizer.pool, latest_prices).await.map_err(failed)?;
    let Some(table) = table else {
        return Ok(Json(json!({"ok":false,"key":"products.empty","params":{}})).into_response());
    };
    Ok(match price_order(&table, &items, 0) {
        Ok(quote) => Json(json!({"ok":true,"quote":quote})).into_response(),
        Err(error) => crate::error::ApiError::from(error).into_response(),
    })
}

pub(crate) fn quote_items_valid(items: &[PriceItem]) -> bool {
    (1..=20).contains(&items.len())
        && items
            .iter()
            .all(|item| !item.material.is_empty() && item.material.chars().count() <= 80)
}

/// The newest published price table. Visitors read it without signing in, so
/// the module's audit names the site, not a user (a read writes nothing).
pub(crate) fn latest_prices(tx: &Tx<'_>) -> Result<Option<PriceTable>, CommandError> {
    let clock = SystemClock;
    let audit = Audit::new("organizer-site", clock.now_unix_ms());
    Ok(Organizers::new(tx, &clock, &audit).latest_published()?)
}

pub(super) async fn contact() -> Json<Value> {
    Json(
        json!({"email":optional("CONTACT_EMAIL"),"phone":optional("CONTACT_PHONE"),"address":optional("CONTACT_ADDRESS")}),
    )
}

/// The signed-in organizer, or `None` for a visitor without a valid session.
/// Platform staff count as signed out here, so they never get an organizer
/// profile. A buyer may have one: it holds the contact details that prefill a
/// first application.
fn session(
    tx: &Tx<'_>,
    headers: &HeaderMap,
    cookie_name: &str,
) -> Result<Option<Actor>, CommandError> {
    match authenticate(tx, headers, cookie_name) {
        Ok(actor)
            if matches!(
                actor.kind,
                UserKind::Organizer | UserKind::OrganizerStaff | UserKind::Attendee
            ) =>
        {
            Ok(Some(actor))
        }
        Ok(_) => Ok(None),
        Err(CommandError::Unauthorized { .. }) => Ok(None),
        Err(error) => Err(error),
    }
}

/// Runs `f` with the module on the transaction, writing as `actor`.
fn organizers<T>(
    tx: &Tx<'_>,
    actor: &Actor,
    f: impl FnOnce(&Organizers<'_, '_>) -> Result<T, OrganizerError>,
) -> Result<T, CommandError> {
    let clock = SystemClock;
    let audit = Audit::new(actor.user_id.clone(), clock.now_unix_ms());
    audit.set_context(tx, "legacy_organizer_profile")?;
    Ok(f(&Organizers::new(tx, &clock, &audit))?)
}

/// The response for a command that failed.
pub(super) fn failed(error: CommandError) -> Error {
    match error {
        CommandError::Validation { .. } => invalid(),
        CommandError::Conflict { .. } => (
            StatusCode::CONFLICT,
            Json(json!({"key":"error.conflict","params":{}})),
        ),
        CommandError::Unauthorized { .. } => unauthorized(),
        CommandError::Forbidden { .. } => (
            StatusCode::FORBIDDEN,
            Json(json!({"key":"error.auth.forbidden","params":{}})),
        ),
        error => internal(error),
    }
}

fn unauthorized() -> Error {
    (StatusCode::UNAUTHORIZED, Json(json!({"error":"session"})))
}

pub(super) fn same_origin(organizer: &Organizer, headers: &HeaderMap) -> Result<(), Error> {
    if headers
        .get(header::ORIGIN)
        .is_some_and(|origin| origin.as_bytes() == organizer.site.origin.as_bytes())
    {
        Ok(())
    } else {
        Err((StatusCode::FORBIDDEN, Json(json!({"error":"origin"}))))
    }
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Profile {
    name: String,
    contact_person: String,
    phone: String,
    address: String,
    city: String,
    postal_code: String,
    tax_id: String,
    language: String,
    /// The save count the editor loaded; a save from an older one is refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    version: Option<f64>,
}

fn default_language(headers: &HeaderMap) -> String {
    cookie(headers, "lang")
        .filter(|lang| *lang == "en")
        .unwrap_or("id")
        .to_owned()
}

pub(super) async fn profile(State(organizer): State<Organizer>, headers: HeaderMap) -> Reply {
    let language = default_language(&headers);
    let cookie_name = organizer.site.cookie_name("kemxtri");
    let profile = run(&organizer.pool, move |tx| {
        let actor = session(tx, &headers, &cookie_name)?.ok_or_else(CommandError::signed_out)?;
        let profile = organizers(tx, &actor, |organizers| {
            organizers.profile(&actor.name, &language)
        })?;
        Ok(Profile {
            name: profile.name,
            contact_person: profile.contact_person,
            phone: profile.phone,
            address: profile.address,
            city: profile.city,
            postal_code: profile.postal_code,
            tax_id: profile.tax_id,
            language: profile.language,
            version: Some(profile.version as f64),
        })
    })
    .await
    .map_err(failed)?;
    Ok(Json(profile).into_response())
}

fn language_cookie(organizer: &Organizer, lang: &str) -> Response {
    let secure = if organizer.site.secure {
        "; Secure"
    } else {
        ""
    };
    (
        StatusCode::NO_CONTENT,
        [(
            header::SET_COOKIE,
            format!("lang={lang}; Path=/; Max-Age=31536000; SameSite=Lax{secure}"),
        )],
    )
        .into_response()
}

pub(super) async fn save_profile(
    State(organizer): State<Organizer>,
    headers: HeaderMap,
    Json(input): Json<Profile>,
) -> Reply {
    same_origin(&organizer, &headers)?;
    let response = language_cookie(&organizer, &input.language);
    let cookie_name = organizer.site.cookie_name("kemxtri");
    run(&organizer.pool, move |tx| {
        let actor = session(tx, &headers, &cookie_name)?.ok_or_else(CommandError::signed_out)?;
        organizers(tx, &actor, |organizers| {
            organizers.save_profile(
                ProfileInput {
                    name: input.name,
                    contact_person: input.contact_person,
                    phone: input.phone,
                    address: input.address,
                    city: input.city,
                    postal_code: input.postal_code,
                    tax_id: input.tax_id,
                    language: input.language,
                },
                input.version,
            )
        })
    })
    .await
    .map_err(failed)?;
    Ok(response)
}

pub(super) async fn language(State(organizer): State<Organizer>, headers: HeaderMap) -> Reply {
    let fallback = default_language(&headers);
    let cookie_name = organizer.site.cookie_name("kemxtri");
    let value = run(&organizer.pool, move |tx| {
        let Some(actor) = session(tx, &headers, &cookie_name)? else {
            return Ok(fallback);
        };
        let stored = organizers(tx, &actor, |organizers| organizers.stored_language())?;
        Ok(stored.unwrap_or(fallback))
    })
    .await
    .map_err(failed)?;
    Ok(Json(value).into_response())
}

pub(super) async fn set_language(
    State(organizer): State<Organizer>,
    headers: HeaderMap,
    Json(value): Json<String>,
) -> Reply {
    same_origin(&organizer, &headers)?;
    if !matches!(value.as_str(), "id" | "en") {
        return Err(invalid());
    }
    let response = language_cookie(&organizer, &value);
    let cookie_name = organizer.site.cookie_name("kemxtri");
    run(&organizer.pool, move |tx| {
        if let Some(actor) = session(tx, &headers, &cookie_name)? {
            organizers(tx, &actor, |organizers| organizers.set_language(&value))?;
        }
        Ok(())
    })
    .await
    .map_err(failed)?;
    Ok(response)
}
