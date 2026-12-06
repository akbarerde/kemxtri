"""Run the onboarding-document adapter tests without building the workspace.

The temporary Cargo package sits outside the workspace and compiles only
`services/core/api/src/organizer/documents.rs`. Run it from the repository
root with `CARGO_BUILD_JOBS=1`.
"""

import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

root = Path(__file__).resolve().parents[4]
module = (root / "services/core/api/src/organizer/documents.rs").as_posix()
manifest = """
[package]
name = "kemxtri-onboarding-documents-check"
version = "0.0.0"
edition = "2024"
publish = false

[dependencies]
base64 = "0.22"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
uuid = { version = "1", features = ["v7"] }
"""
with TemporaryDirectory(prefix="f01-10-documents-check-") as folder:
    scratch = Path(folder)
    (scratch / "src").mkdir()
    (scratch / "Cargo.toml").write_text(manifest, encoding="utf-8")
    (scratch / "Cargo.lock").write_bytes((root / "Cargo.lock").read_bytes())
    (scratch / "src/lib.rs").write_text(f'#[path = "{module}"]\npub mod documents;\n', encoding="utf-8")
    env = dict(os.environ)
    env.setdefault("CARGO_TARGET_DIR", str(root / "target"))
    env.update(CARGO_PROFILE_TEST_DEBUG="0")
    subprocess.run(["cargo", "test", "--offline", "--manifest-path", str(scratch / "Cargo.toml"),
                    "--jobs", "1", "--lib"], env=env, check=True)
