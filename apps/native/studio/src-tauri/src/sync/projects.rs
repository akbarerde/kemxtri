//! Shared projects: which projects this PC holds (checked out), which it only
//! shows read-only, and the check-out / check-in of a project's bundle with
//! the server.
//!
//! The state of each project lives in `sync_projects`:
//!
//! - `held`: this PC checked it out and may edit it; otherwise the copy here
//!   is a read-only view of bundle version `read_only_version`.
//! - `base_version`: the server version the held copy started from (a
//!   check-in must be on top of the latest one).
//! - `dirty`: changed since the last check-in.
//! - `conflict_of`: the project this one was split from when its lock was
//!   broken while this PC kept working.
//!
//! A project this PC makes is held from the start and reaches the server
//! with its first check-in.

use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::{Mutex, MutexGuard, TryLockError};
use std::time::{Duration, Instant};

use kemxtri_kernel::clock::SystemClock;
use kemxtri_kernel::message::Message;
use kemxtri_projects::Projects;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

use super::outbox;
use crate::error::CommandError;
use crate::server_link::{self, Failure, Link};
use crate::startup;
use crate::state::AppState;
use crate::workflows::backup::Scratch;
use crate::workflows::project_file;

/// How often a dirty held project is checked in while online.
pub const AUTO_CHECK_IN: Duration = Duration::from_secs(5 * 60);
/// How long closing Studio waits for its check-ins.
const CLOSE_BUDGET: Duration = Duration::from_secs(25);

fn storage(error: rusqlite::Error) -> CommandError {
    CommandError::from(error)
}

/// One open, check-out or check-in at a time: two check-ins of the same
/// project (Done editing while the loop's runs) would both start from the
/// same version, and the second would take the first for someone else's.
static TRANSFER: Mutex<()> = Mutex::new(());

/// Waits for [`TRANSFER`]; with a deadline, only until then.
fn transfer_slot(deadline: Option<Instant>) -> Option<MutexGuard<'static, ()>> {
    let Some(deadline) = deadline else {
        return Some(TRANSFER.lock().unwrap_or_else(|e| e.into_inner()));
    };
    loop {
        match TRANSFER.try_lock() {
            Ok(slot) => return Some(slot),
            Err(TryLockError::Poisoned(slot)) => return Some(slot.into_inner()),
            Err(TryLockError::WouldBlock) if Instant::now() >= deadline => return None,
            Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(100)),
        }
    }
}

/// Set once Studio starts closing (see `lib.rs`).
pub static CLOSING: AtomicBool = AtomicBool::new(false);

// ---- the local state -----------------------------------------------------

#[derive(Debug, Clone)]
pub struct Access {
    pub held: bool,
    pub base_version: i64,
    pub dirty: bool,
    pub read_only_version: Option<i64>,
    pub conflict_of: Option<String>,
}

pub fn get(conn: &Connection, project_id: &str) -> Result<Option<Access>, CommandError> {
    conn.query_row(
        "SELECT held, base_version, dirty, read_only_version, conflict_of
         FROM sync_projects WHERE project_id = ?1",
        [project_id],
        |row| {
            Ok(Access {
                held: row.get::<_, i64>(0)? != 0,
                base_version: row.get(1)?,
                dirty: row.get::<_, i64>(2)? != 0,
                read_only_version: row.get(3)?,
                conflict_of: row.get(4)?,
            })
        },
    )
    .optional()
    .map_err(storage)
}

fn put(conn: &Connection, project_id: &str, access: &Access) -> Result<(), CommandError> {
    conn.execute(
        "INSERT INTO sync_projects (project_id, held, base_version, dirty, read_only_version, conflict_of)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT (project_id) DO UPDATE SET held = excluded.held,
            base_version = excluded.base_version, dirty = excluded.dirty,
            read_only_version = excluded.read_only_version, conflict_of = excluded.conflict_of",
        params![
            project_id,
            access.held,
            access.base_version,
            access.dirty,
            access.read_only_version,
            access.conflict_of
        ],
    )
    .map_err(storage)?;
    Ok(())
}

