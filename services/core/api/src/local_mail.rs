use std::{io::Write, path::Path};

#[derive(Clone, Copy)]
pub(crate) enum MailKind {
    InternalInvitation,
}

impl MailKind {
    fn label(self) -> &'static str {
        match self {
            Self::InternalInvitation => "internal-invitation",
        }
    }

    pub(crate) fn log(self, status: &'static str) {
        eprintln!("[mail] kind={} status={status}", self.label());
    }

    pub(crate) fn capture(self, local: bool, link: &str) {
        let directory = std::env::var_os("HUB_LOCAL_MAIL_DIR");
        let status = match directory.as_deref() {
            Some(directory) if local && !directory.is_empty() => {
                if write_link(Path::new(directory), self.label(), link).is_ok() {
                    "local_captured"
                } else {
                    "local_capture_failed"
                }
            }
            _ => "unconfigured",
        };
        self.log(status);
    }
}

fn write_link(directory: &Path, kind: &str, link: &str) -> std::io::Result<()> {
    let mut file = tempfile::Builder::new()
        .prefix(&format!("{kind}-"))
        .suffix(".partial")
        .tempfile_in(directory)?;
    writeln!(file, "{link}")?;
    let ready = file.path().with_extension("txt");
    file.persist_noclobber(ready).map_err(|error| error.error)?;
    Ok(())
}
