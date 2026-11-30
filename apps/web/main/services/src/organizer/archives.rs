use axum::{
    Json,
    body::Body,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::IntoResponse,
};
use kemxtri_organizer_core::protocol::{BackupInfo, FileInfo};
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path as FsPath, PathBuf},
    sync::Arc,
    time::{Duration, UNIX_EPOCH},
};
use tokio_util::io::ReaderStream;

use super::{AnyError, Organizer, Reply, allow_device, blocking, open, unauthorized};

fn sha(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// `organizer-YYYY-MM-DD.db`
fn backup_name(value: &str) -> bool {
    value
        .strip_prefix("organizer-")
        .and_then(|rest| rest.strip_suffix(".db"))
        .is_some_and(|date| {
            date.len() == 10
                && date.bytes().enumerate().all(|(i, b)| {
                    if i == 4 || i == 7 {
                        b == b'-'
                    } else {
                        b.is_ascii_digit()
                    }
                })
        })
}

fn names(dir: &FsPath) -> std::io::Result<Vec<String>> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut result = Vec::new();
    for entry in entries {
        let entry = entry?;
        if entry.file_type()?.is_file()
            && let Ok(name) = entry.file_name().into_string()
        {
            result.push(name);
        }
    }
    result.sort_unstable();
    Ok(result)
}

fn files_by_sha(dir: &FsPath) -> std::io::Result<BTreeMap<String, String>> {
    let mut files = BTreeMap::new();
    for name in names(dir)? {
        if let Some((hash, ext)) = name.split_once('.')
            && sha(hash)
            && (1..=12).contains(&ext.len())
            && ext
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        {
            files
                .entry(hash.to_owned())
                .or_insert_with(|| ext.to_owned());
        }
    }
    Ok(files)
}

pub(super) async fn backups(State(organizer): State<Organizer>, headers: HeaderMap) -> Reply {
    if !allow_device(&organizer, headers).await? {
        return Ok(unauthorized());
    }
    let list = blocking(move || {
        let dir = organizer.data.join("backups");
        let mut entries = Vec::new();
        for name in names(&dir)?
            .into_iter()
            .rev()
            .filter(|name| backup_name(name))
        {
            if let Ok(info) = fs::symlink_metadata(dir.join(&name))
                && info.is_file()
            {
                let created_at_ms = info.modified()?.duration_since(UNIX_EPOCH)?.as_millis() as f64;
                entries.push(BackupInfo {
                    name,
                    size: info.len() as f64,
                    created_at_ms,
                });
            }
        }
        Ok(entries)
    })
    .await?;
    Ok(Json(list).into_response())
}

#[derive(Deserialize)]
pub(super) struct Cursor {
    #[serde(default)]
    after: String,
}

pub(super) async fn files(
    State(organizer): State<Organizer>,
    headers: HeaderMap,
    Query(cursor): Query<Cursor>,
) -> Reply {
    if !allow_device(&organizer, headers).await? {
        return Ok(unauthorized());
    }
    if !cursor.after.is_empty() && !sha(&cursor.after) {
        return Ok((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error":"cursor"})),
        )
            .into_response());
    }
    let list = blocking(move || {
        let mut entries = Vec::new();
        for (sha256, ext) in files_by_sha(&organizer.files)? {
            if sha256 <= cursor.after {
                continue;
            }
            if let Ok(info) = fs::symlink_metadata(organizer.files.join(format!("{sha256}.{ext}")))
                && info.is_file()
            {
                entries.push(FileInfo {
                    sha256,
                    ext,
                    size: info.len() as f64,
                });
            }
            if entries.len() == 500 {
                break;
            }
        }
        Ok(entries)
    })
    .await?;
    Ok(Json(list).into_response())
}

pub(super) async fn backup(
    State(organizer): State<Organizer>,
    headers: HeaderMap,
    Path(name): Path<String>,
) -> Reply {
    if !allow_device(&organizer, headers).await? {
        return Ok(unauthorized());
    }
    if !backup_name(&name) {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    stream(organizer.data.join("backups").join(&name), name).await
}

pub(super) async fn file(
    State(organizer): State<Organizer>,
    headers: HeaderMap,
    Path(hash): Path<String>,
) -> Reply {
    if !allow_device(&organizer, headers).await? {
        return Ok(unauthorized());
    }
    if !sha(&hash) {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    let dir = organizer.files;
    let names = dir.clone();
    let name = blocking(move || {
        Ok(files_by_sha(&names)?
            .remove(&hash)
            .map(|ext| format!("{hash}.{ext}")))
    })
    .await?;
    let Some(name) = name else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    stream(dir.join(&name), name).await
}

async fn stream(path: PathBuf, name: String) -> Reply {
    let opened = blocking(move || {
        let mut options = fs::OpenOptions::new();
        options.read(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            options.custom_flags(0x0020_0000); // FILE_FLAG_OPEN_REPARSE_POINT
        }
        Ok(options.open(path).ok().and_then(|file| {
            let meta = file.metadata().ok()?;
            meta.is_file().then_some((file, meta.len()))
        }))
    })
    .await?;
    let Some((file, size)) = opened else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let headers = [
        (header::CONTENT_TYPE, "application/octet-stream".into()),
        (header::CONTENT_LENGTH, size.to_string()),
        (
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{name}\""),
        ),
    ];
    Ok((
        headers,
        Body::from_stream(ReaderStream::new(tokio::fs::File::from_std(file))),
    )
        .into_response())
}

pub(super) async fn jobs(data: Arc<PathBuf>) {
    let mut tick = tokio::time::interval(Duration::from_secs(60));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        tick.tick().await;
        let data = data.clone();
        let _ = blocking(move || snapshot(&data)).await;
    }
}

fn snapshot(data: &FsPath) -> Result<(), AnyError> {
    let offset = time::UtcOffset::from_hms(7, 0, 0)?;
    let now = time::OffsetDateTime::now_utc().to_offset(offset);
    if now.hour() < 2 {
        return Ok(());
    }
    let dir = data.join("backups");
    fs::create_dir_all(&dir)?;
    let target = dir.join(format!("organizer-{}.db", now.date()));
    if !target.exists() {
        let partial = target.with_extension("db.part");
        if partial.exists() {
            fs::remove_file(&partial)?;
        }
        open(data)?.execute("VACUUM INTO ?", [partial.to_string_lossy().as_ref()])?;
        fs::rename(partial, target)?;
    }
    for name in names(&dir)?
        .into_iter()
        .rev()
        .filter(|name| backup_name(name))
        .skip(14)
    {
        fs::remove_file(dir.join(name))?;
    }
    Ok(())
}
