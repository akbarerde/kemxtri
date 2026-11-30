use std::{
    fs::{self, File, OpenOptions},
    io,
    path::Path,
};

use kemxtri_kernel::message::Message;
use kemxtri_organizer_core::protocol::{BackupInfo, FileInfo};
use sha2::{Digest, Sha256};

use super::client::OrganizerClient;

const KEEP_BACKUPS: usize = 14;
const FILES_PAGE_SIZE: usize = 500;

pub(crate) fn pull(client: &OrganizerClient<'_>, data_dir: &Path) -> Result<(), Message> {
    let directory = data_dir.join("organizer-backups");
    let backups: Vec<BackupInfo> = client.get_json("backups")?;
    for backup in backups {
        if !backup_name(&backup.name) {
            return Err(invalid_response());
        }
        if !directory.join(&backup.name).is_file() {
            copy_archive(
                client,
                &directory,
                &backup.name,
                &format!("backups/{}", backup.name),
                backup.size,
                None,
            )?;
            break;
        }
    }
    if directory.is_dir() {
        prune(&directory)?;
    }
    mirror_files(client, &directory.join("files"))
}

fn mirror_files(client: &OrganizerClient<'_>, directory: &Path) -> Result<(), Message> {
    let mut after = String::new();
    loop {
        let files: Vec<FileInfo> = client.get_json(&format!("files?after={after}"))?;
        let count = files.len();
        if count > FILES_PAGE_SIZE {
            return Err(invalid_response());
        }
        for file in files {
            let sha = file.sha256.as_str();
            if !valid_sha(sha) || sha <= after.as_str() || !valid_ext(&file.ext) {
                return Err(invalid_response());
            }
            let name = format!("{sha}.{}", file.ext);
            if !directory.join(&name).is_file() {
                copy_archive(
                    client,
                    directory,
                    &name,
                    &format!("files/{sha}"),
                    file.size,
                    Some(sha),
                )?;
            }
            after = file.sha256;
        }
        if count < FILES_PAGE_SIZE {
            return Ok(());
        }
    }
}

fn copy_archive(
    client: &OrganizerClient<'_>,
    directory: &Path,
    name: &str,
    endpoint: &str,
    size: f64,
    sha: Option<&str>,
) -> Result<(), Message> {
    if !size.is_finite() || !(0.0..=9_007_199_254_740_991.0).contains(&size) || size.fract() != 0.0
    {
        return Err(invalid_response());
    }
    fs::create_dir_all(directory).map_err(storage_error)?;
    let partial = directory.join(format!("{name}.part"));
    match fs::remove_file(&partial) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(storage_error(error)),
    }
    let result = (|| {
        let mut output = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&partial)
            .map_err(storage_error)?;
        client.download(endpoint, &mut output, size as u64)?;
        output.sync_all().map_err(storage_error)?;
        drop(output);
        if let Some(sha) = sha {
            let mut file = File::open(&partial).map_err(storage_error)?;
            let mut hash = Sha256::new();
            io::copy(&mut file, &mut hash).map_err(storage_error)?;
            if format!("{:x}", hash.finalize()) != sha {
                return Err(Message::new("error.organizer.backupTransfer"));
            }
        }
        fs::rename(&partial, directory.join(name)).map_err(storage_error)
    })();
    if result.is_err() {
        let _ = fs::remove_file(partial);
    }
    result
}

fn backup_name(name: &str) -> bool {
    let Some(date) = name
        .strip_prefix("organizer-")
        .and_then(|value| value.strip_suffix(".db"))
    else {
        return false;
    };
    date.len() == 10
        && date.bytes().enumerate().all(|(index, byte)| {
            if index == 4 || index == 7 {
                byte == b'-'
            } else {
                byte.is_ascii_digit()
            }
        })
}

fn valid_sha(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn valid_ext(value: &str) -> bool {
    (1..=12).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || b.is_ascii_lowercase())
}

fn prune(directory: &Path) -> Result<(), Message> {
    let mut backups = Vec::new();
    for entry in fs::read_dir(directory).map_err(storage_error)? {
        let entry = entry.map_err(storage_error)?;
        if entry.file_type().map_err(storage_error)?.is_file()
            && entry.file_name().to_str().is_some_and(backup_name)
        {
            backups.push(entry.path());
        }
    }
    backups.sort_unstable();
    for path in backups.iter().rev().skip(KEEP_BACKUPS) {
        fs::remove_file(path).map_err(storage_error)?;
    }
    Ok(())
}

fn storage_error(_: io::Error) -> Message {
    Message::new("error.organizer.backupStorage")
}

fn invalid_response() -> Message {
    Message::new("error.organizer.response")
}
