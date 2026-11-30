//! Export History and the Code Registry: runs and issued codes, with the
//! names of their projects and wristbands. Runs go with their wristband;
//! codes stay (retired) after it, so a code's names are `None` once deleted.

use std::collections::HashMap;

use kemxtri_dataset::{CodeSourceDto, CodeStatusDto, CodeTotalsDto, Datasets};
use kemxtri_export::{Exports, ScopeDto};
use kemxtri_kernel::clock::SystemClock;
use kemxtri_projects::Projects;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::error::CommandError;
use crate::server_link::{Failure, Link};
use crate::state::AppState;

/// Search results shown at most.
const SEARCH_LIMIT: u32 = 50;

/// A run with its names.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct HistoryRunDto {
    pub id: String,
    pub wristband_id: String,
    pub project_id: String,
    pub wristband_name: String,
    pub project_name: String,
    pub scope: ScopeDto,
    pub first_row: u32,
    pub last_row: u32,
    pub first_sheet: u32,
    pub last_sheet: u32,
    pub generated_at_ms: f64,
}

/// An issued code with its names.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CodeMatchDto {
    pub code: String,
    pub status: CodeStatusDto,
    pub source: CodeSourceDto,
    /// Its row in the wristband's data, while active.
    pub row: Option<u32>,
    pub issued_at_ms: f64,
    pub retired_at_ms: Option<f64>,
    pub wristband_id: String,
    pub project_id: String,
    pub wristband_name: Option<String>,
    pub project_name: Option<String>,
}

/// Codes found by a search.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CodeSearchDto {
    pub matches: Vec<CodeMatchDto>,
    /// More codes matched than are shown.
    pub more: bool,
}

/// Project and wristband names by ID.
struct Names {
    projects: HashMap<String, String>,
    wristbands: HashMap<String, String>,
}

fn names(conn: &Connection) -> Result<Names, CommandError> {
    let projects = Projects::new(conn, &SystemClock);
    Ok(Names {
        projects: projects
            .list_projects()?
            .into_iter()
            .map(|p| (p.id, p.name))
            .collect(),
        wristbands: projects
            .list_wristbands(None)?
            .into_iter()
            .map(|w| (w.id, w.name))
            .collect(),
    })
}

/// Every run, newest first. Deleting a wristband removes its runs, and
/// startup sweeps the ones older data left, so each run has its names.
pub fn export_history(state: &AppState) -> Result<Vec<HistoryRunDto>, CommandError> {
    let conn = state.lock_db()?;
    let names = names(&conn)?;
    Ok(Exports::new(&conn, &SystemClock)
        .all_runs()?
        .into_iter()
        .filter_map(|run| {
            Some(HistoryRunDto {
                wristband_name: names.wristbands.get(&run.wristband_id)?.clone(),
                project_name: names.projects.get(&run.project_id)?.clone(),
                id: run.id,
                wristband_id: run.wristband_id,
                project_id: run.project_id,
                scope: run.scope,
                first_row: run.first_row,
                last_row: run.last_row,
                first_sheet: run.first_sheet,
                last_sheet: run.last_sheet,
                generated_at_ms: run.generated_at_ms,
            })
        })
        .collect())
}

fn online_registry(
    state: &AppState,
    command: &str,
    args: Value,
) -> Result<Option<Value>, CommandError> {
    let Ok(link) = Link::open(state) else {
        return Ok(None);
    };
    match link.attempt(command, args, None) {
        Ok(reply) => Ok(Some(reply)),
        Err(Failure::Retry(_)) => Ok(None),
        Err(Failure::Refused(error) | Failure::Locked(error)) => Err(error),
    }
}

/// Registry codes containing `query`, at most [`SEARCH_LIMIT`].
pub fn search_codes(state: &AppState, query: &str) -> Result<CodeSearchDto, CommandError> {
    let reply = online_registry(
        state,
        "codes_search",
        json!({ "needle": query, "limit": SEARCH_LIMIT }),
    )?;
    let conn = state.lock_db()?;
    let datasets = Datasets::new(&conn, &SystemClock);
    if let Some(reply) = reply {
        let mut found: CodeSearchDto = serde_json::from_value(reply)
            .map_err(|error| CommandError::database(error.to_string()))?;
        for code in &mut found.matches {
            if code.status == CodeStatusDto::Active {
                code.row = datasets.code_row(&code.wristband_id, &code.code)?;
            }
        }
        return Ok(found);
    }
    let found = datasets.search_codes(query, SEARCH_LIMIT)?;
    let names = names(&conn)?;
    Ok(CodeSearchDto {
        more: found.more,
        matches: found
            .matches
            .into_iter()
            .map(|code| CodeMatchDto {
                wristband_name: names.wristbands.get(&code.wristband_id).cloned(),
                project_name: names.projects.get(&code.project_id).cloned(),
                code: code.code,
                status: code.status,
                source: code.source,
                row: code.row,
                issued_at_ms: code.issued_at_ms,
                retired_at_ms: code.retired_at_ms,
                wristband_id: code.wristband_id,
                project_id: code.project_id,
            })
            .collect(),
    })
}

/// Active and retired UIDs.
pub fn code_totals(state: &AppState) -> Result<CodeTotalsDto, CommandError> {
    if let Some(reply) = online_registry(state, "codes_counts", json!({}))? {
        return serde_json::from_value(reply)
            .map_err(|error| CommandError::database(error.to_string()));
    }
    let conn = state.lock_db()?;
    Ok(Datasets::new(&conn, &SystemClock).code_totals()?)
}