fn set_dirty(conn: &Connection, project_id: &str, dirty: bool) -> Result<(), CommandError> {
    conn.execute(
        "UPDATE sync_projects SET dirty = ?2 WHERE project_id = ?1",
        params![project_id, dirty],
    )
    .map_err(storage)?;
    Ok(())
}

fn read_only() -> CommandError {
    CommandError::conflict("project", Message::new("error.studio.readOnly"))
}

/// A change to the project is about to be made: refused while the project is
/// a read-only view, otherwise it counts as changed since the last check-in.
/// A project this PC has no state for yet is its own (held, never checked in).
pub fn edit(conn: &Connection, project_id: &str) -> Result<(), CommandError> {
    match get(conn, project_id)? {
        Some(access) if !access.held => Err(read_only()),
        Some(access) if access.dirty => Ok(()),
        Some(_) => set_dirty(conn, project_id, true),
        None => put(
            conn,
            project_id,
            &Access {
                held: true,
                base_version: 0,
                dirty: true,
                read_only_version: None,
                conflict_of: None,
            },
        ),
    }
}

/// [`edit`] for the project the wristband belongs to.
pub fn edit_wristband(conn: &Connection, wristband_id: &str) -> Result<(), CommandError> {
    let project_id = Projects::new(conn, &SystemClock)
        .get_wristband(wristband_id)?
        .project_id;
    edit(conn, &project_id)
}

/// Forgets a deleted project.
pub fn forget(conn: &Connection, project_id: &str) -> Result<(), CommandError> {
    conn.execute(
        "DELETE FROM sync_projects WHERE project_id = ?1",
        [project_id],
    )
    .map_err(storage)?;
    Ok(())
}

/// Every project here has a state: the ones that came before sharing (or
/// from a restore) are this PC's own, never checked in, and the states of
/// projects that are gone are dropped.
pub fn adopt_local(conn: &Connection) -> Result<(), CommandError> {
    let ids: Vec<String> = Projects::new(conn, &SystemClock)
        .list_projects()?
        .into_iter()
        .map(|project| project.id)
        .collect();
    for id in &ids {
        conn.execute(
            "INSERT OR IGNORE INTO sync_projects (project_id, held, base_version, dirty)
             VALUES (?1, 1, 0, 1)",
            [id],
        )
        .map_err(storage)?;
    }
    let known: Vec<String> = {
        let mut statement = conn
            .prepare("SELECT project_id FROM sync_projects")
            .map_err(storage)?;
        statement
            .query_map([], |row| row.get(0))
            .map_err(storage)?
            .collect::<Result<_, _>>()
            .map_err(storage)?
    };
    for id in known.into_iter().filter(|id| !ids.contains(id)) {
        forget(conn, &id)?;
    }
    Ok(())
}

/// A restore put back older contents under this PC's sync state: a
/// read-only view no longer is the version it says (the next open downloads
/// it again), and a held project now differs from its last check-in.
pub fn after_restore(conn: &Connection) -> Result<(), CommandError> {
    conn.execute(
        "UPDATE sync_projects SET read_only_version = NULL WHERE held = 0",
        [],
    )
    .map_err(storage)?;
    conn.execute("UPDATE sync_projects SET dirty = 1 WHERE held = 1", [])
        .map_err(storage)?;
    Ok(())
}

// ---- what the project list and the project pages show --------------------

#[derive(Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct LockDto {
    /// The holder's name.
    pub name: String,
    pub device_name: String,
    pub device_id: String,
    pub since_ms: f64,
}

#[derive(Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SharedProjectDto {
    pub id: String,
    pub name: String,
    /// The project is on this PC (a read-only view or held).
    pub local: bool,
    /// This PC checked it out and may edit it.
    pub held: bool,
    /// Changed here since the last check-in.
    pub dirty: bool,
    /// Another PC holds it.
    pub lock: Option<LockDto>,
    /// The newest bundle version on the server.
    pub latest_version: Option<u32>,
    /// The server version this PC's copy is, when it is on the server.
    pub local_version: Option<u32>,
    /// The project this one was split from (a conflict copy).
    pub conflict_of: Option<String>,
}

#[derive(Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SharedProjectsDto {
    /// The server answered; otherwise only what is on this PC is listed.
    pub online: bool,
    pub projects: Vec<SharedProjectDto>,
}

