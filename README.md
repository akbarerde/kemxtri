# KEMXTRI Studio

KEMXTRI Studio is a Windows desktop app for making wristbands. You import artwork, prepare the data (generated or imported QR codes and sequential numbers), lay elements out on the canvas, and Generate writes print-ready PDFs. The app is fully offline. There is no sign-in and no server. Projects, artwork, codes, and backups stay on the PC in `%APPDATA%\KEMXTRI Studio`.

This repository holds only Studio. An earlier multi-app system was removed and remains in git history under the tag `archive/full-products-2026-12-09`.

![Tauri](https://img.shields.io/badge/Tauri-2-24C8D8?logo=tauri&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-2024-000000?logo=rust&logoColor=white)
![TypeScript](https://img.shields.io/badge/TypeScript-6-3178C6?logo=typescript&logoColor=white)
![React](https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=black)
![Tailwind CSS](https://img.shields.io/badge/Tailwind_CSS-4-06B6D4?logo=tailwindcss&logoColor=white)
![pnpm](https://img.shields.io/badge/pnpm-11-F69220?logo=pnpm&logoColor=white)

## How it is built

The shell is Tauri 2 on WebView2. The frontend is React 19 with TanStack Router (file-based routes) and TanStack Query, built with Vite 8 and styled with Tailwind CSS v4. The backend is Rust (edition 2024) in module crates under `crates/`, composed by the `src-tauri` crate. Data lives in SQLite through `rusqlite`.

Print output uses `pdf-writer` and `hayro-write`. Previews rasterize with `hayro`, glyph outlines come from `skrifa`, and QR codes from `qrcode`. Commands cross between the frontend and Rust through typed bindings that tauri-specta generates from the command signatures. See `src/lib/ipc/bindings.ts`.

The interface uses shadcn/ui (base-nova style) on Base UI, with Tabler icons and self-hosted Geist, Geist Mono, and Bricolage Grotesque fonts. The app shell follows the shadcn `dashboard-01` block. Vendored components live in `ui/` as the `@kemxtri/ui` package.

## Getting started

You need Windows 10 or 11 with WebView2 (preinstalled on Windows 11), Rust 1.100.0 with the MSVC toolchain and the Visual Studio C++ Build Tools, Node.js 22.13 or newer, and pnpm 11. The Rust version is pinned in `rust-toolchain.toml`, and rustup installs it on first use in this repo. The pnpm version is pinned through `packageManager` in `package.json`; run `corepack enable` to use it automatically.

Install dependencies and start the app:

```bash
pnpm install
pnpm tauri dev
```

The dev server runs on port 3000. No database, server, or account is needed.

To build the installer, run `pnpm tauri build`. It writes `target\release\bundle\nsis\KEMXTRI Studio_<version>_x64-setup.exe`, where the version comes from the root `package.json`. The installer is unsigned. It installs for the current Windows user, adds a Start menu shortcut, and carries the WebView2 bootstrapper. Uninstalling keeps the data folder.

Because the installer is unsigned and releases are promoted manually, run `.\scripts\release-checksums.ps1 -InstallerPath <exe>` after building. Upload the generated `<name>.exe.sha256` beside the installer on the release page, and verify downloads against it before installing. This digest check is the accepted verification for releases; Authenticode signing is not planned unless a certificate is adopted later.

## Data, backups, and logs

Everything Studio stores is in `%APPDATA%\KEMXTRI Studio`:

| Path           | Contents                                                                                                                                                                                     |
| -------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `kemxtri.db`   | The SQLite database. Each module migrates its own tables at startup.                                                                                                                         |
| `assets\`      | Imported artwork (PDF, PNG, or JPG, up to 5 MB). Each file is stored once, named by its SHA-256 and type, for example `<sha256>.pdf`. Files no artwork uses any more are deleted at startup. |
| `backups\`     | `KEMXTRI backup YYYY-MM-DD.zip`, made once a day at startup when there is data. The newest 14 are kept. Restores also leave a `… before restore ….zip` here.                                 |
| `logs\`        | `kemxtri.log` with startup lines, failures, and panics. Past 1 MB it moves to `kemxtri.old.log`.                                                                                             |
| `kemxtri.lock` | Held while the app runs. A second launch hands over to the open window and never touches the data.                                                                                           |

A backup `.zip` holds `backup.json` (app version, time, and schema version per module), a consistent snapshot of `kemxtri.db`, and the referenced `assets\` files. Back up and restore from Settings → Data & backups. The page shows the newest KEMXTRI backup in `backups\` and ignores other zips there. A restore first backs up the current data. It refuses files that are not KEMXTRI backups or that a newer version made. An older backup is migrated up before the swap, and codes, locks, and runs recorded after the backup was taken are preserved for wristbands the restored data still holds.

One project can also move on its own as a `.kemxtri` file. Use Export… on the project page and Import… on the Overview page. The file holds `project.json`, a `project.db` with only that project's rows (wristbands, artwork records, data, the code registry, lock, canvases, and export runs), and its artwork files. Each module lists its per-project tables in `portable_tables()`.

An import keeps the project's IDs, so a reprint after an import is identical to the original print:

- A project that is already on this PC is replaced only after you confirm.
- The remains of a deleted project are replaced.
- Codes shared with another project on this PC raise a warning.
- The code registry is merged, never replaced. Codes this PC issued after the file was made stay registered, retired.
- The rows go in within one transaction.

The material on a wristband is a free-text label kept with the wristband. Studio has no inventory or stock tracking.

If the app can't start, it shows the reason and the log path in a dialog. Data saved by a newer KEMXTRI Studio is refused rather than changed. Set `KEMXTRI_DATA_DIR` to use another data folder, for example to try something without touching the real data. The single-instance lock is per data folder, so such a run does not take over the normal one. Keep that folder local to the operator account: [docs/DEPLOYMENT.md](docs/DEPLOYMENT.md) lists the folder checks this trust model needs on a production machine.

Artwork JPGs are decoded in full at import, so a damaged file is refused there. A JPG whose EXIF orientation turns or mirrors it is refused too, because it would print other than Windows shows it. Generate writes the PDF and the data file only after it has recorded the run and locked the codes. If the app closes mid-publish, the staged files are finished at the next start.

While a wristband is still locked from its last Generate, the Generate dialog offers Reprint sheets "PAGE. a" to "PAGE. b", exactly as printed. The latest "All rows" run and the "New rows only" runs after it decide which rows each PAGE holds. A reprint writes only the PDF, is logged as a run, and leaves the lock and "New rows only" as they are.

## Language

Settings → General switches the whole app between English (the default) and Bahasa Indonesia: numbers and dates (10.000, 0,1 mm) and backend messages included. Copy lives in `src/lib/i18n/{en,id}/` by area. English is the source of the keys, and TypeScript checks that Indonesian has every one. The backend sends each message as a key into `src/lib/i18n/{en,id}/errors.ts` with its slot values, so a new message in Rust needs its key in both catalogs. A key the catalog lacks falls back to the backend's log text. Printed sheets, file names, data files, and the log do not depend on the language.

## Scripts

Run from the repository root.

| Command             | Description                                                       |
| ------------------- | ----------------------------------------------------------------- |
| `pnpm dev`          | Start the frontend dev server (Studio on port 3000)               |
| `pnpm tauri dev`    | Start Studio with the Tauri shell                                 |
| `pnpm tauri build`  | Build the release app and its NSIS installer                      |
| `pnpm build`        | Build the frontend for production                                 |
| `pnpm typecheck`    | Type-check with `tsc --noEmit`                                    |
| `pnpm lint`         | Lint with ESLint                                                  |
| `pnpm format`       | Format code and config files with Prettier                        |
| `pnpm format:check` | Check Prettier formatting of code and config files                |
| `pnpm rust:lint`    | Run Clippy with warnings as errors and check rustfmt              |
| `pnpm bindings`     | Regenerate the typed IPC bindings from the Rust commands          |
| `pnpm check`        | The full gate: typecheck, lint, build, format:check and rust:lint |

The [justfile](justfile) lists the common commands (`just install`, `just check`, `just test`, `just generate`, `just installers`).

### Typed IPC bindings

`src/lib/ipc/bindings.ts` is generated from the Rust commands, their types, and the constants they export (`CANVAS_LIMITS`: the canvas ranges, panel inset, and element count used by the editor and the backend checks). Never edit it by hand. After changing a command, a DTO, or an exported constant, run `pnpm bindings` (or `pnpm tauri dev`, whose debug build rewrites the file on startup) and commit the updated file.

## Project structure

```text
kemxtri/
├── src/                  # React frontend: routes/, features/, components/, lib/ (ipc, i18n)
├── src-tauri/            # crate kemxtri-studio: commands/, workflows/, SQLite store
├── crates/
│   ├── kernel/           # crate kemxtri-kernel: units, geometry, color, ids, clock, messages
│   ├── engine/           # print engine: PDF compose and inspect, raster, QR, glyphs
│   ├── artwork/          # artwork files and their records
│   ├── dataset/          # columns, rows, and the issued-code registry
│   ├── merge/            # canvas layout elements and presets
│   ├── projects/         # projects and their wristbands
│   ├── export/           # generation runs and history queries
│   ├── project-file/     # .kemxtri containers, row copy, and the migration framework
│   └── production/       # numbering, QC, and shipping rules (library only, not wired into Studio)
├── ui/                   # @kemxtri/ui: shadcn/ui components, brand, design tokens
├── docs/                   # PRODUCT.md, DESIGN.md, DEPLOYMENT.md
├── scripts/              # release-checksums.ps1
├── .github/workflows/    # CI
├── Cargo.toml  rust-toolchain.toml  rustfmt.toml
├── package.json  pnpm-lock.yaml  pnpm-workspace.yaml (settings only)
├── tsconfig.json  eslint.config.js  vite.config.ts  components.json
├── justfile  .editorconfig
└── README.md  SECURITY.md  LICENSE
```

### Architecture rules

The kernel crate (`crates/kernel`) and each module's `domain` layer stay pure. They contain no IO, serialization, database, or framework code, and no `kemxtri-engine`. Modules reach the engine through their `infrastructure` adapters. One example is the artwork module's PDF inspector.

Module crates never depend on each other. The composition root in `src-tauri` wires them together, and cross-module use cases (the Dashboard overview, previews, canvas checks, Generate, dataset commands that change the quantity, and delete cascades) live in `src-tauri/src/workflows/`.

Each module owns its tables, prefixed with the module name, and registers its migrations in `src-tauri/src/db.rs` through `kemxtri-project-file`.

The frontend calls Tauri only through `src/lib/ipc/` (the generated bindings, plus `files.ts` for the file dialog and file drops and `window.ts` for the window buttons). ESLint rejects `@tauri-apps/api/core` imports elsewhere.

Unit tests live next to the code they cover, in a crate's `tests/` folder or a workflow `#[cfg(test)]` module.

## Design system

The UI follows the shadcn/ui preset [`b3QwSmxns`](https://ui.shadcn.com/create?preset=b3QwSmxns): Nova style (compact), Zinc base with a Lime theme and charts, Geist font (Bricolage Grotesque for headings), Tabler icons, and a 10px base radius. The package in `ui/` holds the components the app uses. Add others with the CLI when a screen needs them:

```bash
pnpm dlx shadcn@latest add <component> -c ui
```

Import components, hooks, and utilities from the `@kemxtri/ui` package:

```tsx
import { Button } from "@kemxtri/ui/components/button"
import { cn } from "@kemxtri/ui/lib/utils"

export function SaveButton({ className }: { className?: string }) {
  return <Button className={cn("w-full", className)}>Save changes</Button>
}
```

The CLI writes dependency versions into `ui/package.json`. Keep versions as ranges consistent with the root `package.json`, since `ui/` is installed from the root lockfile.

## Code style

Prettier is configured with no semicolons, double quotes, trailing commas (`es5`), and 80-character lines. It sorts Tailwind classes automatically, including inside `cn()` and `cva()`.

ESLint uses the TanStack config in the root `eslint.config.js`, plus the IPC boundary rule above. TypeScript runs in strict mode from the root `tsconfig.json`. UI copy and documentation are written in English.

## Contributing

Contributions are limited to authorized team members and collaborators.

1. Create a feature branch from the default branch.
2. Run `pnpm check` before every commit and pull request. It runs typecheck, lint, build, format:check, and rust:lint, and all of them must pass.
3. Never edit a migration step once Studio could have applied it, including a dev build on real data. Add a new step instead.
4. Dependency versions are declared once, in the root `package.json` and `ui/package.json`. Workspace crates and external crates are declared once in the root `Cargo.toml` (`[workspace.dependencies]`); member crates opt in with `.workspace = true`.
5. Write commit messages using [Conventional Commits](https://www.conventionalcommits.org) (`feat:`, `fix:`, `docs:`, and so on).

## Security

Please do not report vulnerabilities in public issues. Use the repository's Security tab → Report a vulnerability, as described in [SECURITY.md](SECURITY.md).

## License

Copyright © 2026 KEMXTRI. All rights reserved.

This is proprietary software; see [LICENSE](LICENSE). Third-party components remain under their own licenses.
