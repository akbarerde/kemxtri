"""Run the Console backup-retention unit tests without building the Tauri app.

The temporary Cargo package sits outside the workspace. It compiles only
`state.rs` and `backups.rs` from the Console crate with the Kernel and
desktop-session crates, so no WebView or Tauri build is involved.
"""

import os
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory

root = Path(__file__).resolve().parents[4]
sources = root / "apps/native/console/src-tauri/src"
kernel = (root / "services/core/shared-kernel").as_posix()
desktop = (root / "apps/native/shared/desktop-session").as_posix()
manifest = f"""
[package]
name = "kemxtri-f01-10-console-check"
version = "0.0.0"
edition = "2024"
publish = false

[dependencies]
kemxtri-desktop-session = {{ path = "{desktop}" }}
kemxtri-kernel = {{ path = "{kernel}" }}
serde = {{ version = "1", features = ["derive"] }}
serde_json = "1"
sha2 = "0.10"
specta = {{ version = "=2.0.0-rc.28", features = ["derive"] }}
tempfile = "3"
ureq = {{ version = "3", default-features = false, features = ["rustls", "json"] }}
winapi-util = "=0.1.11"
"""
code = f"""#![allow(dead_code)]
#[path = "{(sources / 'state.rs').as_posix()}"]
mod state;
#[path = "{(sources / 'backups.rs').as_posix()}"]
mod backups;
"""
with TemporaryDirectory(prefix="f01-10-console-check-") as temporary:
    scratch = Path(temporary)
    (scratch / "src").mkdir()
    (scratch / "Cargo.toml").write_text(manifest, encoding="utf8")
    (scratch / "Cargo.lock").write_bytes((root / "Cargo.lock").read_bytes())
    (scratch / "src/lib.rs").write_text(code, encoding="utf8")
    env = os.environ.copy()
    env.setdefault("CARGO_TARGET_DIR", str(root / "target"))
    env.update(CARGO_PROFILE_DEV_DEBUG="0", CARGO_PROFILE_TEST_DEBUG="0")
    result = subprocess.run(["cargo", "test", "--offline", "--manifest-path", str(scratch / "Cargo.toml"),
                    "--jobs", "1", "backups::tests"], env=env, check=True, capture_output=True, text=True)
    print(result.stdout, end="")
    print(result.stderr, end="", file=sys.stderr)
    expected = 14
    passed = [int(count) for count in re.findall(r"test result: ok\. (\d+) passed; 0 failed", result.stdout)]
    assert passed == [expected], f"expected {expected} passing tests, saw {passed}"