struct ServerProject {
    id: String,
    name: String,
    latest_version: Option<u32>,
    lock: Option<(String, String, String, f64)>,
    mine: bool,
}

fn server_projects(link: &Link) -> Result<Vec<ServerProject>, CommandError> {
    let reply = link.call("studio_list_projects", serde_json::json!({}), None)?;
    let device = link.device_id().to_owned();
    Ok(reply
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .map(|project| {
            let text =
                |value: &Value, key: &str| value[key].as_str().unwrap_or_default().to_owned();
            let lock = project["lock"].as_object().map(|_| {
                (
                    text(&project["lock"], "name"),
                    text(&project["lock"], "deviceName"),
                    text(&project["lock"], "deviceId"),
                    project["lock"]["sinceMs"].as_f64().unwrap_or_default(),
                )
            });
            ServerProject {
                id: text(project, "id"),
                name: text(project, "name"),
                latest_version: project["latestVersion"].as_u64().map(|v| v as u32),
                mine: lock.as_ref().is_some_and(|lock| lock.2 == device),
                lock,
            }
        })
        .collect())
}

/// Every project: the server's (with who holds each) and this PC's own.
pub fn shared_projects(state: &AppState) -> Result<SharedProjectsDto, CommandError> {
    let local: Vec<(String, String, Option<Access>)> = {
        let conn = state.lock_db()?;
        adopt_local(&conn)?;
        let projects = Projects::new(&conn, &SystemClock).list_projects()?;
        projects
            .into_iter()
            .map(|project| {
                let access = get(&conn, &project.id)?;
                Ok((project.id, project.name, access))
            })
            .collect::<Result<_, CommandError>>()?
    };
    // Reaching the server must not hold the database.
    let server = Link::open(state)
        .and_then(|link| server_projects(&link))
        .ok();
    let mut listed: Vec<SharedProjectDto> = Vec::new();
    for (id, name, access) in &local {
        let on_server = server
            .as_ref()
            .and_then(|all| all.iter().find(|p| &p.id == id));
        let held = access.as_ref().is_some_and(|access| access.held);
        listed.push(SharedProjectDto {
            id: id.clone(),
            name: on_server.map_or_else(|| name.clone(), |_| name.clone()),
            local: true,
            held,
            dirty: access.as_ref().is_some_and(|access| access.dirty),
            lock: on_server
                .filter(|server| !server.mine || !held)
                .and_then(|server| server.lock.as_ref())
                .map(|(name, device_name, device_id, since)| LockDto {
                    name: name.clone(),
                    device_name: device_name.clone(),
                    device_id: device_id.clone(),
                    since_ms: *since,
                }),
            latest_version: on_server.and_then(|server| server.latest_version),
            local_version: access.as_ref().and_then(|access| {
                if access.held {
                    (access.base_version > 0).then_some(access.base_version as u32)
                } else {
                    access.read_only_version.map(|v| v as u32)
                }
            }),
            conflict_of: access
                .as_ref()
                .and_then(|access| access.conflict_of.clone()),
        });
    }
    if let Some(server) = &server {
        for project in server {
            if local.iter().any(|(id, _, _)| id == &project.id) {
                continue;
            }
            listed.push(SharedProjectDto {
                id: project.id.clone(),
                name: project.name.clone(),
                local: false,
                held: false,
                dirty: false,
                lock: project
                    .lock
                    .as_ref()
                    .map(|(name, device_name, device_id, since)| LockDto {
                        name: name.clone(),
                        device_name: device_name.clone(),
                        device_id: device_id.clone(),
                        since_ms: *since,
                    }),
                latest_version: project.latest_version,
                local_version: None,
                conflict_of: None,
            });
        }
    }
    listed.sort_by_key(|project| project.name.to_lowercase());
    Ok(SharedProjectsDto {
        online: server.is_some(),
        projects: listed,
    })
}

#[derive(Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ProjectAccessDto {
    /// Editing is allowed here.
    pub editable: bool,
    pub dirty: bool,
    pub conflict_of: Option<String>,
}

