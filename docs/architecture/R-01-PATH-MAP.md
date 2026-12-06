# R-01 · Peta jalur lama ke baru

R-01 menyamakan repositori dengan [KEMXTRI.md §5](../../KEMXTRI.md#5-monorepo-structure) ([ADR 0014](../adr/0014-repository-layout-erp-and-studio-crates.md)). Tidak ada perilaku yang berubah: semua perubahan adalah pemindahan berkas, penggantian nama paket/crate, pembaruan path dan penghapusan yang tidak terpakai. Dokumen ini membantu me-rebase cabang yang dibuat sebelum R-01 (basis `51e3353`).

## Cara me-rebase cabang lama

1. `git rebase -X find-renames=30% <R-01>`. Dua berkas turun di bawah ambang bawaan 50% karena hampir setiap barisnya memuat tautan yang diperbarui: `docs/TEST-AND-UAT-PLAN.md` (kini `docs/architecture/TEST-AND-UAT-PLAN.md`) dan `packages/sdk/api-client/src/index.ts` (kini `src/core/index.ts`).
2. Berkas **baru** di jalur lama tidak ikut dipindahkan oleh git. Pindahkan dengan `git mv` sesuai tabel di bawah (mis. `crates/modules/<x>/…` → `services/core/modules/<x>/…`, dokumen tugas baru `docs/F0x-*.md` → `docs/evidence/`).
3. Terapkan penggantian nama pada isi file (urutan penting):
   ```bash
   git grep -lE 'kemxtri[-_]core[-_](api|worker)|@workspace/' -- . ':!pnpm-lock.yaml' | xargs sed -i -E \
     's#kemxtri-core-api#kemxtri-api#g; s#kemxtri_core_api#kemxtri_api#g; s#kemxtri-core-worker#kemxtri-worker#g; s#kemxtri_core_worker#kemxtri_worker#g;
      s#@workspace/core-api-client#@kemxtri/api-client/core#g; s#@workspace/session/web#@kemxtri/auth-client/session/web#g;
      s#@workspace/session#@kemxtri/auth-client/session#g; s#@workspace/#@kemxtri/#g'
   ```
4. Jalankan `pnpm install` (lockfile berubah) lalu `pnpm check`. Jangan menyelesaikan konflik `Cargo.lock` / `pnpm-lock.yaml` dengan tangan: ambil versi R-01 lalu jalankan `cargo update -w --offline` / `pnpm install --lockfile-only`.

## Awalan path (lama → baru)

| Lama | Baru |
| --- | --- |
| `crates/kernel/` | `services/core/shared-kernel/` |
| `crates/postgres/` | `services/core/platform/` |
| `crates/modules/<m>/` (`activities`, `artwork`, `dataset`, `export`, `finance`, `inventory`, `merge`, `organizer`, `partners`, `projects`, `purchasing`, `sales`, `studio-directory`) | `services/core/modules/<m>/` |
| `crates/organizer-core/` | `services/core/modules/organizer-core/` |
| `crates/engine/`, `crates/production/`, `crates/project-file/` | `services/core/modules/engine/`, `…/production/`, `…/project-file/` |
| `crates/desktop-session/` | `apps/native/shared/desktop-session/` |
| `services/core/api/`, `services/core/worker/`, `services/core/migrations/` | tidak berubah |
| `apps/web/*`, `apps/native/*` | tidak berubah (hanya nama paket) |
| `packages/ui/` | `packages/ui/components/` |
| `packages/eslint-config/` | `packages/config/eslint/` |
| `packages/typescript-config/` | `packages/config/typescript/` |
| `packages/api-client/src/{commands.gen,events,http,index,query}.ts` | `packages/sdk/api-client/src/rpc/…` |
| `packages/sdk/api-client/src/index.ts` | `packages/sdk/api-client/src/core/index.ts` (`src/generated/` tetap) |
| `packages/sdk/auth-client/src/index.ts` | tidak berubah |
| `packages/session/src/{index,messages,session,sign-in-page,web-account}.ts(x)` | `packages/sdk/auth-client/src/session/…` |
| `deploy/dev/compose.yaml` | `compose.yaml` |
| `deploy/dev/.env.example` | `.env.example` |
| `deploy/dev/roles.sql`, `deploy/prod/roles.sql` (identik) | `infra/docker/postgres-roles.sql` |
| `deploy/prod/web.Dockerfile` | `infra/docker/web.Dockerfile` |
| `deploy/prod/Caddyfile`, `deploy/idp/idp.caddy` | `infra/proxy/Caddyfile`, `infra/proxy/idp.caddy` |
| `deploy/prod/README.md`, `GO-LIVE.md`, `F01-05-REHEARSAL.md` | `docs/runbooks/PRODUCTION-DEPLOYMENT.md`, `GO-LIVE.md`, `F01-05-REHEARSAL.md` |
| `deploy/idp/README.md` | `docs/runbooks/IDENTITY-PROVIDER.md` |
| `deploy/prod/*` (sisanya) | `infra/deployment/prod/*` |
| `deploy/idp/*` (sisanya) | `infra/deployment/idp/*` |
| `deploy/rehearsal/*` | `infra/deployment/rehearsal/*` |
| `tests/fixtures/f01-10/` | `tests/contract/fixtures/f01-10/` |
| `tests/contract/`, `tests/load/`, `contracts/openapi/` | tidak berubah |
| `docs/KEMXTRI.md` | `KEMXTRI.md` |
| `docs/superpowers/` | dihapus (riwayat ada di git sebelum R-01) |
| `docs/{adr,evidence,fixtures,reference}/` | tidak berubah |
| `docs/F0*-*.md` (dokumen tugas) | `docs/evidence/` |

### Dokumen di `docs/`

| Lama | Baru |
| --- | --- |
| `docs/API-AND-INTEGRATIONS.md`, `ARCHITECTURE.md`, `DESIGN.md`, `TEST-AND-UAT-PLAN.md` | `docs/architecture/` |
| `docs/BRD.md`, `PRD.md`, `BUSINESS-RULES.md`, `PILOT-BUDGET.md`, `ROADMAP-AND-DECISIONS.md`, `TASKS.md`, `IMPLEMENTATION-THREADS.md` | `docs/business/` |
| `docs/ERD.md`, `DATA-DICTIONARY.md`, `HUB-DATA-MIGRATION.md` | `docs/database/` |
| `docs/SECURITY-AND-PRIVACY.md`, `O-11-IDENTITY-VERIFICATION-CHANNELS.md` | `docs/security/` |
| `docs/STANDARD-OPERATING-PROCEDURES.md` | `docs/runbooks/` |
| `docs/F01-08-RELIABILITY-EVIDENCE.md`, `F01-10-DATA-CONTROLS.md`, `F02-05-ACTIVITY-EVIDENCE.md`, `F02-06-ACTUAL-TIMING-EVIDENCE.md`, `F03-01-CATALOG-AND-PRINT.md`, `F03-04-BITESHIP.md`, `F03-05-XENDIT.md`, `F05-02-EVIDENCE.md`, `F06-11-RECOVERY-REHEARSAL.md` | `docs/evidence/` |
| `docs/README.md` | tidak berubah (indeks) |

Heading, anchor (`#f01-06`, `#g-vps`, …), centang dan isi `TASKS.md` serta `IMPLEMENTATION-THREADS.md` tidak diubah; hanya tautan relatif yang diperbarui. Tabel bukti bertanggal di `tests/contract/README.md`, `docs/evidence/*`, `docs/reference/f01-06/*` dan `docs/runbooks/F01-05-REHEARSAL.md` mencatat perintah dan path seperti saat dijalankan; nama lama di dalamnya dibaca lewat peta ini.

## Nama crate dan paket

| Lama | Baru |
| --- | --- |
| crate `kemxtri-core-api` (lib `kemxtri_core_api`, binary `kemxtri-core-api[.exe]`) | `kemxtri-api` (`kemxtri_api`, `kemxtri-api[.exe]`) |
| crate `kemxtri-core-worker` (binary `kemxtri-core-worker[.exe]`) | `kemxtri-worker` (`kemxtri-worker[.exe]`) |
| `kemxtri-kernel`, `kemxtri-postgres`, `kemxtri-organizer`, `kemxtri-organizer-core`, `kemxtri-engine`, … | tidak berubah |
| `@workspace/ui` | `@kemxtri/ui` (subpath `components/*`, `lib/*`, `hooks/*`, `brand/*`, `globals.css` sama) |
| `@workspace/eslint-config`, `@workspace/typescript-config` | `@kemxtri/eslint-config`, `@kemxtri/typescript-config` |
| `@workspace/api-client` | `@kemxtri/api-client` |
| `@workspace/core-api-client` | `@kemxtri/api-client/core` |
| `@workspace/auth-client` | `@kemxtri/auth-client` |
| `@workspace/session` | `@kemxtri/auth-client/session` |
| `@workspace/session/web` | `@kemxtri/auth-client/session/web` |
| paket `main`, `auth`, `organizer`, `team` | `@kemxtri/web-main`, `@kemxtri/web-auth`, `@kemxtri/web-organizer`, `@kemxtri/web-team` |
| paket `console`, `studio` | `@kemxtri/native-console`, `@kemxtri/native-studio` |

## Skrip dan perintah

| Lama | Baru |
| --- | --- |
| `cargo … -p kemxtri-core-api` / `-p kemxtri-core-worker` | `-p kemxtri-api` / `-p kemxtri-worker` |
| `--features kemxtri-core-api/client-types` | `--features kemxtri-api/client-types` |
| `pnpm --filter console …`, `--filter studio …`, `--filter organizer …`, `--filter main …` | `--filter @kemxtri/native-console …`, `@kemxtri/native-studio`, `@kemxtri/web-organizer`, `@kemxtri/web-main` |
| `pnpm --filter @workspace/core-api-client generate` | `pnpm --filter @kemxtri/api-client generate` |
| `docker compose -f deploy/dev/compose.yaml up -d` (`pnpm dev:db`) | `docker compose up -d` dari root (`pnpm dev:db`); kredensial di `.env` root, bukan `deploy/dev/.env`. Nama project (`kemxtri-dev`) dan volume tidak berubah |
| `node deploy/prod/deploy.mjs` (`pnpm prod:deploy`) | `node infra/deployment/prod/deploy.mjs`; `.env.deploy` berada di `infra/deployment/prod/` |
| `docker build -f deploy/prod/web.Dockerfile` | `infra/docker/web.Dockerfile` (konteks tetap root repo) |
| `tests/contract/*` yang menunjuk `deploy/…` atau `crates/…` | sudah diperbarui ke path baru |
| `pnpm api:client`, `pnpm api:core`, `pnpm organizer:types`, `pnpm bindings`, `pnpm check`, `pnpm rust:lint`, `pnpm dev:api`, `pnpm dev:worker` | nama sama; target keluaran RPC: `packages/sdk/api-client/src/rpc/commands.gen.ts` |

Port dev tetap: main 3000, auth 3001, organizer 3002, team 3003, Console 3004, Studio 3005; PostgreSQL dev 5433. Path runtime di VPS (`/opt/kemxtri/deploy/layouts`, `deploy/studio-drain.tsv`, `deploy.verified`, …) tidak berubah; hanya path berkas repositori di dalam checkout rilis yang berubah.

## Berkas yang dihapus dan alasannya

| Dihapus | Alasan |
| --- | --- |
| `docs/superpowers/**` (57 spesifikasi dan rencana) | Diminta; riwayat tetap di git. Komentar kode yang menunjuk ke sana diganti. |
| `deploy/prod/roles.sql` | Identik byte-per-byte dengan `deploy/dev/roles.sql`; keduanya kini `infra/docker/postgres-roles.sql`. |
| `packages/api-client/{package.json,tsconfig.json,eslint.config.js}`, `packages/session/{package.json,tsconfig.json,eslint.config.js}` | Digabung ke `packages/sdk/api-client` dan `packages/sdk/auth-client`. |
| `packages/ui/src/{hooks,lib}/.gitkeep` | Direktori sudah berisi berkas lain. |
| dependensi `kemxtri-production` di `kemxtri-studio` | Tidak ada `use kemxtri_production` di crate itu. |
| dependensi `libc` di `kemxtri-api` dan `libc` di `[workspace.dependencies]` | Tidak dipakai di source mana pun. |
| dependensi npm `@tauri-apps/plugin-dialog` di Console | Tidak diimpor dari TypeScript Console (plugin Rust tetap terpasang). |

## Verifikasi

Hasil gerbang R-01 dicatat pada commit akhir cabang `impl/r-01`.
