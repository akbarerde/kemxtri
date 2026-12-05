//! Shared Studio projects: one PC at a time edits a project (it holds the
//! lock), and each check-in adds a bundle version (the project's `.kemxtri`
//! file) that every other PC can open read-only.
//!
//! The rules live here; the bundle's bytes travel through `rpc::bundles`.

use std::collections::HashMap;

use kemxtri_kernel::{clock::Clock, message::Message};
use kemxtri_postgres::{Audit, Tx, error::CommandError};
use kemxtri_studio_directory::{BundleRow, LockRow, ProjectRow, StudioDirectory};

use super::production;
use crate::rpc::{Actor, Role};

/// A project as the shared list shows it.
pub struct SharedProject {
    pub project: ProjectRow,
    pub latest: Option<BundleRow>,
    pub lock: Option<(LockRow, String)>,
}

/// The device named by the request, or its id when it names none.
fn device_of(actor: &Actor) -> String {
    actor.device_id.clone().unwrap_or_default()
}

fn holds(lock: &LockRow, actor: &Actor) -> bool {
    lock.user_id == actor.user_id && lock.device_id == device_of(actor)
}

fn name_of(tx: &Tx<'_>, user_id: &str) -> Result<String, CommandError> {
    Ok(tx
        .query_opt("SELECT name FROM accounts.users WHERE id = $1", &[&user_id])?
        .map(|row| row.try_get::<_, String>(0))
        .transpose()?
        .unwrap_or_default())
}

fn locked_error(tx: &Tx<'_>, lock: &LockRow) -> Result<CommandError, CommandError> {
    let device = if lock.device_name.is_empty() {
        lock.device_id.as_str()
    } else {
        lock.device_name.as_str()
    };
    Ok(CommandError::conflict(
        "projectId",
        Message::new("error.studio.locked")
            .with("name", name_of(tx, &lock.user_id)?.as_str())
            .with("device", device),
    ))
}

fn not_holder() -> CommandError {
    CommandError::conflict("projectId", Message::new("error.studio.notHolder"))
}

/// Registering codes can precede the first bundle. After that, only the
/// current holder can register codes for the project.
pub(crate) fn guard_code_registration(
    directory: &StudioDirectory<'_, '_>,
    actor: &Actor,
    project_id: &str,
) -> Result<(), CommandError> {
    directory.guard_project(project_id)?;
    match directory.lock(project_id)? {
        Some(lock) if holds(&lock, actor) => Ok(()),
        None if directory.latest_bundle(project_id)?.is_none() => Ok(()),
        _ => Err(not_holder()),
    }
}

/// Facts and deletes about a project come from the PC that holds it: another
/// PC's copy is a read-only view, maybe out of date. While another PC holds
/// the project they wait (`error.studio.locked`). Deleting facts from a
/// project with bundles also needs an active checkout on this PC.
pub(crate) fn guard_facts(
    tx: &Tx<'_>,
    directory: &StudioDirectory<'_, '_>,
    actor: &Actor,
    project_id: &str,
    deleting: bool,
) -> Result<(), CommandError> {
    directory.guard_project(project_id)?;
    match directory.lock(project_id)? {
        Some(lock) if holds(&lock, actor) => Ok(()),
        Some(lock) => Err(locked_error(tx, &lock)?),
        None if deleting && directory.latest_bundle(project_id)?.is_some() => Err(not_holder()),
        None => Ok(()),
    }
}

/// A cached result must not acknowledge changes from a device that has lost the project.
pub(crate) fn guard_replay(
    tx: &Tx<'_>,
    directory: &StudioDirectory<'_, '_>,
    actor: &Actor,
    project_id: &str,
    releasing: bool,
) -> Result<(), CommandError> {
    directory.guard_project(project_id)?;
    match directory.lock(project_id)? {
        Some(lock) if holds(&lock, actor) => Ok(()),
        Some(lock) => Err(locked_error(tx, &lock)?),
        None if releasing || directory.latest_bundle(project_id)?.is_none() => Ok(()),
        None => Err(not_holder()),
    }
}

pub fn list(tx: &Tx<'_>, audit: &Audit) -> Result<Vec<SharedProject>, CommandError> {
    let directory = StudioDirectory::new(tx, audit);
    let mut latest: HashMap<String, BundleRow> = directory
        .latest_bundles()?
        .into_iter()
        .map(|bundle| (bundle.project_id.clone(), bundle))
        .collect();
    let mut locks: HashMap<String, LockRow> = directory
        .locks()?
        .into_iter()
        .map(|lock| (lock.project_id.clone(), lock))
        .collect();
    let mut shared = Vec::new();
    for project in directory.projects()? {
        let lock = match locks.remove(&project.id) {
            Some(lock) => {
                let name = name_of(tx, &lock.user_id)?;
                Some((lock, name))
            }
            None => None,
        };
        shared.push(SharedProject {
            latest: latest.remove(&project.id),
            lock,
            project,
        });
    }
    Ok(shared)
}