/// Whether the project may be edited on this PC (checked locally).
pub fn access(state: &AppState, project_id: &str) -> Result<ProjectAccessDto, CommandError> {
    let conn = state.lock_db()?;
    let access = get(&conn, project_id)?;
    Ok(ProjectAccessDto {
        editable: access.as_ref().is_none_or(|access| access.held),
        dirty: access.as_ref().is_some_and(|access| access.dirty),
        conflict_of: access.and_then(|access| access.conflict_of),
    })
}

// ---- opening, checking out ------------------------------------------------

fn failure_error(failure: Failure) -> CommandError {
    match failure {
        Failure::Retry(error) | Failure::Refused(error) | Failure::Locked(error) => error,
    }
}

fn device_name() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_default()
}

fn project_local(conn: &Connection, project_id: &str) -> bool {
    Projects::new(conn, &SystemClock)
        .get_project(project_id)
        .is_ok()
}

/// Downloads `version` of the project (the latest when `None`) and imports
/// it, replacing the copy on this PC. `facts`: this PC is about to hold the
/// project, so the server hears about its wristbands from it.
fn bring(
    state: &AppState,
    link: &Link,
    project_id: &str,
    version: Option<u32>,
    facts: bool,
) -> Result<u32, CommandError> {
    let scratch = Scratch::new(&state.data_dir)?;
    let file = scratch.path().join("bundle.kemxtri");
    let (got, _) = link
        .download_bundle(project_id, version, &file)
        .map_err(failure_error)?;
    let replace = project_local(&*state.lock_db()?, project_id);
    project_file::import_with(state, &file, replace, facts)?;
    Ok(got)
}

/// Opens a project of the server read-only: its latest bundle is brought to
/// this PC unless the copy here already is that version.
pub fn open_shared(state: &AppState, project_id: &str) -> Result<(), CommandError> {
    let _slot = transfer_slot(None);
    let link = Link::open(state)?;
    let (local, access) = {
        let conn = state.lock_db()?;
        (project_local(&conn, project_id), get(&conn, project_id)?)
    };
    if access.as_ref().is_some_and(|access| access.held) {
        return Ok(());
    }
    let latest = server_projects(&link)?
        .into_iter()
        .find(|project| project.id == project_id)
        .and_then(|project| project.latest_version);
    let Some(latest) = latest else {
        return Err(CommandError::not_found(Message::new(
            "error.studio.noBundle",
        )));
    };
    if local
        && access.as_ref().and_then(|access| access.read_only_version) == Some(i64::from(latest))
    {
        return Ok(());
    }
    let version = bring(state, &link, project_id, Some(latest), false)?;
    put(
        &*state.lock_db()?,
        project_id,
        &Access {
            held: false,
            base_version: i64::from(version),
            dirty: false,
            read_only_version: Some(i64::from(version)),
            conflict_of: None,
        },
    )
}

/// Checks the project out: the server gives this PC its lock, and the latest
/// bundle becomes the copy to edit.
pub fn edit_project(state: &AppState, project_id: &str) -> Result<(), CommandError> {
    let _slot = transfer_slot(None);
    let link = Link::open(state)?;
    let access = get(&*state.lock_db()?, project_id)?;
    if access.as_ref().is_some_and(|access| access.held) {
        return Ok(());
    }
    let reply = link.call(
        "studio_checkout",
        serde_json::json!({ "projectId": project_id, "deviceName": device_name() }),
        None,
    )?;
    let version = reply["version"].as_u64().unwrap_or_default() as u32;
    let current = access.as_ref().is_some_and(|access| {
        access.read_only_version == Some(i64::from(version)) && !access.dirty
    }) && project_local(&*state.lock_db()?, project_id);
    if !current && let Err(error) = bring(state, &link, project_id, Some(version), true) {
        // No copy to edit: the lock goes back.
        let _ = link.call(
            "studio_release",
            serde_json::json!({ "projectId": project_id }),
            None,
        );
        return Err(error);
    }
    put(
        &*state.lock_db()?,
        project_id,
        &Access {
            held: true,
            base_version: i64::from(version),
            dirty: false,
            read_only_version: None,
            conflict_of: None,
        },
    )
}

// ---- checking in ----------------------------------------------------------

