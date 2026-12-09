# KEMXTRI Studio

**KEMXTRI Studio** (`apps/studio`) is a fully offline Windows desktop app for making wristbands: import artwork, generate or import QR codes and sequential numbers, lay them out on a sheet, and export print-ready PDFs. There is no sign-in and no server: projects, artwork, codes and backups all live on the PC in `%APPDATA%\KEMXTRI Studio`. It is built with [Tauri 2](https://tauri.app), a [TanStack Router](https://tanstack.com/router) frontend, and a Rust backend organized as module crates wired together by the `src-tauri` composition root, in a pnpm + Turborepo workspace.

This repository is Studio-only. The former multi-app system (Console, the web apps, and the Core API/Worker) was removed; it remains in git history under the tag `archive/full-products-2026-12-09`.

![Tauri](https://img.shields.io/badge/Tauri-2-24C8D8?logo=tauri&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-2024-000000?logo=rust&logoColor=white)
![TypeScript](https://img.shields.io/badge/TypeScript-6-3178C6?logo=typescript&logoColor=white)
![React](https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=black)
![Tailwind CSS](https://img.shields.io/badge/Tailwind_CSS-4-06B6D4?logo=tailwindcss&logoColor=white)
![pnpm](https://img.shields.io/badge/pnpm-11-F69220?logo=pnpm&logoColor=white)

The reference PDFs the sheet layout was measured from are in [docs/reference/](docs/reference/).

## Tech stack

| Area          | Tools                                                                                                                                  |
| ------------- | -------------------------------------------------------------------------------------------------------------------------------------- |
| Desktop shell | [Tauri 2](https://tauri.app) (WebView2 on Windows)                                                                                     |
| Frontend      | [TanStack Router](https://tanstack.com/router) (file-based routing) and [TanStack Query](https://tanstack.com/query), React 19, Vite 8 |
| Backend       | Rust (edition 2024): `kernel`, module crates, and the `src-tauri` composition root; SQLite via `rusqlite`                              |
| Print engine  | `pdf-writer` and `hayro-write` (PDF output), `hayro` (preview raster), `skrifa` (glyph outlines), `qrcode`                             |
| IPC           | [tauri-specta](https://github.com/specta-rs/tauri-specta) generates typed TypeScript bindings from Rust commands                       |
| UI            | [shadcn/ui](https://ui.shadcn.com) (`base-nova` style) on [Base UI](https://base-ui.com); app shell from the `dashboard-01` block      |
| Styling       | Tailwind CSS v4 (CSS-first config), `tw-animate-css`, `class-variance-authority`                                                       |
| Icons & fonts | [Tabler Icons](https://tabler.io/icons); Geist, Geist Mono, and Bricolage Grotesque (self-hosted)                                      |
| Tooling       | pnpm workspaces, Turborepo, TypeScript (strict), ESLint (TanStack config), Prettier, Clippy, rustfmt                                   |

## Getting started

### Prerequisites

- **Windows 10/11** with **WebView2** (preinstalled on Windows 11)
- **Rust** 1.100.0 with the MSVC toolchain (pinned in `rust-toolchain.toml`; rustup installs it on first use in this repo) and the Visual Studio C++ Build Tools
- **Node.js** ≥ 22.13 (required by pnpm 11)
- **pnpm** 11 (the exact version is pinned in `package.json` via `packageManager`; run `corepack enable` to use it automatically)

### Install and run

```bash
pnpm install
pnpm tauri:studio dev
```

`pnpm tauri:studio dev` starts Studio on port 3000. No database, server, or account is needed.

### Build the installer

```bash
pnpm studio:build
```

This writes `target\release\bundle\nsis\KEMXTRI Studio_<version>_x64-setup.exe`; the version is the root `package.json`'s. The installer is unsigned, installs for the current Windows user (no administrator rights), adds a Start menu shortcut, and carries the WebView2 bootstrapper. Uninstalling keeps the data folder. Because the installer is unsigned and promoted manually, run `.\scripts\release-checksums.ps1 -InstallerPath <exe>` after building and upload the generated `<name>.exe.sha256` digest beside the installer on the release page; verify downloads against it before installing.

## Data, backups and logs

Everything Studio stores is in `%APPDATA%\KEMXTRI Studio`:

| Path           | Contents                                                                                                                                                                                    |
| -------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `kemxtri.db`   | The SQLite database. Each module migrates its own tables at startup.                                                                                                                        |
| `assets\`      | Imported artwork (PDF, PNG or JPG, up to 5 MB). Each file is stored once, named by its SHA-256 and type, for example `<sha256>.pdf`. Files no artwork uses any more are deleted at startup. |
| `backups\`     | `KEMXTRI backup YYYY-MM-DD.zip`: made once a day at startup when there is data. The newest 14 are kept. Restores also leave a `… before restore ….zip` here.                                |
| `logs\`        | `kemxtri.log`: startup lines, failures and panics. Past 1 MB it moves to `kemxtri.old.log`.                                                                                                 |
| `kemxtri.lock` | Held while the app runs: a second launch hands over to the open window and never touches the data.                                                                                          |

A backup `.zip` holds `backup.json` (app version, time and schema version per module), a consistent snapshot of `kemxtri.db`, and `assets\`. Back up and restore from **Settings → Data & backups**, which shows the newest KEMXTRI backup in `backups\` (other zips there are ignored). A restore first backs up the current data, and refuses a file that isn't a KEMXTRI backup or one made by a newer version. A backup from an older version is migrated up.

Artwork JPGs are decoded in full at import, so a damaged file is refused there. A JPG whose EXIF orientation turns or mirrors it is refused too, because it would print other than Windows shows it. Generate writes the PDF and the data file only after it has recorded the run and locked the codes. If the app closes mid-publish, the staged files are finished at the next start.

**Reprints.** While a wristband is still locked from its last Generate, the Generate dialog offers **Reprint sheets** "PAGE. a" to "PAGE. b", exactly as printed: the latest "All rows" run and the "New rows only" runs after it decide which rows each PAGE holds. A reprint writes only the PDF, is logged as a run, and leaves the lock and "New rows only" as they are.

One project can move on its own as a `.kemxtri` file. Use **Export…** on the project page, and **Import…** on the Overview page. The file holds `project.json`, a `project.db` with only that project's rows (wristbands, artwork records, data, the code registry, lock, canvases and export runs), and its artwork files. Each module lists its per-project tables in `portable_tables()`.

An import keeps the project's IDs, so a reprint after an import is identical:

- A project that is already on this PC is replaced only after you confirm.
- The remains of a deleted project are replaced.
- Codes shared with another project on this PC raise a warning.
- The code registry is merged, never replaced: codes this PC issued after the file was made stay registered, retired.
- The rows go in within one transaction.

The material on a wristband is a free-text label kept with the wristband; there is no inventory or stock tracking in Studio.

If the app can't start, it shows the reason and the log path in a dialog. Data saved by a newer KEMXTRI Studio is refused rather than changed. Set `KEMXTRI_DATA_DIR` to use another data folder, for example to try something without touching the real data; the single-instance lock is per data folder, so such a run does not take over the normal one.

**Language.** Settings → General switches the whole app between English (the default) and Bahasa Indonesia, including numbers and dates (10.000, 0,1 mm) and the backend's messages. The copy lives in `lib/i18n/{en,id}/` by area; `en` is the source of the keys and TypeScript checks that `id` has every one. The backend sends each message as a key into `lib/i18n/{en,id}/errors.ts` with the values of its slots, so **a new message in Rust needs its key in both catalogs**; a key the catalog lacks falls back to the backend's log text. Printed sheets, file names, data files and the log never depend on the language.

## Scripts

Run from the repository root. Turborepo runs the JavaScript tasks across all workspaces.

| Command             | Description                                                       |
| ------------------- | ----------------------------------------------------------------- |
| `pnpm tauri`        | Shortcut for `pnpm tauri:studio` (`dev`, `build`)                 |
| `pnpm tauri:studio` | The Tauri CLI for Studio (`dev`, `build`)                         |
| `pnpm studio:build` | Build the release app and its NSIS installer                      |
| `pnpm dev`          | Start the frontend dev server (Studio on port 3000)               |
| `pnpm build`        | Build all workspaces for production                               |
| `pnpm typecheck`    | Type-check all workspaces with `tsc --noEmit`                     |
| `pnpm lint`         | Lint all workspaces with ESLint                                   |
| `pnpm format`       | Format code and config files with Prettier                        |
| `pnpm format:check` | Check Prettier formatting of code and config files                |
| `pnpm rust:lint`    | Run Clippy with warnings as errors and check rustfmt              |
| `pnpm bindings`     | Regenerate the typed IPC bindings from the Rust commands          |
| `pnpm check`        | The full gate: typecheck, lint, build, format:check and rust:lint |

The [justfile](justfile) lists the common commands (`just install`, `just check`, `just test`, `just generate`, `just installers`).

### Typed IPC bindings

`apps/studio/src/lib/ipc/bindings.ts` is generated from the Rust commands, their types and the constants they export (`CANVAS_LIMITS`: the canvas ranges, panel inset and element count, used by the editor and the backend checks). Never edit it by hand: after changing a command, a DTO or an exported constant, run `pnpm bindings` (or `pnpm tauri:studio dev`, whose debug build rewrites the file on startup) and commit the updated file.

## Project structure

```text
kemxtri/
├── apps/
│   └── studio/                   # @kemxtri/native-studio: wristband app (Tauri, port 3000)
│       ├── src/                  #   React frontend: routes/, features/, components/, lib/ (ipc, i18n)
│       └── src-tauri/            #   crate kemxtri-studio: commands/, workflows/, SQLite store
├── services/core/
│   ├── shared-kernel/            # crate kemxtri-kernel: units, geometry, color, ids, clock, messages
│   └── modules/                  # library crates kemxtri-<directory>
│       └── production/ engine/ artwork/ dataset/ merge/ export/ projects/ project-file/
│                                 # the Studio production toolkit the app is composed from
├── packages/
│   ├── ui/components/            # @kemxtri/ui: shadcn/ui components, brand, design tokens
│   └── config/{eslint,typescript}/   # @kemxtri/eslint-config, @kemxtri/typescript-config
├── docs/
│   └── reference/                # sheet-layout reference PDFs the print engine was measured from
├── .github/workflows/            # CI
├── Cargo.toml  rust-toolchain.toml  rustfmt.toml  package.json  pnpm-workspace.yaml  turbo.json
├── justfile  .editorconfig
└── README.md  SECURITY.md  LICENSE
```

### Architecture rules

- `services/core/shared-kernel` (`kemxtri-kernel`) and each module's `domain` layer must stay pure: no IO, serialization, database, or framework crates, and no `kemxtri-engine`. Modules reach the engine through their `infrastructure` adapters (for example, the artwork module's PDF inspector).
- Module crates never depend on each other; the composition root (`src-tauri`) wires them together. Cross-module read models and use cases (the dashboard overview, previews, canvas checks, Generate, the wristband status, dataset commands that change the quantity, and delete cascades) live in `src-tauri/src/workflows/`.
- Each module owns its tables, prefixed with the module name (`projects_…`), and registers its migrations in `src-tauri/src/db.rs` (via `kemxtri-project-file`).
- The frontend calls Tauri only through `src/lib/ipc/` (the generated bindings, plus `files.ts` for the file dialog and file drops and `window.ts` for the window buttons); ESLint rejects `@tauri-apps/api/core` imports elsewhere.
- These rules are checked in code review.

Unit tests live next to the code they cover (`tests/` of a crate, workflow `#[cfg(test)]` modules).

## Design system

The UI is based on the shadcn/ui preset [`b3QwSmxns`](https://ui.shadcn.com/create?preset=b3QwSmxns): **Nova** style (compact), **Zinc** base with a **Lime** theme and charts, **Geist** font (Bricolage Grotesque for headings), **Tabler** icons, 10px base radius. `packages/ui/components` holds the components the app uses; add others with the CLI when a screen needs them:

```bash
pnpm dlx shadcn@latest add <component> -c packages/ui/components
```

Import components, hooks, and utilities from the `@kemxtri/ui` package:

```tsx
import { Button } from "@kemxtri/ui/components/button"
import { cn } from "@kemxtri/ui/lib/utils"

export function SaveButton({ className }: { className?: string }) {
  return <Button className={cn("w-full", className)}>Save changes</Button>
}
```

The CLI writes dependency versions into `package.json`: move them to the `catalog:` in `pnpm-workspace.yaml` (ESLint's `pnpm/json-enforce-catalog` rejects anything else, and `--fix` moves it for you).

## Code style

- **Prettier:** no semicolons, double quotes, trailing commas (`es5`), 80-character lines. Tailwind classes are sorted automatically, including inside `cn()` and `cva()`.
- **ESLint:** `@tanstack/eslint-config` and `eslint-plugin-pnpm`, shared through [packages/config/eslint](packages/config/eslint/index.js); a workspace's `eslint.config.js` only adds its own rules.
- **TypeScript:** strict mode in every workspace.
- **UI copy and documentation:** English.

## Contributing

Contributions are limited to authorized team members and collaborators.

1. Create a feature branch from the default branch.
2. Run `pnpm check` before every commit and pull request: it runs typecheck, lint, build, format:check and rust:lint, and all of them must pass.
3. Never edit a migration step once Studio could have applied it (including a dev build on real data); add a new step instead.
4. Every dependency version lives once, in the `catalog:` of `pnpm-workspace.yaml`; `package.json` files say `"catalog:"`. TypeScript options live in `@kemxtri/typescript-config`, and each workspace's `tsconfig.json` extends it. Workspace crates and external crates are declared once in the root `Cargo.toml` (`[workspace.dependencies]`); crates say `.workspace = true`.
5. Write commit messages using [Conventional Commits](https://www.conventionalcommits.org) (`feat:`, `fix:`, `docs:`, …).

## Security

Please don't report vulnerabilities in public issues. Use the repository's **Security** tab → **Report a vulnerability**, as described in [SECURITY.md](SECURITY.md).

## License

Copyright © 2026 KEMXTRI. All rights reserved.

This is proprietary software; see [LICENSE](LICENSE). Third-party components remain under their own licenses.