/// Takes the project's lock for this PC and says which version to download.
pub fn checkout(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    actor: &Actor,
    project_id: &str,
    device_name: &str,
) -> Result<i64, CommandError> {
    let directory = StudioDirectory::new(tx, audit);
    directory.guard_project(project_id)?;
    if directory.project(project_id)?.is_none() {
        return Err(CommandError::not_found(Message::new(
            "error.studio.projectUnknown",
        )));
    }
    let Some(latest) = directory.latest_bundle(project_id)? else {
        // Never checked in: only the PC that made it has it.
        return Err(CommandError::not_found(Message::new(
            "error.studio.noBundle",
        )));
    };
    if let Some(lock) = directory.lock(project_id)? {
        if holds(&lock, actor) {
            return Ok(latest.version);
        }
        return Err(locked_error(tx, &lock)?);
    }
    directory.put_lock(&LockRow {
        project_id: project_id.to_owned(),
        user_id: actor.user_id.clone(),
        device_id: device_of(actor),
        device_name: device_name.to_owned(),
        since_ms: clock.now_unix_ms(),
        base_version: latest.version,
    })?;
    Ok(latest.version)
}

/// The holder lets go without a check-in. Nothing to release is fine.
pub fn release(
    tx: &Tx<'_>,
    audit: &Audit,
    actor: &Actor,
    project_id: &str,
) -> Result<(), CommandError> {
    let directory = StudioDirectory::new(tx, audit);
    directory.guard_project(project_id)?;
    match directory.lock(project_id)? {
        Some(lock) if holds(&lock, actor) => {
            directory.delete_lock(project_id)?;
            Ok(())
        }
        Some(_) => Err(not_holder()),
        None => Ok(()),
    }
}

/// An Owner frees a project whose holder is gone. The holder's production
/// still counts; its unsent edits become a conflict copy on its PC.
pub fn break_lock(
    tx: &Tx<'_>,
    audit: &Audit,
    actor: &Actor,
    project_id: &str,
) -> Result<(), CommandError> {
    if actor.role != Some(Role::Owner) {
        return Err(CommandError::forbidden());
    }
    let directory = StudioDirectory::new(tx, audit);
    directory.guard_project(project_id)?;
    directory.delete_lock(project_id)?;
    Ok(())
}

pub struct CheckIn<'a> {
    pub project_id: &'a str,
    pub name: &'a str,
    pub base_version: i64,
    pub release: bool,
    pub sha256: &'a str,
    pub size: i64,
    pub device_name: &'a str,
}

/// Records a new bundle version once the bytes are stored. Only the holder
/// may check in (the first check-in of a new project takes the lock), and
/// only on top of the latest version. Returns the new version and the
/// files nothing refers to any more.
pub fn check_in(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    actor: &Actor,
    check_in: &CheckIn<'_>,
) -> Result<(i64, Vec<String>, bool), CommandError> {
    let directory = StudioDirectory::new(tx, audit);
    directory.guard_project(check_in.project_id)?;
    let latest = directory.latest_bundle(check_in.project_id)?;
    let latest_version = latest.as_ref().map_or(0, |bundle| bundle.version);
    let lock = directory.lock(check_in.project_id)?;

    // The same check-in again (its reply was lost): answer as the first did.
    if let Some(latest) = &latest
        && latest.sha256 == check_in.sha256
        && latest.created_by == actor.user_id
        && check_in.base_version + 1 == latest.version
        && lock.as_ref().is_none_or(|lock| holds(lock, actor))
    {
        return Ok((latest.version, Vec::new(), false));
    }

    match &lock {
        Some(lock) if !holds(lock, actor) => return Err(not_holder()),
        // No lock: the project was never checked in, or its lock was broken.
        None if latest_version != 0 => return Err(not_holder()),
        _ => {}
    }
    if check_in.base_version != latest_version {
        return Err(CommandError::conflict(
            "baseVersion",
            Message::new("error.studio.staleBundle"),
        ));
    }

    let now = clock.now_unix_ms();
    let version = latest_version + 1;
    directory.insert_bundle(&BundleRow {
        project_id: check_in.project_id.to_owned(),
        version,
        sha256: check_in.sha256.to_owned(),
        size: check_in.size,
        created_by: actor.user_id.clone(),
        created_at_ms: now,
    })?;
    // The directory knows the project from its first check-in on (its
    // customer and Sales Order links are the ERP's, never cleared).
    production::project_facts(
        tx,
        clock,
        audit,
        ProjectRow {
            id: check_in.project_id.to_owned(),
            name: check_in.name.to_owned(),
            customer_id: None,
            sales_order_id: None,
            status: "active".to_owned(),
            updated_at_ms: 0,
        },
    )?;
    if check_in.release {
        directory.delete_lock(check_in.project_id)?;
    } else {
        directory.put_lock(&LockRow {
            project_id: check_in.project_id.to_owned(),
            user_id: actor.user_id.clone(),
            device_id: device_of(actor),
            device_name: lock
                .map(|lock| lock.device_name)
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| check_in.device_name.to_owned()),
            since_ms: now,
            base_version: version,
        })?;
    }
    let orphans = directory.prune_bundles(check_in.project_id)?;
    Ok((version, orphans, true))
}

/// The bundle version to send (the latest when `version` is `None`).
pub fn bundle(
    tx: &Tx<'_>,
    audit: &Audit,
    project_id: &str,
    version: Option<i64>,
) -> Result<BundleRow, CommandError> {
    let directory = StudioDirectory::new(tx, audit);
    let found = match version {
        Some(version) => directory.bundle(project_id, version)?,
        None => directory.latest_bundle(project_id)?,
    };
    found.ok_or_else(|| CommandError::not_found(Message::new("error.studio.noBundle")))
}