#[derive(Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CheckInDto {
    /// The server version after the check-in (the latest one when nothing
    /// had changed).
    pub version: u32,
    /// The project's lock was broken meanwhile: what this PC changed was kept
    /// as this new project, and the project itself is the server's now.
    pub conflict_copy: Option<String>,
    /// That project's name.
    pub conflict_copy_name: Option<String>,
}

fn sha256_of(path: &Path) -> Result<(String, u64), CommandError> {
    let mut file = File::open(path).map_err(CommandError::file_io)?;
    let mut hash = Sha256::new();
    let mut size = 0_u64;
    let mut buffer = vec![0_u8; 64 * 1024];
    loop {
        let n = file.read(&mut buffer).map_err(CommandError::file_io)?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
        size += n as u64;
    }
    Ok((
        hash.finalize().iter().map(|b| format!("{b:02x}")).collect(),
        size,
    ))
}

/// Lets go of a held project with nothing left to check in at `version`. It
/// turns read-only here first, so no edit can slip in that would never be
/// sent; should the server not let go, it is editable again. `false`: it
/// changed meanwhile, so it stays held (to be checked in).
fn release_held(
    state: &AppState,
    link: &Link,
    project_id: &str,
    version: i64,
) -> Result<bool, CommandError> {
    super::flush_project_queue(state, link, project_id)?;
    let conflict_of = {
        let conn = state.lock_db()?;
        super::registrations::transfer(&state.data_dir, &conn)?;
        if outbox::project_queue(&conn, project_id)?.1 {
            return Err(super::project_queue_pending());
        }
        match get(&conn, project_id)? {
            Some(current) if current.held && !current.dirty => {
                put(
                    &conn,
                    project_id,
                    &Access {
                        held: false,
                        base_version: version,
                        dirty: false,
                        read_only_version: Some(version),
                        conflict_of: current.conflict_of.clone(),
                    },
                )?;
                current.conflict_of
            }
            _ => return Ok(false),
        }
    };
    match link.call(
        "studio_release",
        serde_json::json!({ "projectId": project_id }),
        None,
    ) {
        Ok(_) => Ok(true),
        // The lock was broken meanwhile: it isn't this PC's any more anyway.
        Err(error) if server_link::error_key(&error) == "error.studio.notHolder" => Ok(true),
        Err(error) => {
            put(
                &*state.lock_db()?,
                project_id,
                &Access {
                    held: true,
                    base_version: version,
                    dirty: false,
                    read_only_version: None,
                    conflict_of,
                },
            )?;
            Err(error)
        }
    }
}

