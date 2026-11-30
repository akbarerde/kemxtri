use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use kemxtri_kernel::clock::{Clock, SystemClock};
use kemxtri_organizer_core::price::{PriceItem, price_order};
use kemxtri_postgres::{error::CommandError, run};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{Error, Organizer, Reply, blocking, internal, invalid, latest, open};
use crate::{
    auth::{authenticate, cookie},
    config::optional,
    rpc::Actor,
};

pub(super) async fn prices(State(organizer): State<Organizer>) -> Reply {
    let table = blocking(move || latest(&open(&organizer.data)?)).await?;
    Ok(Json(table).into_response())
}

pub(super) async fn quote(
    State(organizer): State<Organizer>,
    Json(items): Json<Vec<PriceItem>>,
) -> Reply {
    if !(1..=20).contains(&items.len())
        || items
            .iter()
            .any(|item| item.material.is_empty() || item.material.chars().count() > 80)
    {
        return Err(invalid());
    }
    blocking(move || {
        let Some(table) = latest(&open(&organizer.data)?)? else {
            return Ok(Json(json!({"ok":false,"key":"products.empty","params":{}})).into_response());
        };
        Ok(match price_order(&table, &items, 0) {
            Ok(quote) => Json(json!({"ok":true,"quote":quote})).into_response(),
            Err(error) => crate::error::ApiError::from(error).into_response(),
        })
    })
    .await
}

pub(super) async fn contact() -> Json<Value> {
    Json(
        json!({"email":optional("CONTACT_EMAIL"),"phone":optional("CONTACT_PHONE"),"address":optional("CONTACT_ADDRESS")}),
    )
}

async fn current(organizer: &Organizer, headers: HeaderMap) -> Result<Option<Actor>, Error> {
    let cookie_name = organizer.site.cookie_name("kemxtri");
    run(&organizer.pool, move |tx| {
        match authenticate(tx, &headers, &cookie_name) {
            Ok(actor) => Ok(Some(actor)),
            Err(CommandError::Unauthorized { .. }) => Ok(None),
            Err(error) => Err(error),
        }
    })
    .await
    .map_err(internal)
}

async fn required(organizer: &Organizer, headers: HeaderMap) -> Result<Actor, Error> {
    current(organizer, headers)
        .await?
        .ok_or((StatusCode::UNAUTHORIZED, Json(json!({"error":"session"}))))
}

fn same_origin(organizer: &Organizer, headers: &HeaderMap) -> Result<(), Error> {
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
}

fn default_language(headers: &HeaderMap) -> String {
    cookie(headers, "lang")
        .filter(|lang| *lang == "en")
        .unwrap_or("id")
        .to_owned()
}

fn stored_language(db: &Connection, id: &str) -> rusqlite::Result<Option<String>> {
    db.query_row(
        "SELECT language FROM profiles WHERE user_id=?",
        [id],
        |row| row.get(0),
    )
    .optional()
}

pub(super) async fn profile(State(organizer): State<Organizer>, headers: HeaderMap) -> Reply {
    let language = default_language(&headers);
    let actor = required(&organizer, headers).await?;
    let result=blocking(move || {
        let db=open(&organizer.data)?;
        Ok(db.query_row("SELECT name,contact_person,phone,address,city,postal_code,tax_id,language FROM profiles WHERE user_id=?",
            [&actor.user_id],|row| Ok(Profile{name:row.get(0)?,contact_person:row.get(1)?,phone:row.get(2)?,address:row.get(3)?,city:row.get(4)?,postal_code:row.get(5)?,tax_id:row.get(6)?,language:row.get(7)?}))
            .optional()?.unwrap_or(Profile {name:actor.name,contact_person:String::new(),phone:String::new(),address:String::new(),city:String::new(),postal_code:String::new(),tax_id:String::new(),language}))
    }).await?;
    Ok(Json(result).into_response())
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
    Json(mut input): Json<Profile>,
) -> Reply {
    same_origin(&organizer, &headers)?;
    let actor = required(&organizer, headers).await?;
    for (value, max) in [
        (&mut input.name, 80),
        (&mut input.contact_person, 60),
        (&mut input.phone, 30),
        (&mut input.address, 240),
        (&mut input.city, 60),
        (&mut input.postal_code, 5),
        (&mut input.tax_id, 30),
    ] {
        *value = value.trim().to_owned();
        if value.chars().count() > max {
            return Err(invalid());
        }
    }
    if input.name.is_empty()
        || input.phone.is_empty()
        || !matches!(input.language.as_str(), "id" | "en")
        || !input.postal_code.is_empty()
            && (input.postal_code.len() != 5
                || !input.postal_code.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(invalid());
    }
    let response = language_cookie(&organizer, &input.language);
    blocking(move || {
        open(&organizer.data)?.execute("INSERT INTO profiles(user_id,name,contact_person,phone,address,city,postal_code,tax_id,language,updated_at_ms)
            VALUES (?,?,?,?,?,?,?,?,?,?) ON CONFLICT(user_id) DO UPDATE SET name=excluded.name,contact_person=excluded.contact_person,
            phone=excluded.phone,address=excluded.address,city=excluded.city,postal_code=excluded.postal_code,tax_id=excluded.tax_id,
            language=excluded.language,updated_at_ms=excluded.updated_at_ms",
            params![actor.user_id,input.name,input.contact_person,input.phone,input.address,input.city,input.postal_code,input.tax_id,input.language,SystemClock.now_unix_ms()])?;
        Ok(())
    }).await?;
    Ok(response)
}

pub(super) async fn language(State(organizer): State<Organizer>, headers: HeaderMap) -> Reply {
    let fallback = default_language(&headers);
    let value = if let Some(actor) = current(&organizer, headers).await? {
        blocking(move || {
            Ok(stored_language(&open(&organizer.data)?, &actor.user_id)?.unwrap_or(fallback))
        })
        .await?
    } else {
        fallback
    };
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
    if let Some(actor) = current(&organizer, headers).await? {
        blocking(move || {
            open(&organizer.data)?.execute(
                "UPDATE profiles SET language=?,updated_at_ms=? WHERE user_id=?",
                params![value, SystemClock.now_unix_ms(), actor.user_id],
            )?;
            Ok(())
        })
        .await?;
    }
    Ok(response)
}
