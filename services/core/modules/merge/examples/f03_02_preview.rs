//! Renders the Organizer's local digital fixture using the same engine as Studio.

use std::io::{self, BufRead, Read, Write};
use std::process::ExitCode;

use kemxtri_merge::design::{
    Access, Action, ArtworkRef, DesignError, Features, Fit, NumberLayer, QrLayer,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};

#[path = "../tests/fixtures/design_proof.rs"]
mod design_proof;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Draft {
    quantity: u32,
    number: Option<NumberLayer>,
    qr: Option<QrLayer>,
    fit: Fit,
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let (mut design, mut template) = design_proof::fixture();
    if std::env::args().nth(1).as_deref() == Some("--defaults") {
        let number = design.number.as_mut().expect("fixture number");
        number.start_from = 1;
        number.rgb = [0; 3];
        return Ok(serde_json::to_writer(io::stdout().lock(), &design)?);
    }

    // All four combinations are exercised in the digital paper fixture.
    template.allowed_features.extend([
        Features {
            number: true,
            qr: false,
        },
        Features {
            number: false,
            qr: true,
        },
    ]);
    let mut input = io::stdin().lock();
    let mut metadata = String::new();
    input.by_ref().take(16 * 1024).read_line(&mut metadata)?;
    let draft: Draft = serde_json::from_str(&metadata)?;
    let mut artwork = Vec::new();
    input.take(5 * 1024 * 1024 + 1).read_to_end(&mut artwork)?;
    design.quantity = draft.quantity;
    design.number = draft.number;
    design.qr = draft.qr;
    let artwork = if artwork.is_empty() {
        None
    } else {
        design.artwork = Some(ArtworkRef {
            asset_id: "fixture-upload".into(),
            sha256: Sha256::digest(&artwork).into(),
            fit: draft.fit,
        });
        Some(artwork)
    };
    let access = Access {
        scope: design.scope.clone(),
        actor_id: "fixture-organizer".into(),
        action: Action::Prepare,
    };
    let proof = design.render_proof(&access, &template, artwork)?;
    let (_, png) = proof.preview(&access)?;
    Ok(io::stdout().lock().write_all(png)?)
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let code = match error.downcast_ref::<DesignError>() {
                Some(DesignError::Capacity) => "capacity",
                Some(DesignError::Prefix) => "prefix",
                Some(DesignError::NumberZone) => "numberZone",
                Some(DesignError::QrZone) => "qrZone",
                Some(DesignError::Artwork | DesignError::Render(_)) => "artwork",
                _ if error.is::<serde_json::Error>() => "invalid",
                _ => "unavailable",
            };
            eprintln!("{code}");
            ExitCode::FAILURE
        }
    }
}