/// Uploads the project as a new bundle version (and lets go of it with
/// `release`, unless it changed during the upload). Only a held project can
/// be checked in, and only on top of the latest version; when the server
/// says this PC no longer holds the project (an Owner broke the lock), the
/// PC's work is kept as a conflict copy. With a `deadline` (closing Studio),
/// it gives up then and the project stays changed.
pub fn check_in(
    state: &AppState,
    project_id: &str,
    release: bool,
    deadline: Option<Instant>,
) -> Result<CheckInDto, CommandError> {
    let Some(_slot) = transfer_slot(deadline) else {
        return Err(server_link::connect_error());
    };
    let link = Link::open(state)?;
    let (access, name) = {
        let conn = state.lock_db()?;
        let access = get(&conn, project_id)?.ok_or_else(read_only)?;
        let name = Projects::new(&conn, &SystemClock)
            .get_project(project_id)?
            .name;
        (access, name)
    };
    if !access.held {
        return Err(read_only());
    }
    if release {
        super::flush_project_queue(state, &link, project_id)?;
        if outbox::project_queue(&*state.lock_db()?, project_id)?.1 {
            return Err(super::project_queue_pending());
        }
    }
    // Nothing changed: all that is left is letting go.
    if !access.dirty && access.base_version > 0 {
        if release {
            release_held(state, &link, project_id, access.base_version)?;
        }
        return Ok(CheckInDto {
            version: access.base_version as u32,
            conflict_copy: None,
            conflict_copy_name: None,
        });
    }

    // Edits from here on count again: the bundle holds what was saved before.
    let scratch = Scratch::new(&state.data_dir)?;
    let target = scratch.path().join("bundle.kemxtri");
    set_dirty(&*state.lock_db()?, project_id, false)?;
    let _uploading = Uploading::start(project_id);
    let sent = (|| -> Result<CheckInDto, Failure> {
        crate::workflows::codes::register_project(state, &link, project_id)
            .map_err(Failure::Refused)?;
        project_file::export_checked(state, project_id, &target, |conn| {
            if get(conn, project_id)?.is_none_or(|current| current.dirty || !current.held) {
                return Err(CommandError::conflict(
                    "projectId",
                    Message::new("error.studio.changedDuringCheckIn"),
                ));
            }
            Ok(())
        })
        .map_err(Failure::Refused)?;
        let (sha, _size) = sha256_of(&target).map_err(Failure::Refused)?;
        if deadline.is_some_and(|deadline| Instant::now() >= deadline) {
            return Err(Failure::Retry(server_link::connect_error()));
        }
        let file = File::open(&target)
            .map_err(CommandError::file_io)
            .map_err(Failure::Refused)?;
        // Kept checked out for now: whether to let go is decided after the
        // upload, when edits made meanwhile are known.
        let reply = link.upload_bundle(
            project_id,
            &[
                ("baseVersion", access.base_version.to_string()),
                ("release", "false".to_owned()),
                ("sha256", sha),
                ("name", name.clone()),
                ("deviceName", device_name()),
            ],
            &file,
            deadline,
        )?;
        let version = reply["version"].as_u64().unwrap_or_default() as i64;
        {
            let conn = state.lock_db().map_err(Failure::Refused)?;
            let now_dirty = get(&conn, project_id)
                .map_err(Failure::Refused)?
                .is_some_and(|current| current.dirty);
            put(
                &conn,
                project_id,
                &Access {
                    held: true,
                    base_version: version,
                    dirty: now_dirty,
                    read_only_version: None,
                    conflict_of: access.conflict_of.clone(),
                },
            )
            .map_err(Failure::Refused)?;
        }
        Ok(CheckInDto {
            version: version as u32,
            conflict_copy: None,
            conflict_copy_name: None,
        })
    })();
    match sent {
        Ok(done) => {
            if release {
                release_held(state, &link, project_id, i64::from(done.version))?;
            }
            Ok(done)
        }
        Err(Failure::Refused(error))
            if matches!(
                server_link::error_key(&error).as_str(),
                "error.studio.notHolder" | "error.studio.staleBundle"
            ) =>
        {
            match split_off(state, &link, project_id, &name) {
                Ok((copy, copy_name)) => Ok(CheckInDto {
                    version: 0,
                    conflict_copy: Some(copy),
                    conflict_copy_name: Some(copy_name),
                }),
                Err(error) => {
                    // No copy was made (the project is still held): the work
                    // is still only here, changed.
                    state.lock_db()?.execute(
                        "UPDATE sync_projects SET dirty = 1 WHERE project_id = ?1 AND held = 1",
                        [project_id],
                    )?;
                    Err(error)
                }
            }
        }
        Err(failure) => {
            // Not sent: still changed since the last check-in.
            let _ = set_dirty(&*state.lock_db()?, project_id, true);
            Err(failure_error(failure))
        }
    }
}

/// The lock was broken: this PC's version of the project becomes a new
/// project (a conflict copy, which a check-in makes a project of its own),
/// and the project itself goes back to what the server has, read-only.
fn split_off(
    state: &AppState,
    link: &Link,
    project_id: &str,
    name: &str,
) -> Result<(String, String), CommandError> {
    let date = startup::local_now().date();
    let copy_name = format!("{name} (conflict copy {date})");
    let copy_id = {
        let conn = state.lock_db()?;
        let tx = conn.unchecked_transaction().map_err(storage)?;
        let copy = project_file::duplicate(&tx, project_id, &copy_name)?;
        put(
            &tx,
            &copy,
            &Access {
                held: true,
                base_version: 0,
                dirty: true,
                read_only_version: None,
                conflict_of: Some(project_id.to_owned()),
            },
        )?;
        server_link::sync_project(&tx, &copy)?;
        for wristband in Projects::new(&tx, &SystemClock).list_wristbands(Some(&copy))? {
            server_link::sync_wristband(&tx, &wristband.id)?;
            tx.execute(
                "INSERT OR IGNORE INTO dataset_code_clashes (wristband_id, code)
                 SELECT wristband_id, code FROM dataset_issued_codes
                 WHERE wristband_id = ?1 AND status = 'active'",
                [&wristband.id],
            )
            .map_err(storage)?;
        }
        // What this PC said about the project's own wristbands is out of date
        // now: the server's version of the project is the one that stands.
        for wristband in Projects::new(&tx, &SystemClock).list_wristbands(Some(project_id))? {
            outbox::cancel(&tx, outbox::WRISTBAND_FACTS, &wristband.id).map_err(storage)?;
            outbox::cancel(&tx, outbox::CODES_RETIRE, &wristband.id).map_err(storage)?;
        }
        outbox::cancel(&tx, outbox::PROJECT_FACTS, project_id).map_err(storage)?;
        // From now on the project is the server's: read-only here, and not
        // the server's version yet (the next open downloads it, should the
        // download below fail), so no later check-in splits it off again.
        put(
            &tx,
            project_id,
            &Access {
                held: false,
                base_version: 0,
                dirty: false,
                read_only_version: None,
                conflict_of: None,
            },
        )?;
        tx.commit().map_err(storage)?;
        copy
    };
    let version = bring(state, link, project_id, None, false)?;
    put(
        &*state.lock_db()?,
        project_id,
        &Access {
            held: false,
            base_version: i64::from(version),
            dirty: false,
            read_only_version: Some(i64::from(version)),
            conflict_of: None,
        },
    )?;
    Ok((copy_id, copy_name))
}

/// Checks in every held project that changed. A failure of one is logged
/// and leaves the others to go on.
pub fn check_in_all(state: &AppState, deadline: Option<Instant>) {
    let due: Vec<String> = state
        .lock_db()
        .ok()
        .and_then(|conn| {
            let mut statement = conn
                .prepare("SELECT project_id FROM sync_projects WHERE held = 1 AND dirty = 1")
                .ok()?;
            statement
                .query_map([], |row| row.get(0))
                .ok()?
                .collect::<Result<_, _>>()
                .ok()
        })
        .unwrap_or_default();
    for id in due {
        if deadline.is_some_and(|deadline| Instant::now() >= deadline) {
            return;
        }
        match check_in(state, &id, false, deadline) {
            Ok(done) => {
                if let Some(copy) = done.conflict_copy {
                    startup::log(&format!("Project {id} was taken over; kept as {copy}"));
                }
            }
            Err(error) => startup::log(&format!("Couldn't check in project {id}: {error}")),
        }
    }
}

/// When Studio closes: checks in what changed, within a short time.
pub fn check_in_on_close(state: &AppState) {
    if super::is_online() {
        check_in_all(state, Some(Instant::now() + CLOSE_BUDGET));
    }
    // A check-in still running (Done editing on a slow line) ends with the
    // process: its project counts as changed, to be checked in next time.
    let cut_off = UPLOADING.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some(id) = cut_off
        && let Ok(conn) = state.lock_db()
        && let Err(error) = conn.execute(
            "UPDATE sync_projects SET dirty = 1 WHERE project_id = ?1 AND held = 1",
            [&id],
        )
    {
        startup::log(&format!("Couldn't keep {id} as changed: {error}"));
    }
}

/// The project whose bundle is being checked in (one at a time).
static UPLOADING: Mutex<Option<String>> = Mutex::new(None);

struct Uploading;

impl Uploading {
    fn start(project_id: &str) -> Self {
        *UPLOADING.lock().unwrap_or_else(|e| e.into_inner()) = Some(project_id.to_owned());
        Self
    }
}

impl Drop for Uploading {
    fn drop(&mut self) {
        *UPLOADING.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

/// A project imported on this PC is its own: held (still on top of the
/// server version it started from, when it has one), changed since.
pub fn mark_own(conn: &Connection, project_id: &str) -> Result<(), CommandError> {
    match get(conn, project_id)? {
        Some(access) if access.held => set_dirty(conn, project_id, true),
        _ => put(
            conn,
            project_id,
            &Access {
                held: true,
                base_version: 0,
                dirty: true,
                read_only_version: None,
                conflict_of: None,
            },
        ),
    }
}
