# KEMXTRI - System Architecture & Technical Blueprint

> Integrated Activity & Commerce Platform

| Document metadata | Value |
| --- | --- |
| Document | KEMXTRI.md |
| Version | 1.1.0-draft.78 |
| Status | Draf arsitektur rilis pertama, wawancara produk dan wawancara lanjutan untuk pilot selesai |
| Date | 2026-12-05 |
| Architecture | Multi-Crate Modular Monolith, Clean Architecture, DDD |
| Repository | Monorepo |
| Audience | Product, engineering, design, operations, security |

Dokumen ini menggabungkan baseline arsitektur v1.0.0 dengan 90 keputusan wawancara awal untuk rilis pertama dan 11 keputusan lanjutan untuk pilot. Aturan produk tercantum pada alur terkait. Nama endpoint, tabel, dan pembagian fase merupakan usulan implementasi. Prioritas sebelum pilot, penanggung jawab yang diusulkan dan tenggat tindak lanjut tersedia di [ringkasan audit dan daftar keputusan terbuka](#23-open-decisions-and-risks).

## Table of contents

1. [Vision and scope](#1-vision-and-scope)
2. [Architecture decisions](#2-architecture-decisions)
3. [Application ecosystem](#3-application-ecosystem)
4. [Technology stack](#4-technology-stack)
5. [Monorepo structure](#5-monorepo-structure)
6. [Web and native architecture](#6-web-and-native-architecture)
7. [Core services and Clean Architecture](#7-core-services-and-clean-architecture)
8. [Business modules and boundaries](#8-business-modules-and-boundaries)
9. [Identity, multi-tenancy and authorization](#9-identity-multi-tenancy-and-authorization)
10. [Registration and onboarding](#10-registration-and-onboarding)
11. [Activity management](#11-activity-management)
12. [Wristband commerce and production](#12-wristband-commerce-and-production)
13. [Ticket marketplace and operational systems](#13-ticket-marketplace-and-operational-systems)
14. [Data architecture](#14-data-architecture)
15. [API and integration contracts](#15-api-and-integration-contracts)
16. [External integrations](#16-external-integrations)
17. [Events, workflows and reliability](#17-events-workflows-and-reliability)
18. [Offline operations](#18-offline-operations)
19. [Security and privacy](#19-security-and-privacy)
20. [Infrastructure and deployment](#20-infrastructure-and-deployment)
21. [Development conventions and testing](#21-development-conventions-and-testing)
22. [Implementation roadmap and acceptance criteria](#22-implementation-roadmap-and-acceptance-criteria)
23. [Open decisions and risks](#23-open-decisions-and-risks)
24. [Architecture decision records](#24-architecture-decision-records)
25. [Glossary](#25-glossary)

---

## 1. Vision and scope

KEMXTRI adalah ekosistem terpadu untuk organizer, pelanggan, tim operasional lapangan, serta tim internal KEMXTRI. Platform mengelola activity, penjualan tiket, pemesanan wristband fisik, penjualan melalui POS, penukaran benefit, dan akses venue dalam satu sistem identitas serta otorisasi.

### 1.1 Product scope

| Product | Responsibility |
| --- | --- |
| Ticket Marketplace | Penemuan activity, pembelian tiket, reservasi kuota, penerbitan tiket digital |
| Wristband Order | Konfigurasi produk, desain, penomoran, QR, checkout, produksi, pengiriman, aktivasi batch |
| Point of Sale (POS) | Outlet, terminal, kasir, sesi, penjualan, pembayaran, retur |
| Redemption | Pengelolaan benefit, voucher, aturan dan pencatatan penukaran |
| Gate Access System | Penukaran e-ticket dengan gelang QR di loket, aturan gate, check-in/check-out dan scan log |
| Organizer Management | Registrasi, onboarding, verifikasi, activity, anggota, izin dan laporan |
| Internal Operations | Verifikasi organizer, review order, produksi, pengiriman dan rekonsiliasi |
| Internal ERP | Partners, inventory, sales, purchasing dan finance (jurnal, kas/bank, laporan) untuk operasi internal KEMXTRI; dipakai melalui Console |

### 1.2 Goals and non-goals

- Satu ekosistem akun dan data bisnis dengan multi-tenancy berdasarkan organizer.
- Aplikasi web dan native dapat dikembangkan dan dirilis secara independen.
- Satu sumber kebenaran business rules di Rust; tidak mengulang aturan otoritatif di frontend.
- Batas domain eksplisit, transaksi andal, audit trail, dan integrasi provider yang dapat diganti.
- Rilis pertama mencakup pemesanan sampai aktivasi gelang, penjualan e-ticket, penukaran e-ticket dengan gelang QR di loket, dan pemeriksaan gelang di gate. Pilot menggunakan operasi online-first sampai kriteria Fase 06 terpenuhi. Penukaran benefit, POS, dan sinkronisasi offline lanjutan mengikuti fase berikutnya.
- Microservices, Kubernetes, Kafka, cashless wallet, dan offline multi-device yang kompleks bukan kebutuhan wajib tahap awal. Fitur tersebut memerlukan keputusan tersendiri bila dibutuhkan.

## 2. Architecture decisions

| Concern | Decision / baseline | Status |
| --- | --- | --- |
| Repository | Single monorepo | Selected |
| Backend | Multi-Crate Modular Monolith | Selected |
| Software architecture | Clean Architecture | Selected |
| Application structure | `apps/web` dan `apps/native` | Selected |
| Backend location | `services/core` | Selected |
| Web application names | `main`, `auth`, `organizer`, `team` | Baseline; `main` rekomendasi yang digunakan |
| Native application names | `console`, `studio` | Selected |
| Web framework | TanStack Start + TanStack Router + TypeScript | Required |
| Backend framework | Axum + Rust | Required |
| Providers | Xendit, Biteship, Resend | Required |
| Domain modeling | Domain-Driven Design (DDD) | Recommended |
| Database | PostgreSQL + SQLx, schema per domain | Recommended |
| Native framework | Tauri v2, React, Vite, TanStack Router | Recommended |
| API | REST + OpenAPI, generated TypeScript SDK | Recommended |
| Authentication | Centralized identity, SSO, OAuth 2.0/OIDC | Recommended |
| Authorization | Scoped RBAC, resource ownership and assignments | Recommended |
| Jobs and events | PostgreSQL-backed jobs, transactional outbox | Recommended |
| Object storage | Private S3-compatible storage | Recommended |
| Cache | Redis only when required | Optional |
| Deployment | Containers for web, API, worker; signed Windows installers | Recommended |

Multi-Crate berarti setiap business module utama adalah Rust library crate. API dan worker adalah executable terpisah yang menggunakan crate bisnis yang sama. Modul tidak menjadi service HTTP tersendiri. Satu backend logis dapat berjalan dalam beberapa proses dan replica tanpa mengubahnya menjadi microservices.

### 2.1 High-level architecture

```mermaid
flowchart TD
    MAIN[Main Web]
    AUTH[Auth Web]
    ORG[Organizer Web]
    TEAM[Team Web / PWA]
    CON[Console Windows]
    STU[Studio Windows]
    EDGE[HTTPS / Reverse Proxy]
    API[Core API - Axum]
    WORKER[Core Worker]
    MOD[Business Module Crates]
    WF[Cross-module Workflows]
    DB[(PostgreSQL / Outbox / Jobs)]
    OBJ[(Private Object Storage)]
    CACHE[(Redis - optional)]
    X[Xendit]
    B[Biteship]
    R[Resend]
    MAIN --> EDGE
    AUTH --> EDGE
    ORG --> EDGE
    TEAM --> EDGE
    CON --> EDGE
    STU --> EDGE
    EDGE --> API
    API --> WF
    WORKER --> WF
    API --> MOD
    WORKER --> MOD
    WF --> MOD
    MOD --> DB
    MOD --> OBJ
    MOD --> CACHE
    MOD --> X
    MOD --> B
    MOD --> R
    DB --> WORKER
    X -->|Webhook| API
    B -->|Webhook| API
    R -->|Webhook where configured| API
```

Diagram menunjukkan hubungan logis. Web dapat menggunakan same-origin `/api` melalui reverse proxy atau BFF. Native menggunakan HTTPS API dan mekanisme sesi yang sesuai. Shared packages merupakan dependency build-time, bukan network service.

## 3. Application ecosystem

| App | Directory | Host / platform | Primary audience |
| --- | --- | --- | --- |
| KEMXTRI Main | `apps/web/main` | `https://kemxtri.com` | Visitor, customer |
| KEMXTRI Auth | `apps/web/auth` | `https://auth.kemxtri.com` | All users |
| KEMXTRI Organizer | `apps/web/organizer` | `https://app.kemxtri.com` | Organizer owner, admin, manager |
| KEMXTRI Team | `apps/web/team` | `https://pwa.kemxtri.com` | Cashier, gate officer, redemption officer |
| KEMXTRI Console | `apps/native/console` | Windows | Internal administration |
| KEMXTRI Studio | `apps/native/studio` | Windows | Design and production |
| KEMXTRI Core API | `services/core/api` | `https://api.kemxtri.com` (proposed) | Web, native, provider webhooks |
| KEMXTRI Core Worker | `services/core/worker` | Private runtime | Internal jobs and events |

`main` menggantikan `website`, `organizer` menggantikan `dashboard`, dan `team` menggantikan `pwa`. `auth` tidak berubah. Nama aplikasi mencerminkan fungsi, bukan jenis UI atau teknologi. PWA tetap berada dalam kategori web.

Domain awal tetap dipertahankan. `organizer.kemxtri.com` dan `team.kemxtri.com` hanya alternatif branding; tidak ada keputusan migrasi domain dalam blueprint ini. Peran definitif Console dan Studio di bawah adalah rekomendasi yang perlu dikonfirmasi oleh tim produk.

### 3.1 Main

Main menyediakan katalog activity yang sudah dipublikasikan, informasi produk, pembelian tiket, riwayat pesanan, e-ticket, status refund, dan dukungan pelanggan. Pengunjung dapat mencari acara secara publik. Pembeli masuk ke akun KEMXTRI sebelum membayar dan melihat nama organizer sebagai penjual pada checkout serta bukti pembelian. Halaman publik dapat dioptimalkan untuk SEO.

### 3.2 Auth

Auth menangani pendaftaran akun dasar, login dengan email/password atau Google, verifikasi email, pemulihan akun, MFA, SSO, dan callback aplikasi. Core menerapkan kebijakan MFA berdasarkan akses efektif pengguna sebagaimana diatur dalam §9.2. Profil dan dokumen usaha dikelola dalam pengajuan organizer.

### 3.3 Organizer

Onboarding, review status, overview, organizer settings, activities, wristband orders, design editor, cart, checkout, billing/shipping, ticket types dan kuota, POS setup, redemption rules, gates, team assignment, finance, reporting.

### 3.4 Team

PWA Team menyediakan pemilihan Activity dan assignment. Pada rilis pertama, petugas loket mencocokkan identitas Ticket Holder dan menautkan gelang. Petugas gate memindai gelang untuk memutuskan akses. Fitur kasir, POS, dan penukaran benefit mengikuti roadmap. Operasi loket dan gate menggunakan keputusan online dari Core.

### 3.5 Console

Windows app untuk verifikasi organizer, customer support, catalog management, order review, production monitoring, shipment, finance/reconciliation dan audit. Console juga menjadi klien **ERP internal** KEMXTRI: partners (customer dan supplier), inventory (stok, reservasi, biaya, opname), sales, purchasing dan finance (jurnal ganda, kas/bank, biaya, laporan). Logika ERP berjalan di Core (`services/core/modules/{partners,inventory,sales,purchasing,finance}`); Console hanya menampilkan dan mengirim perintah melalui API. Akses administratif tidak otomatis memberikan akses ke semua data sensitif.

### 3.6 Studio

Windows app yang diusulkan untuk template fisik, artwork review, data merge, QR dan sequential number placement, production assets, print preparation, quality control dan export. UID dan nomor resmi diambil dari batch backend, bukan dihasilkan ulang oleh Studio.

## 4. Technology stack

| Layer | Technology | Classification |
| --- | --- | --- |
| Web | TanStack Start, TanStack Router, TypeScript, React | User stack / foundation |
| Server state and forms | TanStack Query, TanStack Form, Zod | Recommended |
| Design system | Tailwind CSS, shadcn/ui, shared tokens | Recommended |
| Native | Tauri v2, React, Vite, TanStack Router | Recommended |
| Backend | Rust, Axum, Tokio | Axum/Rust required; Tokio recommended |
| Persistence | PostgreSQL, SQLx | Recommended |
| API schema | OpenAPI, Utoipa or equivalent code-first tooling | Recommended |
| SDK | Generated TypeScript API client plus typed wrappers | Recommended |
| Passwords | Argon2id; tuned parameters | Recommended |
| Assets | S3-compatible object storage | Recommended |
| Web offline | Service Worker, IndexedDB | Optional / staged |
| Desktop offline | SQLite or secure local storage where required | Optional |
| Jobs | PostgreSQL-backed jobs, transactional outbox | Recommended |
| Cache / rate limit | Redis when needed | Optional |
| Payments | Xendit | Required |
| Shipping | Biteship | Required |
| Email | Resend | Required |
| Observability | Rust tracing, OpenTelemetry, structured logs | Recommended |
| Workspaces | Cargo Workspace, pnpm Workspace | Recommended |
| CI/CD | GitHub Actions or equivalent | Recommended |
| Runtime | Docker, Caddy/Nginx or equivalent | Recommended |

Pin toolchain dan dependency yang telah diuji. Blueprint tidak menetapkan versi library/provider API yang belum divalidasi. TanStack Start digunakan pada web; Native tidak memerlukan SSR sehingga menggunakan React/Vite/TanStack Router.

## 5. Monorepo structure

### 5.1 Master project tree

Struktur di bawah adalah layout repositori saat ini; setiap direktori berisi kode atau dokumen nyata.

```text
kemxtri/
├── apps/
│   ├── web/
│   │   ├── main/                   # kemxtri.com
│   │   ├── auth/                   # auth.kemxtri.com
│   │   ├── organizer/              # app.kemxtri.com
│   │   └── team/                   # pwa.kemxtri.com
│   └── native/
│       ├── console/                # Windows: administration and ERP client
│       ├── studio/                 # Windows: design and production
│       └── shared/
│           └── desktop-session/    # Rust crate used by Console and Studio (keychain, device id, server URL)
│
├── services/
│   └── core/
│       ├── api/                    # Axum executable crate (kemxtri-api)
│       ├── worker/                 # Background executable crate (kemxtri-worker)
│       ├── modules/
│       │   ├── activities/         # Activity publication and schedule rules
│       │   ├── organizer/          # Organizer price tables, tenant roles (grows into `organizers`)
│       │   ├── organizer-core/     # Pricing and protocol types shared with the Organizer web app
│       │   ├── partners/           # ERP: customers and suppliers
│       │   ├── inventory/          # ERP: items, stock, reservations, cost, opname
│       │   ├── sales/              # ERP: quotations to payments received
│       │   ├── purchasing/         # ERP: purchase orders to payments made
│       │   ├── finance/            # ERP: journal, cash and bank, expenses, reports
│       │   ├── studio-directory/   # Studio project facts read by the ERP
│       │   ├── production/         # Pure production rules (UID, numbering, QC), shared with Studio
│       │   ├── engine/             # Print engine: PDF, QR, glyph outlines, raster preview
│       │   ├── artwork/            # Studio: artwork import and store
│       │   ├── dataset/            # Studio: data columns, rows, code registry
│       │   ├── merge/              # Studio: canvas layouts and imposition
│       │   ├── export/             # Studio: log of generation runs
│       │   ├── projects/           # Studio: projects and wristbands
│       │   └── project-file/       # Studio SQLite migrations and the `.kemxtri` file
│       ├── platform/               # kemxtri-postgres: transactions and module migrations
│       ├── shared-kernel/          # kemxtri-kernel: units, geometry, color, ids, clock, messages
│       └── migrations/             # Cross-module SQL migrations
│
├── packages/
│   ├── ui/
│   │   └── components/             # @kemxtri/ui (shadcn/ui, brand, tokens in globals.css)
│   ├── sdk/
│   │   ├── api-client/             # @kemxtri/api-client: RPC client (.) and OpenAPI client (./core)
│   │   └── auth-client/            # @kemxtri/auth-client: web helpers (.) and session UI (./session)
│   └── config/
│       ├── eslint/                 # @kemxtri/eslint-config
│       └── typescript/             # @kemxtri/typescript-config
│
├── contracts/
│   └── openapi/                    # core.v1.json (generated)
├── infra/
│   ├── docker/                     # web.Dockerfile, PostgreSQL roles
│   ├── proxy/                      # Caddy configuration
│   └── deployment/                 # prod, idp and rehearsal scripts and compose files
├── tests/
│   ├── contract/                   # Contract, runtime and release checks, plus fixtures
│   └── load/                       # Load evaluation
├── docs/
│   ├── architecture/               # Architecture, API, design system, test plan
│   ├── adr/                        # Architecture decision records
│   ├── business/                   # BRD, PRD, business rules, roadmap, tasks, threads
│   ├── database/                   # ERD, data dictionary, data migration
│   ├── security/                   # Security, privacy, identity verification
│   ├── runbooks/                   # SOP, deployment, go-live, identity provider
│   ├── evidence/                   # Task evidence and acceptance records
│   ├── fixtures/                   # Fixtures cited by the evidence
│   └── reference/                  # Reference PDFs and task reference notes
├── .github/
│   └── workflows/
├── .editorconfig
├── .env.example                    # Local PostgreSQL credentials for compose.yaml
├── .gitignore
├── Cargo.toml
├── Cargo.lock
├── rust-toolchain.toml
├── rustfmt.toml
├── package.json
├── pnpm-lock.yaml
├── pnpm-workspace.yaml
├── turbo.json
├── compose.yaml                    # Local PostgreSQL (port 5433)
├── justfile
├── README.md
├── SECURITY.md
└── KEMXTRI.md
```

Layout ini juga merupakan target jangka pendek. Direktori berikut belum dibuat dan baru ditambahkan saat ada isinya, bukan sebagai placeholder kosong:

| Not created yet | Created when |
| --- | --- |
| `services/core/modules/{identity,organizers,catalog,commerce,wristbands,ticketing,pos,redemption,access,payments,fulfillment,notifications,reporting,audit}` | Fitur pemiliknya (§8) dimulai. Crate `organizer` menjadi `organizers`; logika yang kini berada di `api/src` dipindahkan ke modulnya. |
| `services/core/workflows` | Proses lintas domain pertama (§7.3). |
| `packages/ui/{icons,tokens}`, `packages/editors/wristband-editor`, `packages/scanners/qr-scanner` | Ada konsumen kedua atau kontrak yang jelas (§6.5). |
| `contracts/events` | Event contract pertama yang dipublikasikan (§17). |
| `infra/monitoring` | Stack observability pertama (§20). |
| `tooling/{scripts,generators,codegen}` | Skrip repositori lintas workspace pertama; skrip deployment tetap di `infra/deployment`. |
| `tests/{e2e,security}` | Suite pertamanya (§21.2). |
| `.cargo/config.toml` | Konfigurasi Cargo bersama pertama. |

Crate Studio (`artwork`, `dataset`, `merge`, `export`, `projects`, `project-file`, `engine`, `production`) berada di `services/core/modules` karena Core API membaca dan mengimpor berkas proyek `.kemxtri`, sehingga server dan aplikasi native memakai crate yang sama. Aplikasi native bergantung pada `services/core` melalui path dependency; arah sebaliknya (server bergantung pada `apps/`) tidak diperbolehkan. Alasan lengkap ada di [ADR 0014](docs/adr/0014-repository-layout-erp-and-studio-crates.md). Unit tests dan module integration tests berada dekat source code masing-masing; root `tests/` khusus pengujian lintas sistem.

### 5.2 PNPM workspace

```yaml
packages:
  - "apps/web/*"
  - "apps/native/*"
  - "packages/ui/*"
  - "packages/sdk/*"
  - "packages/editors/*"
  - "packages/scanners/*"
  - "packages/config/*"
```

Setiap package yang independen memiliki `package.json` dan nama unik. Gunakan dependency `workspace:*` untuk internal package. Root `package.json` bersifat private dan menyimpan perintah lint, typecheck, test, build yang relevan.

| Directory | Package name |
| --- | --- |
| `apps/web/main` | `@kemxtri/web-main` |
| `apps/web/auth` | `@kemxtri/web-auth` |
| `apps/web/organizer` | `@kemxtri/web-organizer` |
| `apps/web/team` | `@kemxtri/web-team` |
| `apps/native/console` | `@kemxtri/native-console` |
| `apps/native/studio` | `@kemxtri/native-studio` |
| `packages/ui/components` | `@kemxtri/ui` |
| `packages/ui/icons` | `@kemxtri/icons` (belum dibuat) |
| `packages/ui/tokens` | `@kemxtri/design-tokens` (belum dibuat) |
| `packages/sdk/api-client` | `@kemxtri/api-client` |
| `packages/sdk/auth-client` | `@kemxtri/auth-client` |
| `packages/editors/wristband-editor` | `@kemxtri/wristband-editor` (belum dibuat) |
| `packages/scanners/qr-scanner` | `@kemxtri/qr-scanner` (belum dibuat) |
| `packages/config/eslint` | `@kemxtri/eslint-config` |
| `packages/config/typescript` | `@kemxtri/typescript-config` |

### 5.3 Cargo workspace

Manifest root saat ini (hanya member yang memiliki `Cargo.toml`; `modules/*` mencakup setiap crate di bawah `services/core/modules`).

```toml
[workspace]
resolver = "3"
members = [
    "services/core/api",
    "services/core/worker",
    "services/core/modules/*",
    "services/core/platform",
    "services/core/shared-kernel",
    "apps/native/shared/desktop-session",
    "apps/native/console/src-tauri",
    "apps/native/studio/src-tauri",
]
default-members = [
    "services/core/api",
    "services/core/worker",
]

[workspace.package]
version = "0.1.0"
edition = "2024"
rust-version = "1.92"
license = "UNLICENSED"
publish = false

# Tested shared dependency versions live under [workspace.dependencies].
```

`rust-toolchain.toml` mem-pin Rust 1.100.0 (komponen clippy dan rustfmt) dan `rustfmt.toml` menetapkan Edition 2024. Library crate dinamai `kemxtri-<direktori>` (`kemxtri-activities`, `kemxtri-inventory`, ...). Pengecualian yang disengaja: `services/core/platform` = `kemxtri-postgres`, `services/core/shared-kernel` = `kemxtri-kernel` dan `services/core/modules/organizer` = `kemxtri-organizer`, agar identifier yang sudah dipakai tidak berubah. Executable crate: `kemxtri-api`, `kemxtri-worker`. Native crate: `kemxtri-console`, `kemxtri-studio`, serta `kemxtri-desktop-session` bersama keduanya.

Root Cargo workspace mencakup Tauri. Gunakan `default-members` dan perintah `cargo -p` untuk menghindari build native yang tidak diperlukan pada server CI; jalankan build native dalam job Windows yang sesuai. Bila target-specific dependency/toolchain mengganggu pengelolaan workspace, evaluasi pemisahan workspace native melalui ADR.

## 6. Web and native architecture

### 6.1 Web standard

```text
apps/web/{app}/
├── public/
├── src/
│   ├── routes/
│   │   ├── __root.tsx
│   │   └── index.tsx
│   ├── features/
│   ├── components/
│   ├── layouts/
│   ├── hooks/
│   ├── providers/
│   ├── server/                    # Server-only when needed
│   ├── lib/
│   ├── styles/
│   ├── router.tsx
│   └── routeTree.gen.ts           # Generated; do not edit manually
├── package.json
├── tsconfig.json
└── vite.config.ts
```

Sesuaikan entry point dan konvensi route generator dengan versi TanStack Start yang dipin. File route fokus pada route composition, loader, route guard, dan page composition. Feature berisi logic UI spesifik. Server-only code tidak boleh masuk browser bundle. BFF, bila digunakan, hanya menangani session, proxy dan kebutuhan presentasi; bukan duplikasi business rules Rust.

```text
features/wristbands/
├── api/
│   ├── queries.ts
│   └── mutations.ts
├── components/
│   ├── material-selector.tsx
│   ├── feature-selector.tsx
│   ├── design-preview.tsx
│   └── quantity-input.tsx
├── hooks/
├── schemas/
├── types/
├── utils/
└── index.ts
```

### 6.2 Application feature map

| App | Main feature directories |
| --- | --- |
| `main` | `landing`, `products`, `marketplace`, `activities`, `ticketing`, `checkout`, `account`, `support` |
| `auth` | `login`, `register`, `oauth`, `verification`, `forgot-password`, `reset-password`, `mfa` |
| `organizer` | `onboarding`, `verification`, `dashboard`, `organizers`, `activities`, `wristbands`, `orders`, `cart`, `checkout`, `ticketing`, `pos`, `redemption`, `access`, `receipts`, `payouts`, `finance`, `reporting`, `team`, `settings` |
| `team` | `dashboard`, `activities`, `assignments`, `ticketing`, `ticket-exchange`, `pos`, `redemption`, `access`, `scanner`, `sessions`, `settings` |
| `console` (present) | `erp-dashboard`, `verification`, `organizer` (prices), `partners`, `inventory`, `sales`, `purchasing`, `finance`, `reports`, `settings` |
| `console` (planned) | `organizers`, `activities`, `catalog`, `orders`, `production`, `fulfillment`, `support`, `audit` |
| `studio` (present) | `dashboard`, `projects`, `artwork`, `dataset`, `canvas`, `generate`, `codes`, `history`, `sharing`, `sync`, `settings` |
| `studio` (planned) | `templates`, `quality-control`, `printing` |

Contoh URL Organizer (proposed): `/onboarding`, `/status`, `/o/{organizerId}/activities`, `/o/{organizerId}/orders`, `/o/{organizerId}/cart`, `/o/{organizerId}/checkout`. `organizerId` pada URL adalah konteks, bukan bukti authorization. Route guards hanya untuk UX; server tetap memeriksa izin.

### 6.3 Team PWA

```text
apps/web/team/
├── public/
│   ├── manifest.webmanifest
│   └── icons/
├── src/
│   ├── routes/
│   ├── features/
│   ├── offline/
│   │   ├── database.ts
│   │   ├── queue.ts
│   │   ├── sync.ts
│   │   └── conflicts.ts
│   ├── service-worker/
│   ├── components/
│   ├── layouts/
│   ├── lib/
│   └── router.tsx
├── package.json
└── vite.config.ts
```

`offline/` ditambahkan sesuai roadmap. Service Worker harus menghindari caching data sensitif secara tidak terkendali.

### 6.4 Native standard

```text
apps/native/{console|studio}/
├── public/
├── src/
│   ├── routes/
│   ├── features/
│   ├── components/
│   ├── layouts/
│   ├── lib/
│   └── router.tsx
├── src-tauri/
│   ├── capabilities/
│   ├── permissions/               # Only when custom permissions are required
│   ├── icons/
│   ├── src/
│   │   ├── main.rs
│   │   ├── lib.rs
│   │   ├── commands/
│   │   └── platform/
│   ├── build.rs
│   ├── Cargo.toml
│   └── tauri.conf.json
├── package.json
├── tsconfig.json
└── vite.config.ts
```

Studio dapat menambah `filesystem/`, `printing/`, `rendering/`, `export/` pada Rust native layer. Saat ini `src-tauri/src` Studio memakai `commands/` (IPC), `workflows/` (use case lintas modul) dan `sync/` (outbox ke Core), sedangkan rendering dan export berada di crate `engine`, `merge` dan `export` pada `services/core/modules`; Console memakai `commands/`, `backups.rs` dan `state.rs`. Tauri commands dibatasi untuk kebutuhan OS, file, printer dan kemampuan lokal; bukan akses langsung PostgreSQL atau business logic server. Gunakan capability minimal dan installer/update yang diverifikasi.

### 6.5 Shared package rules

- Aplikasi tidak mengimpor source code aplikasi lain; gunakan public export shared package.
- UI, icons dan tokens tidak bergantung pada business feature aplikasi tertentu.
- SDK menerima konfigurasi origin/session transport dari consumer; tidak mengasumsikan satu browser atau storage token.
- Editor menyimpan document model terstruktur, bukan hanya gambar preview. Rendering produksi menjadi kontrak yang diuji dengan preview.
- QR scanner hanya melakukan decoding; hasil scan bukan bukti akses sah sampai diverifikasi oleh Core.
- Shared package dibuat bila ada kebutuhan pemakaian ulang nyata atau kontrak yang jelas.

## 7. Core services and Clean Architecture

### 7.1 Runtime composition

```text
services/core/
├── api/
│   ├── Cargo.toml
│   └── src/
│       ├── main.rs
│       ├── bootstrap.rs
│       ├── router.rs
│       ├── state.rs
│       └── middleware/
├── worker/
│   ├── Cargo.toml
│   └── src/
│       ├── main.rs
│       ├── bootstrap.rs
│       ├── scheduler.rs
│       └── consumers/
├── modules/
├── workflows/
├── platform/
├── shared-kernel/
└── migrations/
```

API: HTTP routes, request context, authentication, authorization, validation, webhooks dan response mapping. Worker: outbox dispatch, job processing, retry, scheduled tasks, generate CSV/asset, email dan rekonsiliasi. Keduanya adalah composition root yang merakit implementation dependency.

### 7.2 Standard module layout

```text
services/core/modules/wristbands/
├── Cargo.toml
├── src/
│   ├── lib.rs
│   ├── domain/
│   │   ├── mod.rs
│   │   ├── batch.rs
│   │   ├── wristband.rs
│   │   ├── design.rs
│   │   ├── sequence.rs
│   │   ├── uid.rs
│   │   ├── events.rs
│   │   └── errors.rs
│   ├── application/
│   │   ├── mod.rs
│   │   ├── commands/
│   │   ├── queries/
│   │   ├── ports/
│   │   └── facade.rs
│   ├── infrastructure/
│   │   ├── mod.rs
│   │   ├── postgres/
│   │   ├── storage/
│   │   └── csv/
│   └── presentation/
│       ├── mod.rs
│       └── http/
│           ├── mod.rs
│           ├── routes.rs
│           ├── handlers.rs
│           ├── requests.rs
│           └── responses.rs
└── tests/
```

| Layer | Responsibility | Dependency direction |
| --- | --- | --- |
| Domain | Entity, aggregate, value object, invariant, domain event | Inner layer; no Axum, SQLx or provider types |
| Application | Use case, command, query, port, public facade | Domain and approved shared primitives |
| Infrastructure | Repository implementation, provider adapter, storage, CSV | Implements application ports |
| Presentation | Route, HTTP request/response, handler | Application facade, HTTP framework |

Application ports ditentukan oleh kebutuhan use case, bukan sekadar satu interface untuk setiap tabel. `lib.rs` mengekspos hanya facade, DTO, event contract, dan assembly entry points yang diperlukan. Domain internal dan persistence implementation tidak menjadi public API antarmodul.

```mermaid
flowchart TD
    API[API / Worker composition root]
    PRESENT[Presentation adapters]
    APP[Application use cases and ports]
    DOMAIN[Domain model]
    INFRA[Infrastructure adapters]
    KERNEL[Shared kernel]
    API --> PRESENT
    API --> APP
    API --> INFRA
    PRESENT --> APP
    INFRA --> APP
    APP --> DOMAIN
    DOMAIN --> KERNEL
```

Satu business module = satu crate sebagai baseline. Crate boundaries membantu mengontrol dependency antarmodul, tetapi tidak otomatis menegakkan layering di dalam crate. Gunakan visibility, review dan dependency checks. Hindari pemecahan setiap layer menjadi crate sebelum ada manfaat nyata.

### 7.3 Shared kernel, platform and workflows

```text
services/core/shared-kernel/src/
├── lib.rs
├── identifiers.rs
├── money.rs
├── clock.rs
├── pagination.rs
└── events.rs

services/core/platform/src/
├── lib.rs
├── config/
├── database/
├── cache/
├── storage/
├── telemetry/
├── security/
└── jobs/

services/core/workflows/src/
├── lib.rs
├── registration/
├── verification/
├── checkout/
├── wristband_order/
├── production/
├── fulfillment/
└── activation/
```

Shared kernel hanya berisi primitives yang semantiknya stabil, misalnya typed ID, money, clock dan event envelope. Platform berisi infrastructure building blocks generik. Provider-specific Xendit, Biteship dan Resend tetap dimiliki module terkait, bukan dipusatkan ke generic `utils`.

Workflows mengorkestrasi proses lintas domain. Contoh: checkout memanggil commerce, payments dan fulfillment melalui application facade. Module tidak mengimpor workflow. Hindari circular crate dependencies; gunakan interface yang didefinisikan consumer dan dihubungkan composition root, atau integration event. Shared kernel tidak bergantung pada module/platform. Platform tidak bergantung pada business module. Domain tidak mengakses database milik domain lain secara langsung.

## 8. Business modules and boundaries

| Module / crate suffix | Owns | Public capabilities |
| --- | --- | --- |
| `identity` | Users, credentials, OAuth links, sessions | Register, authenticate, revoke session, resolve user |
| `organizers` | Personal/organization profile, membership, verification, tenant role | Create organizer, submit review, approve, assign membership |
| `activities` | Activity, venue, schedule, media, publishing | Create/update activity, publish, get public details |
| `catalog` | Wristband products, variants, features, pricing, print templates | List variants, validate config, quote |
| `commerce` | Cart, checkout, commercial order, immutable line snapshots, invoice | Add items, create order, confirm, cancel |
| `wristbands` | Design revision, UID capacity, batch, unit, print data, production and activation | Reserve capacity, review, record reprint, produce, activate a complete order |
| `ticketing` | Ticket types, activity inventory, reservation, buyer reference, named Ticket Holder and e-ticket | Reserve quota and holder together, issue, correct a typo for the same holder, exchange, void |
| `pos` | Outlet, terminal, cashier session, sale, sale lines | Open session, record sale, close, refund request |
| `redemption` | Benefits, vouchers, redemption rules, usage logs | Grant benefit, redeem atomically, reverse per policy |
| `access` | Credential registry, ticket–wristband binding, access grants, gates, policies, scan logs | Bind an active wristband at exchange, validate scan, revoke |
| `payments` | Payment attempts, refund, organizer balance per Activity, payout, reconciliation and provider references | Confirm payment, return surplus, reconcile balances, process staged payouts |
| `fulfillment` | Shipping quotes, shipment, shipment allocation, tracking | Quote, book, track, confirm delivery status |
| `notifications` | Email templates, delivery attempts and status | Queue/send notification, process delivery event |
| `reporting` | Read models, aggregates, exports | Query reports and authorized exports |
| `audit` | Security and business audit events | Append and query authorized audit records |
| `partners` | ERP customers and suppliers, tax IDs, payment terms | Create/update/deactivate partners, protect partners referenced by documents |
| `inventory` | ERP items by category, on-hand, reserved and available stock, moving-average cost, stock history, opname | Stock in/out, reserve for a wristband, consume at generate, count and post differences |
| `sales` | Quotations, sales orders, delivery orders, invoices, payments received, company print details | Issue, deliver, invoice and settle in parts; post journal entries |
| `purchasing` | Purchase orders, goods receipts, supplier bills, payments made | Order, receive into stock, bill, pay; reverse a receipt only when stock allows |
| `finance` | Chart of accounts, double-entry journal, cash and bank, expenses, ERP reports | Post and reverse entries, transfer, report sales, purchasing, stock, profit and loss, balance sheet |
| `studio-directory` | Projection of Studio project and wristband facts for the ERP | Read project and wristband facts |
| `production`, `engine`, `artwork`, `dataset`, `merge`, `export`, `projects`, `project-file` | Studio production toolkit: pure rules, print engine, artwork, data and code registry, canvas layout, run log, projects and the `.kemxtri` file | Shared by Studio and the Core import; not business modules with HTTP routes of their own |

Untuk credential lintas domain, baseline kepemilikan berada pada `access` sebagai registry dan access grants; `redemption` tetap pemilik benefit dan konsumsi benefit. POS memiliki sales dan aturan benefit penjualan yang relevan. Entitlement merupakan konsep domain bersama, bukan keharusan menaruh seluruh jenis entitlement pada satu tabel generik. Bila credential berkembang menjadi domain independen, ekstraksi crate baru memerlukan ADR.

## 9. Identity, multi-tenancy and authorization

### 9.1 Identity model

```mermaid
erDiagram
    USER ||--o{ MEMBERSHIP : has
    ORGANIZER ||--o{ MEMBERSHIP : includes
    ORGANIZER ||--o{ ACTIVITY : owns
    ORGANIZER ||--o{ ORGANIZER_VERIFICATION : submits
    ACTIVITY ||--o{ ASSIGNMENT : scopes
    MEMBERSHIP ||--o{ ASSIGNMENT : receives
    USER {
        uuid id PK
        string email
        string status
    }
    ORGANIZER {
        uuid id PK
        string type
        string verification_status
    }
    MEMBERSHIP {
        uuid id PK
        uuid user_id FK
        uuid organizer_id FK
    }
    ACTIVITY {
        uuid id PK
        uuid organizer_id FK
    }
```

User adalah identitas akun individu. Pembeli e-ticket wajib memiliki akun. Ticket Holder adalah orang yang namanya tercantum pada satu e-ticket dan boleh hadir tanpa akun sendiri. Pembeli dapat memesan untuk beberapa orang berbeda. Data tiket dan data verifikasi usaha mempunyai pemilik serta hak akses tersendiri.

Organizer adalah tenant bertipe `PERSONAL` atau `ORGANIZATION`. Satu User boleh menjadi pemilik beberapa organizer dan anggota tim organizer lain. Setiap organizer memiliki proses verifikasi, rekening, anggota, izin, dan laporan sendiri. Saat pengguna memilih organizer, Core memeriksa membership dan status verifikasi organizer tersebut. Pemilik organizer yang sudah disetujui dapat menjalankan acaranya sambil memantau pengajuan organizer lain.

### 9.2 Authorization

| Role (proposed) | Scope | Default app |
| --- | --- | --- |
| Platform Admin | Platform administration | Console |
| Verification Officer | Organizer verification | Console |
| Finance Staff | Finance and reconciliation | Console |
| Production Staff | Order production, authorized assets | Console / Studio |
| Design Staff | Authorized projects and artwork | Studio |
| Organizer Owner | Own organizer and policy | Organizer / Team |
| Organizer Admin | Delegated organizer permissions | Organizer / Team |
| Activity Manager | Assigned activity | Organizer / Team |
| Cashier | Assigned outlet/terminal | Team |
| Ticket Exchange Officer | Penukaran di loket untuk Activity yang ditugaskan. Dengan izin penggantian, petugas dapat menangani gelang hilang dan melaksanakan penggantian gelang rusak setelah Supervisor Activity menyetujuinya. | Team |
| Supervisor Activity | Menyetujui penggantian gelang rusak yang dibawa peserta ke loket sebelum masuk atau ke loket di dalam venue setelah check-in, pada Activity yang ditugaskan. | Team |
| Gate Officer | Assigned gate/activity | Team |
| Gate Supervisor | Verifikasi dan koreksi check-in keliru untuk gate dan Activity yang ditugaskan | Team |
| Redemption Officer | Assigned redemption point/activity | Team |
| Customer | Own purchases and account | Main |

Contoh izin mencakup `activities.create`, `activities.start`, `activities.complete`, `wristbands.orders.create`, `wristbands.batches.activate`, `ticketing.tickets.issue`, `ticketing.tickets.exchange`, `ticketing.tickets.replace_wristband`, `pos.sales.create`, `pos.sales.refund`, `redemption.vouchers.redeem`, `access.gates.scan`, `access.checkins.correct`, `platform.organizers.approve`, dan `platform.production.manage`.

Core menolak permintaan sampai identitas, kepemilikan resource, permission, serta scope organizer, Activity dan assignment yang relevan terverifikasi. Peran platform dan peran tenant dievaluasi secara terpisah. Akses lintas tenant memerlukan tujuan eksplisit dan audit. Untuk menunda penghapusan data saat sengketa identitas, Core memeriksa bahwa pemohon adalah petugas KEMXTRI yang ditugaskan pada kasus dan e-ticket itu (§19). Selama organizer ditinjau, izin yang tersedia untuk organizer itu mengikuti §10.1. Akun pembeli dapat digunakan untuk belanja secara terpisah.

**MFA wajib** bagi seluruh staf internal yang menggunakan Console atau Studio, serta pengguna organizer yang dapat mengubah rekening tujuan atau mengajukan pencairan dana. Pemeriksaan mengacu pada izin efektif pengguna, termasuk izin yang didelegasikan. Core memberlakukan syarat ini pada akses terkait. Metode faktor kedua, pemulihan, dan masa berlaku sesi masih perlu ditetapkan.

### 9.3 Login and SSO

```mermaid
sequenceDiagram
    actor U as User
    participant A as Auth Web
    participant I as Core Identity
    participant O as Organizer Web
    U->>A: Open /login
    U->>A: Email/password or Google sign-in
    A->>I: Authenticate / validated OAuth callback
    I-->>A: Identity session / authorization response
    A-->>U: Redirect with short-lived one-time code
    U->>O: Application callback
    O->>I: Secure code exchange
    I-->>O: Application session
    O->>I: Resolve memberships for this account
    alt No organizer membership
        O-->>U: Start organizer application
    else Has organizer membership
        O-->>U: Select organizer when more than one is available
        U->>O: Open selected organizer
        O->>I: Verify membership and status for selected organizer
        alt Draft or revision required
            O-->>U: Open onboarding or correction request
        else Submitted or under review
            O-->>U: Open status and private drafts
        else Approved
            O-->>U: Open dashboard with effective permissions
        else Rejected
            O-->>U: Show rejection reason and appeal option if available
        else Appeal under review
            O-->>U: Show appeal status and deadline
        end
    end
```

Flow bisnis utama tetap: `auth.kemxtri.com/login` -> email/password atau Google -> `app.kemxtri.com`. Untuk Team/Native/Main, auth dapat menerima application target yang terdaftar; redirect URI harus allowlisted.

Gunakan implementasi OAuth/OIDC yang teruji. Web: host-only `HttpOnly`, `Secure` session cookie, CSRF protection dan session rotation. Hindari cookie session bersama `Domain=.kemxtri.com` sebagai default. Native: system browser + Authorization Code with PKCE, token/session material pada OS secure storage bila diperlukan; tidak menggunakan embedded login WebView untuk Google. Validasi state, nonce (jika OIDC), issuer, audience, expiry dan callback sesuai flow. Jangan membangun protokol kriptografi sendiri. Terapkan cakupan MFA wajib pada §9.2.

## 10. Registration and onboarding

### 10.1 Pendaftaran pembeli dan pengajuan organizer

Pembeli mendaftar atau masuk ke akun dasar melalui email/password atau Google dari Main. Pendaftaran pembeli selesai pada pembentukan akun. Data profil usaha, dokumen verifikasi dan rekening diminta ketika pengguna mengajukan organizer. Akun yang sudah ada dapat memulai pengajuan tersebut tanpa mendaftar ulang.

1. Pengguna yang ingin menjadi organizer masuk melalui Auth dan memilih jenis `PERSONAL` atau `ORGANIZATION`. Core membuat draf organizer serta membership pemilik pada akun tersebut.
2. Pengguna melengkapi profil dan dokumen di `app.kemxtri.com/onboarding`, lalu mengirim pengajuan lengkap. Core menyimpan waktu pengiriman dan tenggat putaran itu.
3. Selama pengajuan ditinjau, halaman status menampilkan hasil atau tenggat. Pemilik boleh menyiapkan draf privat halaman Activity, jenis dan harga tiket, serta desain gelang.
4. Petugas verifikasi meninjau pengajuan di Console. Persetujuan membuka publikasi Activity, penjualan tiket, dan pembayaran pesanan gelang sesuai izin. Pemilik dapat meninjau serta menerbitkan draf yang sudah disiapkan.
5. Jika perlu perbaikan, petugas mencatat alasan dan pemilik mengirim dokumen perbaikan. Jika pengajuan ditolak, pemilik dapat melihat alasan penolakan dan mengajukan satu kali banding pada pengajuan yang sama dengan menyampaikan alasan atau bukti pendukung. Halaman status menampilkan tenggat dan hasil banding.

Tabel berikut memuat data pengajuan. Alamat email akun yang sudah terverifikasi dapat digunakan kembali. Kredensial login dikelola oleh Identity.

| Personal | Organization |
| --- | --- |
| Nama Lengkap | Nama Perusahaan |
| Email | Email |
| Jenis Identitas | NIB |
| Nomor Identitas | Alamat Lengkap |
| Alamat Lengkap | Nomor Perusahaan |
| NPWP Pribadi | NPWP Badan |
| Akun Bank | Identitas Penanggung Jawab |
| - | Akun Bank |

Data bank, identitas dan pajak disimpan pada private organizer profile / verification records dengan access policy terpisah. Format field dan dokumen pendukung harus ditentukan bersama tim verifikasi. Untuk Google sign-in, provisioning tidak otomatis berarti organizer approved.

### 10.2 State machine and SLA

```mermaid
stateDiagram-v2
    [*] --> DRAFT
    DRAFT --> SUBMITTED: Complete profile and submit
    SUBMITTED --> UNDER_REVIEW
    UNDER_REVIEW --> APPROVED
    UNDER_REVIEW --> REVISION_REQUIRED
    REVISION_REQUIRED --> SUBMITTED: Resubmit
    UNDER_REVIEW --> REJECTED
    REJECTED --> APPEAL_UNDER_REVIEW: First complete appeal for this application
    APPEAL_UNDER_REVIEW --> APPROVED: Rejection overturned
    APPEAL_UNDER_REVIEW --> REJECTED: Rejection upheld
```

Untuk setiap pengajuan lengkap, hitung `review_due_at` pada hari kerja ketiga berikutnya pada jam pengiriman. Jika pengajuan masuk Jumat pukul 15.00, dengan hari kerja Senin–Jumat dan tanpa hari libur, hasil paling lambat Rabu pukul 15.00. Persetujuan, permintaan perbaikan, atau penolakan menutup putaran peninjauan. Berakhirnya tenggat memicu tanda overdue di Console dan alert internal. Keputusan tetap diambil petugas.

Pengiriman perbaikan lengkap memulai putaran baru dengan tiga hari kerja berikutnya. Simpan waktu pengajuan pertama, nomor revisi, kalender/zona waktu yang digunakan, `submitted_at`, tenggat, awal peninjauan, hasil, waktu keputusan, petugas, dan alasan untuk setiap putaran. Kirim pemberitahuan hasil melalui Resend dengan data yang telah dimasking. Kalender libur yang berlaku dan penanganan pengiriman di luar jam operasional masih perlu disepakati.

**Banding atas penolakan verifikasi.** Banding dapat diajukan satu kali per pengajuan yang ditolak. Putaran perbaikan pada status `REVISION_REQUIRED` tetap terpisah. Saat banding lengkap pertama diterima, Core mencatatnya pada pengajuan asal dan menghitung tenggat tiga hari kerja sejak waktu penerimaan itu dengan aturan kalender di atas. Pengiriman ulang atau bersamaan merujuk pada banding dan tenggat yang sama.

Petugas verifikasi yang berbeda dari petugas yang menolak pengajuan awal harus memutus banding paling lambat pada tenggat tersebut. Core memeriksa identitas petugas saat keputusan disimpan. Jika banding diterima, pengajuan menjadi `APPROVED` dan akses dibuka sesuai §10.1. Jika penolakan dikuatkan, pengajuan kembali berstatus `REJECTED` dengan hak banding yang sudah digunakan. Simpan alasan atau bukti pendukung pemilik dan kedua keputusan beserta petugas, waktu, dan alasannya dalam riwayat verifikasi pengajuan yang sama.

## 11. Activity management

Organizer yang berwenang membuat Activity dengan nama, deskripsi, lokasi, foto profil dan banner. Sebelum penjualan e-ticket dibuka, tetapkan waktu mulai terjadwal dan zona waktu Activity. Checkout menggunakannya untuk menampilkan jadwal dan menghitung tenggat refund sukarela pada §13.2. Data lain mencakup waktu selesai terjadwal, venue, status dan visibilitas. Satu Activity dapat memiliki banyak pesanan gelang, jenis tiket, gate, outlet, aturan penukaran benefit dan penugasan tim.

```text
DRAFT -> PUBLISHED -> COMPLETED -> ARCHIVED
  |          |
  +----------+-> CANCELLED (subject to policy)
```

Selama verifikasi, organizer dapat menyimpan persiapan Activity sebagai draf privat. Publikasi, penjualan tiket, dan pembayaran gelang mensyaratkan organizer yang sudah disetujui. Hanya Activity yang terpublikasi dan memenuhi aturan penjualan tampil untuk dibeli di Main. Pembatalan Activity mengoordinasikan penghentian penjualan, pencabutan hak yang relevan, pembayaran/refund serta tindak lanjut pesanan produksi. Setelah pembatalan oleh organizer sebelum acara benar-benar dimulai dikonfirmasi, KEMXTRI otomatis memulai refund e-ticket lunas sesuai §13.2 dan memberi tahu pembeli. Peserta yang sudah masuk venue melalui gate yang dibuka lebih awal juga tercakup. Pendanaan refund yang sudah disetujui mengikuti §16.1.

**Waktu mulai aktual Activity.** Saat kegiatan benar-benar dimulai, petugas yang ditunjuk organizer untuk Activity tersebut menekan *Mulai acara*. Core memeriksa izin dan penugasan petugas, lalu mencatat waktu tindakan serta identitas petugas pada Activity. Catatan ini langsung berlaku sebagai acuan untuk menilai pembatalan sebelum acara dimulai dan penghentian setelah acara dimulai pada §13.2, termasuk ketika acara mundur dari jadwal atau peserta sudah masuk venue. Pengulangan tindakan untuk Activity yang sama mengembalikan catatan pertama. Jika waktu mulai dipersengketakan, tim KEMXTRI memeriksa catatan tersebut dan kronologi kejadian, lalu mencatat hasil pemeriksaannya.

**Waktu selesai aktual untuk acara yang berjalan normal.** Saat program benar-benar berakhir, petugas yang ditunjuk organizer untuk Activity tersebut memilih *Acara selesai*. Core memeriksa izin dan penugasan petugas, lalu mencatat waktu konfirmasi dan identitas petugas bersamaan dengan perubahan status Activity dari `PUBLISHED` menjadi `COMPLETED`. Pengulangan tindakan untuk Activity yang sama merujuk ke catatan penyelesaian pertama. Konfirmasi ini menjadi dasar bagi organizer untuk mengajukan pencairan sisa saldo sesuai §16.1.

## 12. Wristband commerce and production

### 12.1 Product catalog

| Type | Materials |
| --- | --- |
| Paper Wristband | Art Paper, LMO Paper, Tyvek(R) Paper |
| Fabric Wristband | Polyester, Satin, Tissue |

Catalog memiliki variant, pricing, minimum quantity, allowed features, physical template, print area dan availability. Spesifikasi fisik tidak diasumsikan oleh blueprint. Price dan variant configuration disnapshot ke order item agar perubahan catalog tidak mengubah order yang telah dikonfirmasi.

| Feature | Required constraint |
| --- | --- |
| No additional feature | Supported |
| Sequential Number | Prefix max 4 characters; start from; max 6 numeric digits |
| QR Code | Prefix max 4 characters; UID max 10 numeric digits |
| Placement | Custom position, size and color for both features |
| Artwork | User upload plus preview |

Interpretasi blueprint: prefix tidak termasuk batas digit. Default alphabet prefix yang disarankan adalah uppercase ASCII alphanumeric; apakah karakter lain atau lowercase diterima perlu diputuskan. Dukungan kedua fitur secara bersamaan diusulkan jika variant memperbolehkan. Semua aturan divalidasi backend.

### 12.2 Order flow

```mermaid
flowchart TD
    A[Create Activity] --> B[Select Activity and Wristband Type]
    B --> C[Select Material and Features]
    C --> D[Upload Artwork and Configure Layers]
    D --> E[Preview and Set Quantity]
    E --> F{Add another item?}
    F -->|Yes| B
    F -->|No| G[Add to Cart]
    G --> H[Checkout: Billing and Shipping]
    H --> I[Select shipping and payment method]
    I --> U[Reserve any required UID capacity and issue invoice]
    U --> J[Pay with Xendit]
    J --> K{Verified payment?}
    K -->|No| L[Pending or expired]
    K -->|Yes| AF{Did the provider record payment after the invoice deadline?}
    AF -->|No| AK{Required UID capacity already secured?}
    AK -->|Yes or not required| M[Secure any required UID capacity, confirm order and record OrderConfirmed]
    AK -->|Reservation released. Keep invoice prices and shipping| AH{Can all required UID capacity be secured?}
    AH -->|Yes| M
    AH -->|No| AI[Close original order and record one full refund including shipping]
    AF -->|Yes| AT{Does the order include QR wristbands?}
    AT -->|Yes| AO{Is full UID capacity available for every item?}
    AO -->|No| AI
    AO -->|Yes| AP{Did any unit price or shipping charge increase?}
    AT -->|No| AP
    AP -->|Yes| AI
    AP -->|No| AG{Did any unit price or shipping charge decrease?}
    AG -->|No| M
    AG -->|Yes| AN[Apply lower rates and record one itemized refund]
    AN --> M
    AI -.->|Organizer chooses new checkout at current rates and available quantity| E
    M --> MB[Worker generates or resumes batches for eligible items]
    MB --> N[Technical review in Console]
    M -.->|Organizer requests full cancellation| X{Has any item started physical production?}
    X -->|No| Y[Cancel entire order]
    Y --> AA[Record full refund including shipping]
    X -->|Yes| W[Decline full cancellation]
    M -.->|Organizer requests item cancellation| AB{Has any batch of the selected item started production?}
    AB -->|No| AC[Cancel selected item]
    AC --> AE[Record item refund plus any reduction in shipping]
    AB -->|Yes| AD[Decline item cancellation]
    N --> V{Visible design change needed?}
    V -->|Yes| Z[Organizer approves revised preview]
    V -->|No| O[Production and quality check in Studio]
    Z --> O
    O --> P[Book and ship via Biteship]
    P --> Q[All units for remaining items received in good condition]
    Q --> R[Email six-digit order confirmation code via Resend]
    R --> S[Organizer confirms complete order receipt]
    S --> T[Activate eligible batches for remaining items]
```

Organizer dapat menggabungkan beberapa item dalam cart. Saat checkout, Core memvalidasi alamat, tarif kirim yang masih berlaku, harga, varian, jumlah, serta revisi desain dan template yang dilihat organizer. Persetujuan dan snapshot setiap item disimpan bersama hash asetnya. Jika tarif berubah, organizer melihat total terbaru sebelum membayar.

Untuk item ber-QR, Core mencadangkan kapasitas nomor bagi seluruh kuantitas yang diminta sebelum menerbitkan tagihan. Bila kapasitas kurang, organizer mendapat hasilnya sebelum pembayaran dibuka. Pembuatan tagihan atau pengulangan request checkout memakai reservasi yang sama. Pembayaran fisik mengikuti masa berlaku tagihannya. Tenggat 15 menit pada §13.2 berlaku untuk reservasi tiket.

Untuk setiap pembayaran gelang, cocokkan referensi pesanan, nominal, dan mata uang dengan tagihan asal. Bandingkan waktu pembayaran berhasil yang tercatat pada penyedia dengan tenggat tagihan untuk menentukan apakah organizer membayar tepat waktu.

**Pesanan gelang tanpa QR.** Jika seluruh item tanpa QR, pesanan tidak memerlukan reservasi UID. Pembayaran yang berhasil pada atau sebelum tenggat menggunakan harga dan ongkir tagihan asal, termasuk bila notifikasi baru tiba setelah tarif berubah. Untuk pembayaran setelah tenggat, konfirmasikan pesanan asal satu kali jika setiap harga item dan ongkir tetap. Jika salah satu komponen berubah, terapkan aturan harga item dan ongkir di bawah.

**Pembayaran tepat waktu, notifikasi terlambat.** Jika pembayaran berhasil tepat waktu dan notifikasi baru tiba setelah cadangan UID dilepas, harga setiap item dan ongkir mengikuti tagihan yang dibayar, termasuk ketika tarif terbaru sudah berubah. Dalam satu transaksi, Core memeriksa seluruh ruang UID yang diperlukan. Jika kapasitas mencukupi, Core mencadangkan kembali seluruh kuantitas sekaligus dan mengonfirmasi pesanan asal satu kali. Jika satu ruang saja kurang, Core menutup pesanan dan mencatat satu kewajiban refund sebesar seluruh pembayaran terverifikasi, termasuk ongkir. Pada hasil ini, pesanan memakai 0 UID dan tidak masuk produksi. Notifikasi ulang merujuk pada hasil yang sama untuk transaksi penyedia itu, meski kapasitas kemudian berubah.

**Pembayaran gelang ber-QR setelah tenggat.** Untuk pembayaran yang berhasil setelah tenggat menurut penyedia, periksa apakah kapasitas di setiap ruang UID mencukupi seluruh kuantitas pada tagihan. Jika semua ruang mencukupi dan harga serta ongkir asal masih berlaku, pastikan seluruh kapasitas yang diperlukan tercadang dan konfirmasikan pesanan asal satu kali dalam satu transaksi. Pesanan dilanjutkan ke pemeriksaan teknis. Jika tarif berubah dan kapasitas mencukupi, gunakan aturan harga item dan ongkir di bawah.

**Kapasitas UID kurang setelah tenggat.** Jika satu saja ruang UID tidak mencukupi, Core menutup seluruh pesanan asal dan mencatat satu kewajiban refund sebesar seluruh pembayaran terverifikasi, termasuk ongkir, dalam satu transaksi. Hasil ini berlaku saat tarif tetap maupun berubah, termasuk jika harga salah satu item naik atau semua harga item tetap dan hanya ongkir turun. Pesanan memakai 0 UID dari semua ruang dan tidak masuk produksi. Tautkan hasilnya ke transaksi penyedia. Notifikasi berulang merujuk pada refund yang sama meskipun kapasitas kemudian bertambah.

Misalnya, untuk pesanan 100 gelang dengan 99 UID tersedia, organizer dapat memilih memesan 99 gelang melalui checkout baru. Core menghitung kembali harga dan ongkir untuk kuantitas baru dan memeriksa ketersediaan UID saat itu. Tagihan baru hanya diterbitkan setelah kapasitas untuk seluruh kuantitas pesanan baru berhasil dicadangkan.

**Ongkir naik setelah tagihan kedaluwarsa.** Jika organizer membayar nominal tagihan lama untuk gelang ber-QR setelah tenggat, harga gelang tetap, dan ongkir untuk alamat serta layanan yang sama sudah naik, Core mencatat satu refund penuh atas pembayaran lama, termasuk ongkir yang telah dibayar. Pesanan lama ditutup meskipun UID tersedia. Organizer mendapat tawaran checkout baru dengan ongkir dan total terbaru. Saat organizer memilih memesan kembali, Core memeriksa ulang ketersediaan UID. Tagihan baru diterbitkan setelah kapasitas untuk seluruh pesanan berhasil dicadangkan. Pemrosesan ulang notifikasi pembayaran lama merujuk pada refund yang sama.

**Ongkir turun setelah tagihan kedaluwarsa.** Jika organizer membayar nominal tagihan gelang ber-QR setelah tenggat, harga setiap item tetap, dan ongkir untuk alamat serta layanan yang sama turun, pesanan asal dapat dilanjutkan apabila seluruh UID masih tersedia. Dalam satu transaksi, Core mencadangkan kembali kapasitas untuk seluruh pesanan, mengonfirmasi pesanan asal dengan ongkir terbaru, dan mencatat kewajiban untuk mengembalikan selisih antara ongkir yang dibayar dan ongkir terbaru. Nominal pada tagihan dan pembayaran asal tetap tercatat. Pengiriman ulang notifikasi pembayaran merujuk pada konfirmasi pesanan dan refund yang sama.

**Harga item dan ongkir setelah tagihan kedaluwarsa.** Untuk pembayaran yang berhasil setelah tenggat, aturan berikut berlaku pada pesanan yang seluruh gelangnya tanpa QR dan pada pesanan ber-QR yang seluruh kapasitas UID-nya tersedia. Bandingkan harga satuan tiap item untuk varian dan kuantitas yang sama dengan harga pada tagihan asal. Bandingkan pula ongkir untuk alamat dan layanan yang sama. Catat keputusan dan kewajiban refund dalam satu transaksi untuk pembayaran asal. Notifikasi ulang merujuk pada hasil yang tersimpan.

- Jika harga satuan salah satu item atau ongkir naik, Core menutup pesanan asal, mencatat satu refund penuh termasuk ongkir, dan menawarkan checkout baru dengan rincian tarif terbaru. Pesanan asal tidak masuk produksi. Aturan ini juga berlaku ketika penurunan komponen lain membuat total terbaru sama atau lebih rendah. Jika organizer memilih memesan kembali, Core mencadangkan UID untuk seluruh item ber-QR pada pesanan baru sebelum menerbitkan tagihan.
- Jika setidaknya satu komponen turun dan sisanya tetap atau turun, Core mengonfirmasi pesanan asal dengan harga dan ongkir terbaru serta mencatat satu refund atas selisihnya. Kalikan penurunan harga satuan tiap item dengan kuantitas yang dibeli, jumlahkan hasilnya, lalu tambahkan penurunan ongkir satu kali untuk seluruh pesanan. Simpan rincian per item dan ongkir bersama pembayaran asal. Untuk item ber-QR, cadangkan kembali seluruh kapasitas UID yang diperlukan dalam transaksi yang sama.

**Pembatalan seluruh pesanan gelang yang sudah lunas.** Organizer boleh membatalkan seluruh pesanan selama belum ada satu pun item yang mulai diproduksi secara fisik. Pesanan tetap dapat dibatalkan selama pemeriksaan teknis, revisi, atau setelah desain disetujui. Batasnya adalah saat pekerjaan produksi pertama untuk salah satu item tercatat masuk status `IN_PRODUCTION`, termasuk jika baru satu batch dari item itu yang mulai. Setelah itu, Core menolak pembatalan seluruh pesanan meskipun item lain masih dalam antrean. Core mencatat waktu mulai produksi pertama sebagai acuan untuk seluruh pesanan.

**Refund penuh sebelum produksi fisik.** Jika seluruh pesanan dibatalkan sesuai batas di atas, organizer memperoleh kembali 100% dari nominal yang dibayar untuk pesanan tersebut, termasuk seluruh ongkir. Biaya pembatalan dan potongan peninjauan desain adalah Rp0, termasuk jika desain sudah ditinjau atau disetujui. Hitung sisa yang perlu dikembalikan dari nominal transaksi yang melunasi pesanan, dikurangi seluruh refund yang sudah dialokasikan pada transaksi itu. Perhitungkan seluruh selisih harga item dan ongkir yang sudah dialokasikan setelah tenggat serta refund dari pembatalan sebelumnya agar total pengembalian tepat sebesar pembayaran asal.

**Pembatalan per item pada pesanan gelang lunas.** Organizer boleh membatalkan seluruh kuantitas satu item selama belum ada satu pun batch item tersebut yang mulai diproduksi secara fisik. Core memeriksa riwayat `IN_PRODUCTION` untuk item yang dipilih. Jika gelang VIP sedang dicetak dan desain gelang Reguler masih direvisi, organizer dapat membatalkan item Reguler. Produksi dan pengiriman VIP tetap berjalan. Simpan rincian pembelian asal bersama catatan pembatalan item.

**Refund harga item yang dibatalkan.** Untuk setiap item yang memenuhi syarat pembatalan, organizer berhak atas 100% nominal yang dibayar untuk item itu pada transaksi asal. Hitung sisa refund harga item dengan mengurangi nominal tersebut sebesar refund harga yang sudah dialokasikan untuk item yang sama. Potongan peninjauan desain adalah Rp0, termasuk bila desain sudah ditinjau atau disetujui. Jumlahkan sisa refund harga item dan selisih ongkir yang masih terutang untuk pembatalan itu.

**Refund ongkir pada pembatalan per item.** Jika hanya sebagian item dibatalkan, hitung kembali ongkir untuk semua item yang tetap dikirim dengan alamat dan layanan kurir yang sama seperti pada pesanan asal. Untuk menghitung refund ongkir tambahan, kurangi ongkir pada pembayaran asal dengan ongkir kiriman yang tersisa dan seluruh refund ongkir yang sudah dialokasikan. Perhitungkan refund dari penurunan tarif setelah tenggat dan pembatalan sebelumnya. Jika hasilnya nol atau negatif, refund ongkir tambahan Rp0. Harga item dan ongkir dicatat sebagai dua komponen refund.

### 12.3 Design editor document model

Simpan artwork asli pada private object storage. Revisi desain memuat referensi versi template yang stabil, satuan fisik, transform, dan pengaturan layer. Koordinat menggunakan mm dan ukuran huruf menggunakan pt. Contoh ini memakai dimensi ilustratif.

```json
{
  "version": 1,
  "template_id": "paper-standard",
  "template_revision_id": "paper-standard-r3",
  "unit": "mm",
  "artwork": { "asset_id": "asset_01" },
  "layers": [
    {
      "type": "sequential_number",
      "enabled": true,
      "prefix": "KMX",
      "start_from": 1,
      "digits": 6,
      "position": { "x": 120, "y": 10 },
      "font_size_pt": 10,
      "color": "#000000"
    },
    {
      "type": "qr_code",
      "enabled": true,
      "prefix": "KMX",
      "uid_digits": 10,
      "position": { "x": 145, "y": 5 },
      "size_mm": 15,
      "color": "#000000"
    }
  ]
}
```

Pemeriksaan teknis mencakup tipe dan ukuran file, batas template, transform, safe area, bleed, font, kontras QR, ukuran modul, dan quiet zone. Checkout mencatat persetujuan organizer atas pratinjau, revisi desain, revisi template serta hash aset yang persis digunakan. Pesanan dan cetak ulang menggunakan versi yang direkam saat persetujuan. Perubahan template katalog berlaku ketika suatu desain memilih versi baru.

Produksi dapat mencetak revisi yang sudah disetujui setelah lolos pemeriksaan teknis. Bila tim perlu mengubah tampilan, buat revisi dan pratinjau baru, minta persetujuan organizer, lalu catat versi, aktor, dan waktunya. Studio menggunakan berkas produksi dari revisi terakhir yang memenuhi kedua syarat. Riwayat revisi sebelumnya tetap dapat ditelusuri.

### 12.4 Number and UID generation

- Sequential Number: `prefix + zero-padded numeric sequence`; contoh `KMX000001`. Jika 6 digit dipilih, `start_from + quantity - 1 <= 999999`. Untuk jumlah digit lebih kecil, gunakan batas `10^digits - 1`. Validasi checked arithmetic dan quantity positif. Scope uniqueness yang diusulkan: per batch untuk serial cetak.
- QR UID: `prefix + numeric UID`, maksimal 10 digit numerik. Gunakan generator backend dan database unique constraint pada canonical scan value. Secure random dengan collision retry terikat adalah opsi; kapasitas namespace harus dipantau. Jika UID diterbitkan lintas ticket/wristband, gunakan namespace payload atau registry yang menjamin resolusi tidak ambigu.
- Gunakan UUID internal yang terpisah dari serial/UID cetak. Simpan serial dan UID sebagai string agar leading zero tidak hilang.
- Jangan gunakan `MAX(uid) + 1` tanpa concurrency control. Generation/reservation dan persistence harus idempotent berdasarkan order item/batch identity, agar retry tidak menciptakan nomor berbeda.
- Validasi overflow nomor urut dan sisa ruang UID sebelum pembayaran. Untuk gelang ber-QR, reservasi kapasitas dibuat secara atomik per ruang nomor pada saat tagihan diterbitkan dan berlaku sampai batas pembayaran. Dua checkout yang memperebutkan kapasitas terakhir hanya dapat menggunakan bagian yang berhasil dicadangkan. Tagihan batal atau kedaluwarsa melepas kapasitas yang belum dikonsumsi. Setelah pembayaran terverifikasi dan seluruh kapasitas yang diperlukan terjamin, kapasitas yang dicadangkan dikonversi menjadi unit dengan UID stabil. Untuk hasil pembayaran yang masih tidak pasti, lakukan rekonsiliasi sebelum menggunakan kembali kapasitas. Jika cadangan sudah dilepas, gunakan harga dan ongkir tagihan asal untuk pembayaran yang berhasil tepat waktu. Untuk pembayaran setelah tenggat, periksa ketersediaan seluruh ruang UID beserta perubahan harga dan ongkir sesuai §12.2 sebelum mengonfirmasi pesanan.
- QR statis dapat disalin dan ruang 10 digit terbatas; UID adalah identifier, bukan rahasia atau bukti identitas. Validasi akses berdasarkan server, scope, status dan entitlement.
- Wristband tanpa QR dapat diaktifkan sebagai batch produksi, tetapi tidak otomatis memiliki credential individual yang dapat dipindai.

### 12.5 Production package and CSV

Setiap item pada pesanan gelang yang sudah dikonfirmasi untuk dipenuhi memiliki production package. Satu item dapat dibagi menjadi beberapa batch. Worker menyimpan unit dan, untuk item ber-QR, UID tiap unit terlebih dahulu, kemudian mengekspor CSV dan manifest dari data tersebut. Console meninjau order, dan Studio memperoleh aset dengan versi persetujuan yang tepat. Pengulangan ekspor untuk batch dan revisi yang sama menghasilkan daftar nomor dan UID yang sama.

Ketika worker memproses `OrderConfirmed`, periksa kembali status pesanan dan tiap item dalam transaksi yang membentuk unit, batch, dan pekerjaan produksi. Gunakan kontrol konkurensi yang sama dengan pembatalan pada §12.6. Jika pembatalan tercatat lebih dahulu, lewati item tersebut. Jika batch lebih dahulu terbentuk, pembatalan yang sah mencabut batch dan membatalkan pekerjaannya.

**Cetak ulang akibat cacat yang ditemukan saat QC sebelum pengiriman.** Tim boleh mencetak ulang UID yang sama setelah gelang cacat dimusnahkan dan pemusnahannya dicatat. Jika gelang cacat tidak ditemukan atau pemusnahannya belum dapat dipastikan, cabut UID lama dan terbitkan UID baru untuk unit pengganti. Catat batch, hubungan antara unit/UID lama dan pengganti, petugas, alasan, serta versi manifest. Pengganti memenuhi jumlah unit pesanan semula dan mengikuti syarat aktivasi pesanan pada §12.7. Untuk kerusakan yang ditemukan saat organizer menerima kiriman, gunakan UID baru sesuai §12.7.

```csv
row,sequence_number,qr_uid
1,KMX000001,KMX8472936105
2,KMX000002,KMX7104829361
3,KMX000003,KMX2938471056
4,KMX000004,KMX5821047396
```

CSV ini sample data, bukan credential produksi. Jika fitur dinonaktifkan, kolom terkait dapat kosong sesuai kontrak manifest. CSV harus UTF-8, stable ordering, quote/escape sesuai format dan aman dari spreadsheet formula injection pada field input user. Jumlah row harus sama dengan unit count. Manifest memuat batch ID, order item ID, design revision, template version, feature flags, quantity, checksum dan export version. Format CSV dan font/color/profile produksi perlu fixture serta acceptance test bersama tim Studio.

```text
private-storage/
└── organizers/{organizer_id}/
    └── activities/{activity_id}/
        └── orders/{order_id}/
            └── items/{item_id}/
                ├── artwork/{asset_id}/original
                ├── design/revision-001.json
                ├── preview/preview.png
                └── production/{batch_id}/
                    ├── manifest.json
                    ├── data.csv
                    └── print-ready.pdf
```

`print-ready.pdf` adalah target artifact yang diusulkan jika sesuai workflow printer. Storage path bukan authorization; gunakan private bucket, authorized access, temporary signed URL, checksum dan audit download. Tidak menyimpan design atau credential dataset pada public bucket.

### 12.6 Independent state machines

| Aggregate | State baseline |
| --- | --- |
| Order | `PENDING_PAYMENT`, `CONFIRMED`, `COMPLETED`, `CANCELLED` |
| Payment attempt | `PENDING`, `PAID`, `FAILED`, `EXPIRED`. Setiap transaksi provider yang berbeda memiliki catatan sendiri. |
| Refund | Permintaan, proses provider, hasil dan rekonsiliasi dicatat terpisah dari attempt yang dibayar. |
| Production job | `QUEUED`, `IN_REVIEW`, `REVISION_REQUIRED`, `AWAITING_ORGANIZER_APPROVAL`, `APPROVED`, `IN_PRODUCTION`, `QUALITY_CHECK`, `COMPLETED`, `CANCELLED` |
| Shipment | `PENDING`, `BOOKED`, `IN_TRANSIT`, `DELIVERED`, `FAILED`, `CANCELLED` |
| Batch | `GENERATED`, `INACTIVE`, `ACTIVE`, `REVOKED` |

Setiap transisi memiliki command, guard status dan audit. Core mengonfirmasi pesanan gelang satu kali setelah pembayaran terverifikasi dan seluruh kapasitas UID yang diperlukan sudah dicadangkan sesuai §12.2. Produksi hanya memakai revisi yang disetujui dan lolos pemeriksaan teknis. Booking pengiriman mengalokasikan item siap kirim. Alur normal batch mengikuti `GENERATED → INACTIVE → ACTIVE → REVOKED`. Jika pesanan atau item dibatalkan sebelum produksi, batch terkait yang berstatus `GENERATED` atau `INACTIVE` beralih langsung ke `REVOKED`. Seluruh batch yang tetap dipesan baru aktif sesudah konfirmasi penerimaan lengkap pada §12.7. Status order pada UI adalah proyeksi dari pembayaran, produksi, pengiriman dan penerimaan.

Untuk pembatalan per item, Core memeriksa riwayat produksi item terpilih dalam transaksi yang juga mengendalikan perintah mulai produksi. Jika pembatalan tercatat lebih dulu, tandai item dibatalkan, batalkan pekerjaan produksinya, cabut batch milik item itu, dan keluarkan item dari alokasi kiriman. Perintah mulai produksi untuk item yang sudah dibatalkan ditolak. Jika satu batch item tersebut lebih dulu masuk `IN_PRODUCTION`, pembatalan item ditolak. Alokasikan satu kali sisa refund harga item yang dihitung sesuai §12.2. Tautkan komponen harga dan ongkir ke pembatalan, item, serta pembayaran asal agar permintaan berulang merujuk pada refund yang sama. Jika masih ada item yang tetap dipesan, lanjutkan pemenuhannya. Saat membukukan refund ongkir, periksa kembali item yang tersisa dan jumlah refund ongkir yang sudah dialokasikan pada pesanan itu agar dua pembatalan bersamaan tidak menggandakan pengembalian. Jika item terakhir dibatalkan sebelum produksi, tandai pesanan `CANCELLED` dan hitung sisa refund penuh sesuai §12.2.

Core memproses pembatalan penuh dan perintah Studio untuk memulai produksi dengan kontrol konkurensi pada pesanan yang sama. Studio hanya memulai pekerjaan fisik setelah transisi ke `IN_PRODUCTION` berhasil dicatat. Jika pembatalan tercatat lebih dulu, Core menetapkan pesanan dan pekerjaan produksinya sebagai `CANCELLED` serta mencabut batch yang telah dibuat. Dalam transaksi yang sama, Core mencatat sisa kewajiban refund penuh sesuai §12.2 setelah memperhitungkan seluruh komponen refund yang sudah dialokasikan pada pembayaran asal. Perintah mulai produksi berikutnya ditolak. Jika item pertama sudah mulai diproduksi, pembatalan penuh ditolak sesuai §12.2. Pengulangan permintaan pembatalan yang telah berhasil mengembalikan hasil semula. Pembayaran asal tetap tercatat sebagai `PAID`. Simpan status refund secara terpisah dan gunakan referensi refund yang sama pada setiap percobaan ulang. Dana dicatat telah dikembalikan setelah penyedia mengonfirmasi keberhasilan. Pengembalian transaksi kelebihan bayar mengikuti §16.1.

### 12.7 Receipt confirmation and batch activation

Penerimaan dikonfirmasi per pesanan gelang. Pengiriman fisik boleh terbagi. Untuk pesanan 1.000 gelang, kiriman pertama 600 dan kiriman berikutnya 400 dicatat terpisah. Pesanan siap dikonfirmasi setelah seluruh unit dari item yang tetap dipesan diterima dalam kondisi layak. Petugas penerima mengonfirmasi pesanan satu kali. Batch dari item yang dibatalkan tetap berstatus `REVOKED`. Jika seluruh item dibatalkan, alur penerimaan ditutup tanpa menerbitkan kode aktivasi.

**Penerima yang ditunjuk per pesanan.** Organizer menunjuk satu petugas untuk memeriksa jumlah dan kondisi seluruh gelang pada pesanan itu. Catat identitas petugas pada pesanan. Petugas tersebut harus memiliki izin `wristbands.batches.activate` pada Activity terkait. Setelah seluruh gelang diterima lengkap dan layak, kode enam digit hanya dikirim ke alamat email terverifikasi milik petugas yang ditunjuk.

**Catatan pemeriksaan per kiriman.** Untuk setiap item pesanan pada kiriman itu, petugas penerima mencatat jumlah yang diterima dan jumlah yang layak. Sistem mengaitkan catatan dengan pesanan dan kiriman serta menyimpan identitas petugas dan waktu pemeriksaan. Jika jumlah tiap item sesuai rencana kiriman dan seluruh gelang layak, catatan ini cukup sebagai bukti. Foto kiriman atau bukti serah terima bersifat opsional.

**Gelang rusak saat diterima.** Untuk setiap jenis kerusakan pada kiriman itu, petugas mencatat jumlah gelang yang terdampak dan melampirkan sedikitnya satu foto contoh yang memperlihatkan kerusakannya. Gelang rusak termasuk dalam jumlah yang diterima. Hanya gelang layak yang diperhitungkan untuk kelengkapan pesanan.

**Penanganan fisik gelang rusak.** Organizer memisahkan gelang yang tiba rusak dari stok layak dan menyimpannya sampai ada arahan tim pemenuhan. Setelah menyetujui penggantian, tim menentukan unit mana yang perlu dikembalikan untuk pemeriksaan dan mana yang boleh dimusnahkan di lokasi. Tim dapat meminta sebagian unit sebagai sampel. Laporan kerusakan memuat jumlah per item untuk setiap tindakan yang diarahkan. Organizer mencatat pelaksanaannya saat unit dikembalikan atau dimusnahkan.

**Jumlah kiriman kurang.** Jika jumlah yang diterima kurang dari yang tercantum pada surat jalan, petugas mencatat nomor surat jalan dan merinci jumlah yang seharusnya tiba, jumlah yang diterima, serta selisihnya per item. Catatan ini cukup untuk melaporkan kekurangan meskipun kurir sudah pergi. Unit yang dijadwalkan untuk kiriman berikutnya tetap tercatat sebagai sisa pesanan.

**Pencocokan UID per kiriman.** Saat menyiapkan kiriman, tim pemenuhan menyimpan satu daftar UID gelang ber-QR yang dialokasikan untuk kiriman itu beserta item pesanannya. Jika jumlah gelang kurang dan UID yang hilang belum diketahui, petugas penerima memindai seluruh gelang ber-QR yang tiba dari kiriman tersebut, termasuk yang rusak. Tim pemenuhan membandingkan UID unik hasil pindai dengan daftar kiriman dan mencocokkan hasilnya dengan jumlah fisik per item. Pemindaian ulang atas gelang yang sama dihitung sekali. Jika QR tak terbaca atau UID berasal dari kiriman lain, tim menelusuri selisih sebelum menetapkan UID yang hilang. Penggantian dan pencabutan UID mengikuti persetujuan tim setelah kehilangan dipastikan.

**Persetujuan kiriman susulan atau pengganti.** Setelah laporan kekurangan atau kerusakan lengkap, tim pemenuhan memeriksa catatan penerimaan, bukti laporan, dan alokasi kiriman per item. Tim memperhitungkan unit yang sudah dijadwalkan atau sedang dalam perjalanan untuk menutup selisih yang sama, lalu menyetujui jumlah yang masih perlu dikirim. Kiriman untuk menindaklanjuti laporan hanya boleh dikirim setelah persetujuan tim. Sistem menautkan laporan, petugas yang menyetujui, jumlah yang disetujui per item, dan alokasi kirimannya. Pemrosesan ulang persetujuan yang sama tidak menggandakan alokasi. Gelang susulan atau pengganti dihitung untuk kelengkapan pesanan setelah petugas penerima mencatatnya sebagai layak.

**Biaya kiriman susulan atau pengganti.** Jika kekurangan atau kerusakan terjadi sebelum organizer menerima gelang, KEMXTRI menanggung biaya gelang dan ongkir untuk jumlah yang disetujui tim pemenuhan. Biaya tambahan bagi organizer adalah Rp0. Jika ada klaim kepada kurir atau mitra produksi, KEMXTRI mengurusnya secara terpisah. Kiriman yang sudah disetujui dapat berjalan selama klaim diproses.

**Stok gelang rusak setelah diterima layak.** Jika gelang diterima dalam kondisi baik kemudian rusak saat disimpan organizer sebelum ditautkan ke e-ticket, organizer menanggung biaya gelang pengganti. Catat unit yang rusak pada stok Activity dan keluarkan dari jumlah siap tukar. Untuk gelang ber-QR, kaitkan laporan dengan UID unit yang rusak agar loket hanya dapat menyerahkan unit yang masih layak. Pengulangan laporan untuk unit yang sama mempertahankan jumlah stok dan penggantian yang sudah tercatat.

**UID pengganti untuk gelang yang hilang dalam pengiriman atau tiba rusak.** Setiap gelang ber-QR yang diganti saat penerimaan mendapat UID baru. Saat tim pemenuhan menyetujui penggantian unit yang telah teridentifikasi, Core mencatat persetujuan dan mencabut UID lama secara permanen dalam satu transaksi. Tautkan UID baru ke UID lama dan laporan asal. Pemrosesan ulang persetujuan merujuk pada pengganti yang sama. UID gelang yang tiba rusak tetap dicabut baik unitnya dikembalikan sebagai sampel maupun dimusnahkan di lokasi. Jika gelang yang hilang ditemukan, petugas menyisihkannya dari stok. Dari setiap pasangan, hanya gelang pengganti yang dihitung sebagai unit layak setelah diterima dan diperiksa.

**Pergantian penerima sebelum aktivasi.** Jika penerima berhalangan, organizer yang berwenang atas pesanan dapat langsung menunjuk pengganti dengan izin `wristbands.batches.activate` pada Activity yang sama. Core memeriksa bahwa penerimaan pesanan belum dikonfirmasi. Dalam satu transaksi, Core memperbarui penunjukan, membatalkan semua kode pesanan yang masih berlaku, dan mencatat identitas penerima lama, penerima baru, pihak yang melakukan pergantian, serta waktu perubahan.

Petugas pengganti memeriksa jumlah dan kondisi gelang dari seluruh kiriman pada pesanan tersebut. Setelah pesanan lengkap dan layak, ia dapat meminta kode enam digit baru dari akunnya. Kode dikirim ke alamat email terverifikasi milik petugas pengganti.

| Property | Baseline |
| --- | --- |
| Length | 6 numeric digits, preserve leading zeros |
| Lifetime | 15 minutes from issue |
| Attempts | Maximum 5 per challenge plus cumulative rate limit |
| Resend cooldown | 60 seconds |
| Usage | Sekali pakai. Penerbitan ulang membatalkan kode sebelumnya. Pergantian penerima membatalkan semua kode yang masih berlaku pada pesanan itu. |
| Storage | Keyed HMAC / protected verifier; never plaintext in logs |
| Scope | Akun terautentikasi milik petugas yang ditunjuk, organizer, Activity, pesanan, dan seluruh alokasi batch yang tercakup dalam konfirmasi |
| Audit | Penunjukan dan pergantian penerima, penerbitan kode, percobaan gagal, konfirmasi penerimaan, dan aktivasi batch |

Untuk setiap item yang tetap dipesan, Core menjumlahkan gelang layak dari catatan tiap kiriman, termasuk kiriman susulan dan pengganti unit cacat, lalu membandingkannya dengan jumlah yang dipesan untuk item itu. Pengiriman ulang catatan pemeriksaan yang sama dihitung satu kali. Status terkirim dari kurir memperbarui tracking. Saat menerbitkan atau menerbitkan ulang kode, Core mencocokkan akun pada sesi dengan petugas penerima yang tercatat pada pesanan dan memeriksa izin aktivasinya. Ikat challenge ke identitas penerima, pesanan, dan alokasi batch yang berlaku. Penerima dapat meminta kode baru bila email tertunda atau kode kedaluwarsa.

Core menyelesaikan konfirmasi dalam satu transaksi. Periksa kembali akun petugas, penunjukan pada pesanan, izin aktivasi, jumlah layak, status pesanan, dan alokasi batch. Verifikasi dan konsumsi kode, catat konfirmasi beserta identitas petugas, aktifkan batch yang layak dari item yang tetap dipesan, lalu tulis outbox. Retry mengembalikan hasil yang sama. Perubahan alokasi membatalkan challenge sebelumnya. Aktivasi menyiapkan unit untuk dipakai pada Activity. Registry tetap menolak UID yang sudah dicabut meski batch asalnya aktif. Hak masuk per orang dibentuk melalui penukaran tiket yang sah.

## 13. Ticket marketplace and operational systems

### 13.1 Common credential and entitlement model

```mermaid
flowchart TD
    T[Named e-ticket] --> E[Exchange counter verifies holder identity]
    W[Active QR wristband] --> E
    E --> C[Credential registry and ticket-wristband binding]
    C --> G[Gate access grants for the e-ticket]
    C --> R[Redemption benefits in later phase]
    C --> P[POS benefit lookup in later phase]
    G --> L[Access scan log]
    R --> U[Redemption usage log]
    P --> S[POS sales]
```

Pada rilis pertama, QR e-ticket digunakan pada loket penukaran. Gelang QR yang sudah ditautkan kepada pemegang tiket menjadi credential yang diperiksa di gate. QR memuat pengenal yang dapat diresolusikan oleh Core. Data identitas, saldo, dan rincian hak berada di backend. Modul `access` memiliki registry credential dan access grants. Modul `ticketing` memiliki peserta, reservasi, e-ticket, serta catatan penukarannya. Hak benefit pada fase berikutnya dimiliki domain terkait.

Contohnya, tiket VIP dapat memberi satu hak masuk ke venue dan hak terpisah untuk mengakses zona VIP di dalamnya. Pada fase benefit, organizer dapat menambahkan satu welcome drink, satu makan siang per hari, satu merchandise, atau diskon F&B sesuai kebijakan. Setiap entitlement memiliki scope, batas penggunaan, dan periode berlaku.

### 13.2 Ticket Marketplace

**Pembeli, penjual, dan Ticket Holder.** Organizer mengatur jenis tiket, harga, kuota dan periode penjualan untuk Activity yang terpublikasi. Nama organizer tercantum sebagai penjual saat checkout dan pada bukti pembelian. KEMXTRI menyediakan layanan pemesanan dan pembayaran. Kuota Activity dan kuota jenis tiket membatasi penjualan. Jumlah gelang yang sudah dipesan, dibayar atau diaktifkan dipantau untuk persiapan loket. Contohnya, kuota 1.500 tiket boleh dijual ketika baru 1.000 gelang dipesan.

Pembeli wajib masuk ke akun KEMXTRI sebelum membayar. Setiap e-ticket diterbitkan untuk tepat satu **Ticket Holder** dengan **nama lengkap, jenis identitas, dan nomor identitas**. Ticket Holder boleh hadir tanpa akun KEMXTRI. Satu pembeli dapat memesan tiket untuk peserta lain atau rombongan, dengan data satu orang berbeda untuk setiap tiket. Setelah terbit, tiket terikat pada pemegangnya. Petugas berwenang dapat membetulkan salah ketik setelah memastikan orangnya sama. Catat alasan, petugas, waktu serta referensi perubahan. Pemindahtanganan kepada orang lain ditolak.

**Identitas acuan Ticket Holder.** Peserta yang memiliki Nomor Induk Kependudukan (NIK) menggunakan NIK untuk reservasi dan penukaran, termasuk bila peserta juga memiliki paspor. Untuk peserta tanpa NIK, pembeli mengisi nomor paspor dan negara penerbit. Ketentuan ini berlaku untuk semua jenis tiket pada Activity yang sama. Acuan awal berasal dari data yang diisi pembeli saat checkout. Di loket, petugas menggunakan acuan pada tiket setelah memperhitungkan pembaruan yang telah disetujui.

**Pembaruan paspor setelah pembelian.** Ticket Holder tanpa NIK yang memperbarui paspornya dapat memakai e-ticket semula. Petugas berwenang memeriksa paspor baru milik peserta beserta salah satu bukti berikut.

- **Paspor lama peserta.** Nomor dan negara penerbitnya cocok dengan acuan pada e-ticket. Petugas memastikan paspor lama dan paspor baru merujuk pada pemegang yang sama.
- **Bukti resmi dari penerbit paspor.** Petugas memverifikasi keasliannya dan memastikan bukti tersebut menghubungkan nomor paspor lama yang tercatat pada tiket dengan nomor paspor baru milik peserta. Jalur ini juga berlaku ketika peserta sudah menyerahkan paspor lamanya.

Sebelum menyimpan perubahan, Core memastikan pasangan negara penerbit dan nomor paspor baru belum terikat pada reservasi atau tiket aktif lain di Activity tersebut. Jika bukti penghubung diterima dan acuan baru tersedia, petugas mencatat pembaruan pada e-ticket yang sama. Loket kemudian mencocokkan identitas dengan paspor baru. Tiket tetap mewakili satu tempat bagi pemegang yang sama serta mempertahankan status penukaran dan riwayat penggunaan hak masuk. Jika bukti belum cukup atau acuan baru terikat ke klaim aktif lain, petugas menghentikan pembaruan dan mempertahankan data yang sudah tercatat.

**Reservasi dan waktu pembayaran.** Dalam satu Activity, satu Ticket Holder hanya boleh menempati satu tempat, dari reservasi aktif hingga tiket terbit dan gelang ditautkan. Batas ini berlaku lintas akun pembeli, pesanan dan jenis tiket. Backend memeriksa duplikasi dalam pesanan yang sama serta terhadap peserta Activity tersebut. Saat checkout, cadangkan kuota dan identitas seluruh peserta secara atomik. Dua pembeli yang memesan untuk peserta yang sama pada waktu bersamaan hanya dapat memperoleh satu reservasi aktif. Pesanan yang bentrok mendapat hasil sebelum pembayaran, tanpa membuka data pembeli lain.

**Kanal pembayaran tiket saat pilot.** Untuk pesanan satu e-ticket, tawarkan hanya kanal yang lulus semua skenario refund tiket tunggal, termasuk refund penuh dan refund dengan nominal lebih kecil daripada pembayaran asal. Kanal yang hanya dapat memproses satu refund per transaksi boleh digunakan untuk pesanan satu tiket jika syarat itu terpenuhi. Untuk pesanan dua e-ticket atau lebih, kanal juga harus sudah teruji dapat mengembalikan dana per tiket secara terpisah dari satu pembayaran, termasuk pada hari berbeda, hingga mencakup jumlah tiket dalam pesanan.

Tampilkan kanal yang memenuhi syarat sesuai jumlah seluruh e-ticket dalam pesanan, termasuk tiket dari jenis yang berbeda. Jika jumlah tiket berubah, perbarui pilihan kanal. Sebelum menerbitkan instruksi pembayaran, Core memeriksa kembali jumlah tiket dan kelayakan kanal. Jika tidak ada kanal yang memenuhi syarat, beri tahu pembeli saat checkout dan akhiri persiapan pembayaran sesuai aturan reservasi.

Reservasi berlaku **15 menit untuk semua metode pembayaran tiket**, terhitung sejak instruksi pembayaran tersedia. Waktu mengisi data rombongan berada sebelum awal hitungan. Simpan `payment_instructions_available_at` dan `expires_at`, lalu tampilkan tenggat kepada pembeli. Bila penyedia gagal menyiapkan instruksi, selesaikan atau lepaskan alokasi persiapan secara idempoten. Pembatalan atau kedaluwarsa reservasi yang belum dibayar melepas kuota dan klaim atas identitas dalam transaksi yang sama. Jika kuota dan identitas masih dialokasikan untuk seluruh pesanan, pembayaran terverifikasi menghasilkan e-ticket satu kali.

**Nomor urut penerbitan e-ticket.** Saat menerbitkan e-ticket, Core menetapkan nomor urut yang meningkat dan unik dalam Activity. Setiap tiket dalam pesanan rombongan mendapat nomor tersendiri, termasuk jika semua tiket terbit dalam satu transaksi. Pemrosesan ulang penerbitan dan penggantian gelang mempertahankan nomor yang sama. Gunakan nomor ini untuk mengurutkan pendanaan refund jika waktu pelunasan identik (§16.1).

**Pembayaran terlambat.** Gunakan waktu pembayaran yang dikonfirmasi penyedia untuk membedakan transaksi yang dibayar lewat tenggat dari notifikasi yang terlambat dikirim. Jika pelanggan benar-benar membayar sesudah tenggat, coba alokasikan kembali kuota dan identitas untuk **seluruh** pesanan dalam satu transaksi. Jika semuanya tersedia, terbitkan semua tiket. Bila satu tempat atau satu identitas sudah teralokasi, seluruh pembayaran masuk proses pengembalian dana. Jangan menerbitkan sebagian pesanan.

**Pembayaran tepat waktu dengan konfirmasi terlambat.** Core mencocokkan waktu bayar yang dicatat penyedia, status pembayaran, referensi transaksi dan pesanan, nominal, serta mata uang. Jika seluruh kuota dan identitas masih dialokasikan untuk pesanan itu, Core menerbitkan semua e-ticket satu kali. Jika reservasi asal sudah dilepas tetapi seluruh kuota dan identitas tersedia saat pemeriksaan pertama, cadangkan kembali semuanya dan terbitkan seluruh e-ticket dalam satu transaksi. Jika pembayaran terverifikasi tetapi reservasi sudah dilepas dan kuota habis karena terjual kepada pembeli lain, Core otomatis mengajukan **refund penuh** atas pembayaran pesanan yang gagal dipenuhi. Jumlahnya mencakup biaya layanan yang ditagihkan dalam pembayaran tersebut. Tiket yang sudah terbit untuk pembeli lain tetap sah.

Core memeriksa status pesanan, kuota, dan klaim identitas serta mencatat keputusan refund dan pekerjaan pengirimannya dalam satu transaksi. Pengiriman ke penyedia memakai satu referensi refund untuk pembayaran tersebut. Pemberitahuan kepada pembeli menjelaskan bahwa tiket tidak tersedia dan pengembalian sedang diproses. Tampilkan status *dana dikembalikan* setelah penyedia mengonfirmasi keberhasilan. Notifikasi berulang untuk pembayaran yang sama mengembalikan hasil semula. Jika data pembayaran belum cocok, tahan penerbitan untuk rekonsiliasi.

**Benturan identitas setelah pembayaran tepat waktu.** Jika penyedia mengonfirmasi bahwa pembayaran berhasil dalam tenggat, tetapi notifikasi tiba setelah reservasi asal dilepas dan kuota masih tersedia, periksa klaim setiap Ticket Holder pada Activity yang sama. Jika benturan hanya berasal dari reservasi aktif pesanan lain, tahan penerbitan seluruh pesanan yang sudah dibayar selama sisa masa berlaku masing-masing reservasi itu. Tampilkan status menunggu kepada pembayar tanpa mengungkap data pembeli lain. Pengiriman ulang notifikasi merujuk pada catatan penantian dan tenggat semula.

Setelah semua reservasi yang menghalangi pesanan berakhir dan klaim terkait dilepas, Core mencoba mengalokasikan kembali kuota dan identitas untuk seluruh pesanan dalam satu transaksi. Jika berhasil, terbitkan semua e-ticket satu kali. Jika salah satu identitas sudah memiliki e-ticket sah dari pesanan lain, baik saat pemeriksaan awal maupun selama menunggu, atau jika alokasi ulang seluruh pesanan gagal, tutup pesanan tertunda dan ajukan satu refund penuh kepada pembayar asal, termasuk biaya layanan yang dibayar. E-ticket yang sudah terbit untuk pesanan lain tetap sah. Kedaluwarsa reservasi, penerbitan e-ticket pada pesanan lain, dan notifikasi pembayaran yang datang bersamaan harus menghasilkan satu keputusan akhir untuk transaksi asal.

**Dasar pengembalian dana tiket.** Gunakan alasan pengembalian dan rincian pembayaran asal untuk menentukan apakah biaya layanan ikut dikembalikan.

| Kejadian | Nominal pengembalian |
| --- | --- |
| Pembayaran terverifikasi dan seluruh pesanan gagal diterbitkan sesuai aturan alokasi di atas | Seluruh pembayaran untuk pesanan itu, termasuk biaya layanan yang dibayar. |
| Refund sukarela disetujui untuk e-ticket yang memenuhi syarat | Harga e-ticket setelah diskon. Biaya layanan yang ditagihkan terpisah tetap dikenakan. |
| Organizer membatalkan Activity sebelum waktu mulai aktual | Harga setelah diskon untuk setiap e-ticket lunas yang memenuhi syarat, termasuk milik peserta yang sudah masuk lebih awal. Biaya layanan terpisah tetap dikenakan. |
| Activity dihentikan permanen setelah waktu mulai aktual | Persentase hasil peninjauan KEMXTRI untuk hak program terkait, dari 0% sampai 100% atas harga e-ticket setelah diskon. |

**Refund sukarela atas permintaan pembeli.** Jika pembeli membatalkan tiket atas kemauan sendiri saat acara tetap berlangsung, KEMXTRI menetapkan satu kebijakan untuk seluruh Activity. Setiap organizer menjadi penjual tiket dan menerapkan syarat kelayakan, tenggat pengajuan, serta perhitungan besaran refund yang sama.

Untuk e-ticket yang belum ditukar dengan gelang, pembeli dapat mengajukan refund sukarela **paling lambat 48 jam sebelum waktu mulai yang dijadwalkan untuk Activity**. Tampilkan tenggat dalam zona waktu Activity. Permintaan yang diterima tepat pada tenggat masih memenuhi syarat waktu. Misalnya, untuk acara Sabtu pukul 18.00, pengajuan pada Kamis pukul 18.00 masih tepat waktu. Core menilai tenggat dari waktu penerimaan pengajuan yang dicatat, termasuk ketika tim keuangan perlu memeriksa data sesudah tenggat.

**Penukaran mengakhiri hak refund sukarela.** Saat penukaran e-ticket selesai dan gelang diserahkan di loket, hak refund sukarela untuk tiket itu berakhir. Core menggunakan catatan penukaran yang berhasil untuk menolak pengajuan refund sukarela berikutnya dengan alasan tiket sudah ditukar. Aturan ini berlaku juga jika pengajuan masih dalam tenggat 48 jam dan gelang belum pernah dipindai untuk masuk.

Jika permohonan refund sukarela disetujui, pembeli menerima **100% harga tiket yang benar-benar dibayar setelah diskon**. Biaya layanan yang ditagihkan secara terpisah dikecualikan dari refund. Misalnya, harga tiket setelah diskon Rp200.000 dan biaya layanan terpisah Rp10.000 menghasilkan total pembayaran Rp210.000 dan refund sukarela Rp200.000. Gunakan rincian harga pada transaksi pembelian untuk menghitung nominal tersebut.

**Pengajuan per e-ticket.** Dalam pesanan yang berisi beberapa e-ticket, pembeli memilih tiket yang ingin dibatalkan. Periksa tenggat dan status penukaran pada tiket yang dipilih. Jika permohonan disetujui, cabut QR tiket tersebut dan proses pengembalian berdasarkan harga setelah diskon yang dibayar untuk tiket itu. Peserta lain dalam pesanan yang sama tetap dapat menukar tiket mereka dengan gelang. Kaitkan rincian refund dengan e-ticket dan pembayaran asal sehingga keputusan serta pengembalian dana dapat ditelusuri per tiket, termasuk saat permintaan diulang.

**Persetujuan otomatis.** Core menyetujui refund sukarela per e-ticket jika pembeli mengajukan tepat waktu, tiket belum ditukar, pembayaran terverifikasi dan cocok dengan pesanan, serta belum ada refund untuk tiket itu. Periksa status penukaran dan catat persetujuan, pencabutan QR, serta pekerjaan pengembalian secara atomik. Worker mengirim permintaan ke penyedia pembayaran dengan referensi refund yang sama saat retry. Permintaan berulang untuk tiket yang sama mengembalikan status proses yang sudah ada.

**Penukaran selama pemeriksaan refund.** Jika data pesanan atau pembayaran tidak cocok dan pengajuan atas e-ticket yang belum ditukar masuk pemeriksaan tim keuangan KEMXTRI, Core mencatat kasus serta menahan penukaran tiket itu dalam satu transaksi. Loket menampilkan status pemeriksaan dan menunda penyerahan gelang untuk tiket tersebut. Klaim Ticket Holder tetap terikat. Penukaran tiket lain dalam pesanan mengikuti status masing-masing.

Jika tim keuangan menyetujui refund, Core mencabut QR tiket terkait dan mengajukan pengembalian dana satu kali. Jika permohonan ditolak, Core melepas penahanan untuk kasus itu. Loket dapat melanjutkan penukaran selama tiket masih berlaku dan memenuhi syarat penukaran. Penolakan permohonan hanya menghapus penahanan refund untuk tiket tersebut.

Setelah disetujui, tampilkan kepada pembeli bahwa pengembalian sedang diproses. Tampilkan status **dana dikembalikan** hanya setelah penyedia pembayaran mengonfirmasi keberhasilan. Jika hasil penyedia belum pasti, rekonsiliasi menggunakan referensi refund tersebut.

**Pembatalan oleh organizer sebelum Activity dimulai.** Jika organizer membatalkan Activity sebelum acara benar-benar dimulai, setiap e-ticket lunas memenuhi syarat refund otomatis. Jika waktu mulai sudah tercatat, bandingkan waktu pembatalan dengan waktu mulai aktual pada §11. Aturan ini mencakup tiket yang belum ditukar, tiket yang sudah ditukar dengan gelang tetapi pesertanya belum masuk venue, dan tiket peserta yang sudah masuk melalui gate yang dibuka lebih awal. Check-in yang sah tetap tercatat dalam riwayat akses saat refund diproses.

Hitung refund satu kali per e-ticket sesuai harga tiket yang benar-benar dibayar setelah diskon. Biaya layanan yang ditagihkan terpisah tetap dikenakan. Gunakan rincian harga pada transaksi pembelian. Jika harga tiket setelah diskon Rp200.000 dan biaya layanan Rp10.000, total pembayaran adalah Rp210.000 dan refund untuk tiket itu Rp200.000.

**Refund otomatis saat pembatalan dikonfirmasi.** Setelah pembatalan oleh organizer sebelum acara dimulai terkonfirmasi dan Activity berstatus `CANCELLED`, KEMXTRI memulai refund untuk setiap e-ticket yang memenuhi syarat di atas. Pembeli tidak perlu mengajukan permintaan. Core mencatat refund per e-ticket, mengaitkannya ke pembayaran asal, dan memberi tahu pembeli tentang tiket yang tercakup, nominal, serta status pengembaliannya.

Jika pembatalan diproses ulang atau pekerjaan sempat terhenti, lanjutkan dari catatan per e-ticket. Periksa dan catat refund secara atomik per e-ticket, termasuk bila pengajuan sukarela diproses bersamaan. Rujuk kembali refund yang sudah disetujui, sedang diproses, atau berhasil untuk tiket tersebut agar harga tiket hanya dikembalikan sekali. Gunakan referensi refund yang sama ketika mengulang pengiriman ke penyedia. Pencatatan kewajiban dan pemberitahuan kepada pembeli tetap berjalan saat saldo organizer kurang. Dalam pendanaan bertahap, dahulukan e-ticket yang paling awal lunas sesuai §16.1. Kirim permintaan ke penyedia setelah seluruh nominal refund tiket tersebut teralokasi. Selama e-ticket menunggu alokasi penuh sesuai urutannya, tampilkan status *menunggu pendanaan*. Tampilkan *dana dikembalikan* setelah penyedia pembayaran mengonfirmasi keberhasilan.

**Acara dihentikan setelah Activity dimulai.** Jika kegiatan sudah dimulai lalu dihentikan sebelum program selesai dan tidak dilanjutkan, KEMXTRI meninjau kasus per Activity. Organizer menyampaikan kronologi serta bagian program yang sudah terlaksana dan yang batal. KEMXTRI menggunakan catatan waktu mulai aktual pada §11 dan laporan organizer untuk menetapkan refund sebesar 0–100% dari harga tiket yang benar-benar dibayar setelah diskon. Simpan laporan organizer dan alasan keputusan pada Activity. Sejak peninjauan dibuka, pencairan baru dari saldo Activity tersebut ditunda sesuai §16.1.

**Persentase refund menurut hak program.** Dalam satu peninjauan Activity, KEMXTRI membandingkan program yang dijanjikan pada tiket saat pembelian dengan bagian program yang terlaksana. Semua e-ticket dengan hak program yang sama mendapat persentase yang sama, termasuk bila harga atau diskonnya berbeda. Jika hak program berbeda, KEMXTRI dapat menetapkan persentase berbeda. Dalam keputusan Activity, catat bagian program yang mendasari persentase untuk setiap kelompok tiket.

Hitung nominal setiap e-ticket yang tercakup dengan mengalikan harga tiket setelah diskon dengan persentase yang berlaku untuk hak program tiket tersebut. Misalnya, keputusan 60% untuk tiket seharga Rp200.000 setelah diskon menghasilkan refund Rp120.000. KEMXTRI menyampaikan persentase, nominal, dan alasan keputusan kepada pembeli, termasuk bila nominalnya Rp0. Proses nominal positif melalui pembayaran asal dan periksa catatan refund e-ticket agar pengulangan keputusan hanya menghasilkan satu pengembalian.

Sebelum pembeli membayar, checkout menampilkan harga tiket setelah diskon, rincian biaya layanan jika ada, serta nominal refund sukarela jika disetujui. Cantumkan tenggat 48 jam untuk pengajuan sukarela dan ketentuan bahwa penukaran dengan gelang mengakhiri hak refund sukarela. Jelaskan bahwa jika organizer membatalkan Activity sebelum acara benar-benar dimulai, KEMXTRI memulai refund otomatis atas harga tiket setelah diskon untuk semua e-ticket lunas, termasuk tiket peserta yang sudah masuk venue. Biaya layanan tetap dikenakan. Tampilkan program yang termasuk dalam tiket yang dipilih dan simpan rinciannya pada item pesanan sebagaimana ditampilkan saat pembelian. Untuk penghentian permanen setelah acara dimulai, jelaskan bahwa persentase refund mempertimbangkan program yang dijanjikan pada tiket dan bagian yang terlaksana. Sebagai usulan implementasi, simpan versi kebijakan pada pesanan agar pembeli dan petugas dapat merujuk ketentuan saat pembelian. Untuk pembayaran ganda dan pendanaan refund atas pembatalan acara, lihat §16.1.

Sebelum pembelian e-ticket, checkout menampilkan satu tarif penggantian gelang hilang untuk Activity tersebut, termasuk jika tarifnya Rp0. Jelaskan bahwa tarif yang sama berlaku sebelum masuk dan saat peserta masih di dalam venue. Simpan nominal yang ditampilkan pada item pesanan sebagai acuan semua loket.

Pada checkout, tampilkan zona yang termasuk pada jenis tiket yang dipilih, periode aksesnya, serta jumlah kunjungan yang diizinkan atau keterangan *kunjungan berulang*. Simpan ketentuan ini pada item pesanan. E-ticket dan pemeriksaan di gate menggunakan hak zona yang dibeli (§13.5).

**Pembelian ulang setelah e-ticket dibatalkan.** Jika penjualan Activity masih dibuka, Ticket Holder boleh memesan lagi atas namanya sendiri setelah pembatalan tiket lama disetujui dan refund selesai, dengan syarat tiket lama belum pernah ditukar dan QR-nya sudah dicabut. Reservasi baru mengikuti kuota yang tersedia, pemeriksaan satu klaim aktif per pemegang, dan tenggat pembayaran yang sama. Jika dibayar, pesanan baru menghasilkan e-ticket dengan QR baru. Loket menolak QR lama sejak dicabut. Tiket lama beserta transaksi pembatalan dan refund tetap tercatat.

**Bukti identitas di loket.** Untuk penukaran e-ticket dan penggantian gelang, Ticket Holder dapat menunjukkan dokumen fisik asli atau identitas digital resmi. Pada kedua bentuk bukti, petugas mencocokkan nama lengkap, jenis identitas, serta NIK atau, untuk peserta tanpa NIK, nomor dan negara penerbit paspor dengan data pada tiket. Jika peserta hendak memakai paspor dengan nomor baru, selesaikan pembaruan paspor pada e-ticket sebelum penukaran atau penggantian gelang. Untuk bukti digital, petugas juga harus memeriksa keasliannya melalui layanan penerbit. Foto kartu atau tangkapan layar saja belum cukup. Jika layanan penerbit tidak tersedia, peserta dapat menunjukkan dokumen fisik asli yang sesuai atau kembali saat layanan dapat digunakan. Penukaran, persetujuan laporan kehilangan, dan penyerahan gelang pengganti memerlukan verifikasi identitas yang berhasil.

**Catatan pemeriksaan identitas di loket.** Catat referensi e-ticket, jenis bukti yang diperiksa, hasil pemeriksaan, petugas, dan waktu. Aturan ini berlaku untuk penukaran tiket, laporan kehilangan, penggantian gelang, dan pembaruan paspor, termasuk pemeriksaan yang gagal atau ditinjau supervisor. Dokumen fisik dan digital cukup diperlihatkan, termasuk paspor baru beserta paspor lama atau bukti resmi penerbit saat nomor paspor diperbarui. Loket mencatat hasil tanpa membuat atau menyimpan foto, hasil pindai, tangkapan layar, maupun salinan dokumen. Gunakan referensi e-ticket untuk menelusuri pemeriksaan tanpa menyalin nomor identitas lengkap ke catatan. Masa simpan catatan dan ketentuan penghapusan nomor identitas lengkap dari e-ticket tercantum di §19.

**Penukaran di loket.** Petugas yang ditugaskan di loket Activity tersebut memindai e-ticket dan memeriksa bukti identitas sesuai ketentuan di atas untuk semua jenis tiket. Sebelum mengonfirmasi penukaran, petugas mengingatkan Ticket Holder bahwa penyerahan gelang mengakhiri hak refund sukarela. Sebelum menyerahkan gelang, Core memeriksa masa berlaku tiket, status penahanan refund, gelang QR aktif dari Activity yang sama, serta riwayat ikatan dan penukaran. Penahanan dan penukaran memeriksa serta mengubah status tiket secara atomik agar satu tiket yang sedang ditahan tidak dapat ditukar di loket lain. Satu transaksi mencatat petugas, loket dan waktu, menandai e-ticket sudah ditukar, serta menautkan **satu gelang** kepada tiket dan hak peserta yang sama. Pengulangan request mengembalikan hasil semula. Dua loket yang mencoba menukar tiket yang sama secara bersamaan hanya dapat menghasilkan satu penukaran. Penukaran di loket dan check-in di gate adalah dua tindakan terpisah.

**Gelang rusak yang dibawa kembali sebelum masuk venue.** Setelah penukaran e-ticket, Ticket Holder membawa gelang rusak dan bukti identitas ke loket. Petugas mencocokkan identitas sesuai ketentuan loket, memeriksa bahwa gelang tersebut tertaut ke e-ticket peserta pada Activity yang sama, serta memastikan hak masuk masih berlaku dan belum terpakai. Petugas mencatat kerusakan dan mengajukan penggantian. Hanya Supervisor Activity yang ditugaskan pada Activity itu dapat menyetujui pengajuan tersebut. Petugas menunggu persetujuan sebelum menautkan atau menyerahkan gelang pengganti.

**Blokir sementara QR gelang rusak sebelum masuk venue.** Setelah verifikasi di loket berhasil, Core mencatat pengajuan dan memblokir QR gelang lama dalam satu transaksi. Blokir terikat pada laporan dan gelang tersebut. Selama menunggu keputusan Supervisor Activity, semua gate pada Activity itu menolak QR lama. Hak masuk tetap belum terpakai dan e-ticket tetap berstatus sudah ditukar. Jika pengajuan disetujui, QR lama tetap diblokir sampai gelang diganti, termasuk ketika loket sedang menunggu stok. Pencabutan permanen terjadi saat penggantian.

Jika supervisor menolak pengajuan, Core mencatat penolakan. Core hanya melepas blokir laporan ini jika gelang masih sah dan tertaut pada e-ticket yang sama serta hak masuk masih berlaku dan belum terpakai. Pelepasan berlaku khusus untuk laporan tersebut. Gate tetap menolak QR jika ada blokir lain atau pencabutan.

Setelah pengajuan disetujui dan stok pengganti tersedia, petugas loket berizin menarik gelang rusak. Sebelum menyerahkan pengganti, Core memeriksa kembali persetujuan untuk laporan tersebut, ikatan gelang lama, dan hak masuk yang masih berlaku serta belum terpakai. Dalam satu transaksi, Core mencabut QR lama secara permanen, mengakhiri ikatan lama, menautkan satu gelang aktif yang belum terikat dari Activity yang sama ke e-ticket semula, dan menandai laporan selesai. Catat alasan, identitas petugas dan supervisor, waktu persetujuan, referensi kedua gelang, loket, dan waktu penyerahan. Permintaan berulang atau bersamaan untuk laporan yang sama menghasilkan satu pengganti.

**Biaya penggantian gelang rusak di loket.** Sebelum masuk venue, Ticket Holder berhak menerima gelang pengganti dengan biaya Rp0 setiap kali Supervisor Activity menyetujui penggantian dan peserta menyerahkan gelang rusak yang tertaut ke e-ticket miliknya. Petugas menyelesaikan penggantian tanpa membuat tagihan atau meminta pembayaran dari peserta.

**Gelang rusak yang diserahkan setelah check-in.** Jika gelang rusak saat dipakai peserta yang masih berada di dalam venue, petugas loket memeriksa identitas peserta, ikatan gelang pada e-ticket, dan catatan check-in untuk Activity yang sama. Setelah Supervisor Activity menyetujui penggantian dan peserta menyerahkan gelang rusak, organizer menanggung biaya gelang pengganti. Biaya bagi peserta adalah Rp0.

Saat pengganti siap diserahkan, Core memeriksa kembali persetujuan, ikatan gelang, dan check-in tersebut. Dalam satu transaksi, Core mencabut QR lama, mengakhiri ikatannya, menautkan satu gelang aktif yang belum terikat dari Activity yang sama ke e-ticket semula, dan menandai laporan selesai. Catat petugas, supervisor, referensi kedua gelang, dan waktu penggantian. Pengulangan laporan memakai hasil yang sama. Hak masuk venue tetap terpakai. Gelang pengganti hanya dapat digunakan untuk hak zona dan manfaat yang masih tersisa pada e-ticket itu.

**Gelang hilang setelah penukaran, sebelum masuk venue.** Ticket Holder melapor ke petugas loket yang berwenang untuk Activity tersebut. Petugas mencocokkan identitas seperti pada penukaran awal. Core memeriksa bahwa gelang yang dilaporkan hilang masih tertaut ke e-ticket peserta dan hak masuknya belum terpakai. Jika gelang pengganti tersedia secara fisik, QR-nya aktif untuk Activity yang sama dan belum terikat, Core mencabut QR lama secara permanen, mengakhiri ikatan lama, dan menautkan gelang pengganti ke e-ticket yang sama dalam satu transaksi. Simpan referensi kedua gelang, petugas, loket, waktu, dan alasan. Pengulangan permintaan merujuk pada laporan yang sama.

**Tarif penggantian gelang hilang per Activity.** Organizer menetapkan satu tarif tetap untuk setiap penggantian gelang yang hilang setelah penukaran e-ticket. Tarif boleh Rp0 dan berlaku sama untuk kehilangan sebelum masuk maupun saat peserta masih di dalam venue setelah check-in. Semua loket Activity menggunakan nominal yang ditampilkan saat pembelian e-ticket. Catat biaya pada laporan kehilangan agar satu penggantian hanya dikenai tarif satu kali, termasuk saat laporan yang sama dilanjutkan di loket lain. Jika tarifnya Rp0, petugas memproses penggantian tanpa meminta pembayaran.

**Stok kosong saat kehilangan dilaporkan sebelum masuk.** Setelah identitas, ikatan gelang, dan hak masuk terverifikasi, Core segera mencabut QR lama secara permanen, mengakhiri ikatannya, dan mencatat laporan dengan status *menunggu gelang pengganti* dalam satu transaksi. Gate menolak QR lama sejak pencabutan. QR tersebut tetap dicabut meski gelang ditemukan kembali. Selama menunggu, e-ticket tetap berstatus *sudah ditukar*, hak masuknya masih tersedia, dan peserta belum memiliki gelang yang dapat dipakai di gate. Loket mencatat tarif pada laporan tanpa menagih atau menerima pembayaran selama stok kosong. Jika stok habis sampai hak masuk berakhir, peserta tidak dikenai biaya penggantian.

**Pembayaran saat gelang siap diserahkan.** Saat stok tersedia, petugas membuka laporan yang masih menunggu, memeriksa kembali bukti identitas Ticket Holder sesuai ketentuan loket, dan memastikan hak masuknya masih berlaku serta belum terpakai. Petugas menyiapkan satu gelang aktif yang tersedia secara fisik dan belum terikat dari Activity yang sama untuk laporan tersebut. Jika tarif di atas Rp0, peserta baru membayar ketika gelang itu siap diserahkan kepadanya. Jika pembayaran laporan tersebut telah terkonfirmasi, pengulangan penyerahan menggunakan pembayaran yang sama.

Dalam satu transaksi, Core memeriksa kembali hak masuk, alokasi gelang, dan konfirmasi pembayaran bila tarif di atas Rp0. Core kemudian menautkan gelang pengganti ke e-ticket semula dan menandai laporan selesai. Riwayat mencatat gelang pengganti, petugas, loket, waktu penyerahan, dan pembayaran pada laporan jika tarif di atas Rp0. Permintaan berulang atau bersamaan untuk laporan yang sama hanya menghasilkan satu gelang pengganti dan tetap menggunakan hak masuk semula.

**Gelang hilang ketika peserta masih di dalam venue.** Ticket Holder yang sudah masuk boleh memperoleh satu gelang pengganti untuk memakai hak yang masih berlaku pada e-ticket semula. Petugas memverifikasi identitas sesuai ketentuan loket, ikatan gelang lama ke tiket, dan riwayat check-in yang sah pada Activity tersebut. Setelah verifikasi berhasil, Core mencatat laporan, mencabut QR lama secara permanen, dan mengakhiri ikatannya dalam satu transaksi. Saat pengganti siap diserahkan, Core memeriksa kembali catatan check-in, menautkan satu gelang aktif yang belum terikat dari Activity yang sama ke e-ticket semula, dan menandai laporan selesai dalam satu transaksi. Catat tarif kehilangan yang tertera pada item pesanan, petugas, check-in, kedua gelang, dan waktu penyerahan pada laporan. Pengulangan laporan yang sama merujuk pada satu pengganti.

Hak masuk venue sudah terpakai. Jika gelang pengganti dipindai di pintu masuk venue, gate menolaknya dengan alasan “sudah masuk”. Gate zona hanya mengizinkan akses yang masih berlaku untuk peserta itu. Pada fase benefit, gelang pengganti hanya dapat digunakan untuk sisa manfaat setelah memperhitungkan pemakaian sebelumnya.

**Loket dengan stok gelang terbatas.** Loket boleh dibuka ketika stok siap tukar lebih kecil daripada jumlah e-ticket sah yang belum ditukar. Hitung hanya gelang QR yang tersedia secara fisik untuk Activity tersebut, aktif setelah penerimaan lengkap pesanan, dan belum terikat ke tiket. Petugas melayani penukaran sesuai stok itu. Jika stok habis sebelum penukaran awal selesai dan peserta belum menerima gelang pertamanya, e-ticket peserta tetap berstatus belum ditukar dan dapat digunakan saat gelang tambahan tersedia, selama tiket masih berlaku. Pada layar loket, tampilkan jumlah tiket yang belum ditukar, stok siap tukar, dan selisihnya untuk membantu organizer menyiapkan kiriman tambahan.

### 13.3 Point of Sale

Baseline flow: staff login -> activity/outlet/terminal assignment -> open cashier session -> select product/quantity -> server-side price/discount calculation -> payment -> record sale -> receipt -> close session and reconciliation. POS menyimpan sale dan line-item snapshots, payment references serta audit. Cash dan metode non-Xendit hanya ditambahkan jika kebijakan mendukung. Refund memiliki izin dan state terpisah. Inventory POS dan cash drawer accounting perlu definisi sebelum implementasi. QR wristband dapat digunakan untuk benefit lookup; tidak berarti cashless wallet.

### 13.4 Redemption

Organizer menyiapkan benefit/voucher dan redemption point, validity, eligibility serta limits. Team memindai credential, backend memeriksa scope/status, kemudian melakukan consume dalam satu transaksi atomik. Store request ID dan immutable usage record. Duplicate/retry dengan key yang sama mengembalikan hasil konsisten. Reversal memerlukan permission, reason dan audit, bukan menghapus penggunaan historis. Pemindaian gelang pengganti merujuk ke sisa benefit dan riwayat pemakaian pada e-ticket yang sama.

### 13.5 Gate Access

**Satu kali masuk ke venue.** Pada rilis pertama, setiap tiket memberikan satu hak masuk ke venue pada Activity yang bersangkutan. Aturan berlaku untuk semua jenis tiket, termasuk Reguler dan VIP. Semua gate yang berfungsi sebagai pintu masuk venue memeriksa hak yang sama. Check-in yang tercatat memakai hak masuk tersebut, termasuk ketika peserta kemudian mengganti gelang sesuai §13.2. Pengunjung yang telah melewati gate lalu keluar akan ditolak bila mencoba masuk lagi, termasuk setelah check-out atau melalui pintu masuk venue lain. Akses ke zona di dalam venue mengikuti hak zona masing-masing.

**Kunjungan ke zona internal.** Sebelum tiket dijual, organizer mengatur akses untuk setiap pasangan jenis tiket dan zona pada Activity. Secara default, peserta yang sudah check-in boleh kembali ke zona yang termasuk pada tiketnya sepanjang periode akses berlaku. Organizer dapat menetapkan batas kunjungan per e-ticket untuk zona tertentu. Contohnya, tiket VIP dapat mengizinkan kunjungan berulang ke lounge dan satu kunjungan ke sesi khusus.

Gate zona memeriksa check-in venue yang sah dan membaca hak pada e-ticket melalui gelang aktif yang tertaut. Pemeriksaan berlaku di semua pintu menuju zona yang sama. Untuk zona dengan batas kunjungan, Core mengecek sisa hak, mencatat keputusan, dan menghitung satu kunjungan masuk yang berhasil dalam satu transaksi. Pemindaian yang ditolak tidak menghabiskan kunjungan. Pengulangan permintaan dengan ID operasi yang sama merujuk pada hasil semula. Pergantian gelang mempertahankan riwayat dan sisa kunjungan pada e-ticket. Keluar dari zona menuju area umum tidak memulihkan jatah zona ataupun hak masuk venue.

Organizer mengatur gate, zona, jadwal check-in/check-out, serta assignment petugas. Pada rilis pertama, petugas gate memindai **gelang QR**. Core memeriksa organizer, Activity, ikatan ke tiket yang telah ditukar, status credential dan batch, izin petugas, validitas waktu/zona, blokir sementara, pencabutan, dan batas penggunaan. QR e-ticket yang ditunjukkan di gate diarahkan ke loket penukaran. Gelang aktif tanpa tiket dan hak yang sesuai mendapat keputusan ditolak.

Simpan keputusan akses, kode alasan dan scan log. Konsumsi hak masuk harus atomik di seluruh pintu masuk venue untuk Activity yang sama. Jika dua gate memindai gelang yang sama secara serentak, hanya satu check-in dapat berhasil. Pengulangan request dengan operation ID yang sama mengembalikan hasil semula dan mencatat satu check-in. Untuk scan baru di pintu masuk venue setelah hak masuk itu terpakai, aplikasi petugas gate menampilkan alasan “sudah masuk”. Core membaca status otoritatif pada scan berikutnya sesudah pemblokiran, pelepasan blokir, pencabutan, atau pembatalan. Uji waktu respons gate bersama alur penukaran pada beban puncak pilot yang ditetapkan di §20.

**Koreksi check-in sebelum pengunjung masuk.** Jika check-in tercatat berhasil tetapi pengunjung belum melewati gate, petugas pemindai melaporkan kejadian kepada supervisor gate. Hanya supervisor yang ditugaskan pada gate dan Activity tersebut boleh memulihkan hak masuk setelah memastikan pengunjung memang belum masuk dan mencatat alasannya. Simpan koreksi yang merujuk pada check-in awal, beserta identitas supervisor, gate, waktu, dan alasan. Riwayat scan awal tetap tersedia untuk audit.

Core mencatat koreksi dan memulihkan tepat satu hak masuk dalam satu transaksi. Permintaan berulang atau bersamaan untuk check-in yang sama mengembalikan hasil koreksi yang sudah tercatat. Pemindaian berikutnya tetap memeriksa status tiket, gelang, dan hak masuk. Koreksi ini berlaku untuk kesalahan pencatatan sebelum peserta masuk. Pengunjung yang telah masuk lalu keluar tetap mengikuti aturan sekali masuk.

## 14. Data architecture

### 14.1 Database ownership

Satu PostgreSQL database pada awal development dengan schema per domain. Setiap module bertanggung jawab atas migration, query dan invariant tabelnya. Cross-module read/write melalui application interface atau read model; cross-schema FK hanya untuk stable relationship yang disepakati, bukan jalur arbitrary cross-module mutation.

| Schema | Illustrative tables |
| --- | --- |
| `identity` | `users`, `user_credentials`, `user_oauth_accounts`, `user_sessions` |
| `organizers` | `organizers`, `personal_profiles`, `organization_profiles`, `memberships`, `roles`, `permissions`, `role_permissions`, `membership_roles`, `addresses`, `bank_accounts`, `verification_requests`, `verification_documents`, `assignments` |
| `activities` | `activities`, `venues`, `schedules`, `media` |
| `catalog` | `products`, `product_variants`, `product_features`, `price_rules`, `print_templates`, `print_template_revisions` |
| `commerce` | `carts`, `cart_items`, `orders`, `order_items`, `invoices` |
| `wristbands` | `designs`, `design_revisions`, `artwork_approvals`, `uid_capacity_reservations`, `batches`, `units`, `production_jobs`, `reprint_records`, `activation_challenges`, `receipt_confirmations` |
| `ticketing` | `ticket_types`, `reservations`, `ticket_holders`, `activity_holder_claims`, `tickets`, `counter_exchanges` |
| `pos` | `outlets`, `terminals`, `cashier_sessions`, `sales`, `sale_items` |
| `redemption` | `campaigns`, `vouchers`, `entitlements`, `redemption_logs` |
| `access` | `credentials`, `ticket_wristband_bindings`, `access_grants`, `gates`, `policies`, `scan_logs` |
| `payments` | `payments`, `payment_attempts`, `refunds`, `activity_balance_entries`, `payout_requests`, `settlements`, `provider_events` |
| `fulfillment` | `shipping_quotes`, `shipments`, `shipment_items`, `tracking_events` |
| `notifications` | `templates`, `deliveries` |
| `reporting` | Derived read models and export jobs as needed |
| `audit` | `audit_logs` |
| `system` | `outbox_events`, `inbox_events`, `jobs`, `idempotency_keys` |

Table list bersifat conceptual, bukan DDL final. Tenant-owned table memiliki `organizer_id` secara langsung atau relasi tenant yang tidak ambigu; gunakan composite keys/constraints bila diperlukan untuk mencegah hubungan lintas tenant. Global identity dan public catalog dapat berbeda scope. Jangan hanya mengandalkan ID yang sulit ditebak.

Dalam usulan model data, satu klaim aktif bersifat unik per Activity dan identitas acuan. Untuk peserta pemegang NIK, kunci pencocokan memakai jenis `NIK` dan nilainya. Untuk peserta tanpa NIK, kunci memakai jenis `PASPOR`, negara penerbit, dan nomor paspor. Gunakan referensi internal dan kunci pencocokan terlindungi, dengan akses terbatas terhadap nomor asli selama masih diperlukan. Penghapusan nilai lengkap pada data operasional e-ticket mengikuti §19. Akun pembeli disimpan terpisah dari klaim pemegang. Pencocokan untuk dua pesanan dari akun berbeda menggunakan acuan yang sama sepanjang reservasi, penerbitan e-ticket dan penukaran gelang. Basis data menguji keunikan acuan yang tercatat. Setelah bukti pembaruan paspor diperiksa sesuai §13.2, periksa keunikan acuan baru dan tautkan ke klaim tiket yang sama dalam satu transaksi. Selama klaim aktif, pasangan negara penerbit dan nomor paspor lama maupun baru merujuk ke klaim yang sama untuk pemeriksaan duplikasi. Simpan referensi terlindungi untuk kedua acuan beserta alasan, petugas, dan waktu perubahan. Pencocokan di loket menggunakan acuan terbaru. Ketidaksesuaian lain mengikuti prosedur O-11.

Terapkan keunikan pada klaim yang aktif. Riwayat tiket batal tetap tersimpan ketika pemegang berhak membeli lagi. Finalisasi pembatalan memeriksa status penukaran secara atomik dan melepaskan klaim tiket terkait sesuai syarat pembelian ulang pada §13.2. Retry notifikasi pembatalan atau refund hanya boleh memengaruhi transaksi asal. Klaim yang sudah diperoleh pesanan baru harus tetap utuh.

Untuk setiap tiket, izinkan hanya satu penukaran awal dan paling banyak satu ikatan gelang aktif pada satu waktu. Satu gelang hanya dapat terikat aktif ke satu tiket. Simpan riwayat ikatan yang telah berakhir. Periksa status ikatan dan hak masuk secara atomik saat memasang atau melepas blokir laporan kerusakan, mencabut QR yang hilang, mengganti gelang di loket, atau mencatat check-in di gate. Setiap laporan kehilangan atau kerusakan di loket hanya dapat diselesaikan dengan satu gelang pengganti. Untuk gelang rusak yang diserahkan di loket, tautkan penggantian ke persetujuan Supervisor Activity pada laporan dan Activity yang sama. Untuk penggantian di dalam venue, tautkan juga catatan check-in yang sudah memakai hak masuk. Pertahankan constraint unik untuk identitas transaksi provider, permintaan refund penuh untuk transaksi surplus atau pembayaran tiket yang dikembalikan karena kuota atau identitas tidak dapat dialokasikan sesuai §13.2, serta setiap operasi pencairan. Perubahan klaim, kuota dan status tiket harus konsisten saat dipanggil bersamaan. Pembetulan identitas menguji keunikan lagi dan mempertahankan riwayat terproteksi.

### 14.2 Conventions

| Concept | Convention |
| --- | --- |
| Internal ID | UUID (UUIDv7 recommended if validated) |
| Foreign key | `<entity>_id` |
| Money | Integer minor units + currency code, never floating point |
| Timestamp | Simpan waktu kejadian dalam UTC (`TIMESTAMPTZ`). Tampilkan jadwal dan tenggat tiket dalam zona Activity. Tenggat peninjauan organizer serta setoran memakai kalender dan zona waktu proses masing-masing (§10.2 dan §16.1). |
| SQL naming | `snake_case` |
| Tenant and activity | `organizer_id`, `activity_id` where scoped |
| Design configuration | Versioned JSONB plus immutable asset references |
| Public references | Separate from internal primary key when needed |
| Concurrency | Unique constraints, row locks, atomic conditional updates, versioning as appropriate |
| Historical financial data | Immutable facts and compensating events, not arbitrary overwrite |

Untuk IDR, sepakati representasi integer dan mapping provider secara eksplisit; jangan mengasumsikan semua provider menggunakan unit yang sama. Gunakan decimal/integer conversion yang diuji. Gunakan migration terpusat di `services/core/migrations`, urutan unik dan module ownership documented. Contoh `202612040001_identity_init.sql` (illustrative). Production migration menggunakan expand/contract bila diperlukan, terpisah dari startup replica, dan diuji restore/rollback strategy.

### 14.3 Data isolation and read models

Row-Level Security opsional sebagai defense-in-depth setelah diuji dengan pooled connections, transaction-local tenant context, non-bypass runtime role dan explicit admin path. Application authorization tetap wajib. Data sensitif di-encrypt, mask dan aksesnya dibatasi; jangan mereplikasi identitas penuh ke reporting. Reporting membaca projections atau approved read interfaces, dan dapat bersifat eventually consistent. Payment/order/scan decisions menggunakan authoritative state.

## 15. API and integration contracts

### 15.1 HTTP conventions

Proposed base: `https://api.kemxtri.com/v1`. Web dapat menggunakan `/api/v1` proxy pada origin masing-masing. Native menggunakan configured HTTPS base URL. Resource ownership wajib diperiksa walaupun route tidak menyertakan `organizer_id`.

| Method | Proposed route (under `/v1`) | Owner / workflow |
| --- | --- | --- |
| POST | `/auth/register` | Identity, pendaftaran akun dasar |
| POST | `/auth/login` | Identity |
| POST | `/auth/logout` | Identity |
| GET | `/me` | Identity |
| GET / POST | `/organizers` | Organizers |
| POST | `/organizers/{id}/submit-verification` | Organizers |
| GET | `/organizers/{id}/verification` | Organizers |
| POST | `/organizers/{id}/verifications/{application_id}/appeal` | Organizers, banding pemilik atas pengajuan yang ditolak |
| GET / POST | `/organizers/{id}/activities` | Activities |
| GET | `/catalog/wristbands` | Catalog |
| POST | `/wristband-designs` | Wristbands |
| POST | `/carts/{id}/items` | Commerce |
| POST | `/checkouts` | Checkout workflow |
| GET | `/orders/{id}` | Commerce |
| POST | `/orders/{id}/payments` | Payments / workflow |
| GET | `/orders/{id}/shipments` | Fulfillment |
| POST | `/orders/{id}/receipt-challenges` | Kirim kode penerimaan pesanan lengkap ke email terverifikasi petugas yang ditunjuk |
| POST | `/orders/{id}/receipt-confirmations` | Konfirmasi oleh penerima yang ditunjuk dengan kode dan aktivasi atomik batch yang layak dari seluruh item yang tetap dipesan |
| GET | `/marketplace/activities` | Public activity read model |
| POST | `/ticketing/reservations` | Reservasi kuota dan Ticket Holder per Activity |
| POST | `/ticketing/exchanges` | Workflow loket, pencocokan identitas dan pengikatan gelang |
| POST | `/activities/{id}/payout-requests` | Payments, pencairan berizin dan MFA dengan pemeriksaan saldo serta status peninjauan refund per Activity |
| POST | `/pos/sessions` | POS |
| POST | `/pos/sales` | POS |
| POST | `/redemptions` | Redemption |
| POST | `/access/scans` | Access |

Admin namespace examples: `/v1/admin/organizers`, `/v1/admin/verifications`, `/v1/admin/orders`, `/v1/admin/production`, `/v1/admin/shipments`, `/v1/admin/payments`, `/v1/admin/audit-logs`. Prefix `/admin` tidak menggantikan authorization. Standard OAuth/OIDC endpoints dan provider-specific callbacks akan didefinisikan sesuai implementasi yang dipilih; tabel ini bukan exhaustive route list.

### 15.2 Contract management

- Backend Rust code-first OpenAPI sebagai source of truth untuk REST. Simpan generated snapshot pada `contracts/openapi/core.v1.json` dan hasil TypeScript generator pada `packages/sdk/api-client/src/generated/`.
- CI memeriksa generated output drift serta breaking changes. Jangan edit generated code secara manual.
- Event schema disimpan/versioned pada `contracts/events/` bila dipakai lintas module/consumer.
- Gunakan stable machine-readable error code, request/trace ID, pagination cursor, UTC timestamps dan versioning.
- Validasi request di transport, invariant di domain; jangan expose raw SQL/provider error.

Contoh error response (proposed `application/problem+json`):

```json
{
  "type": "https://kemxtri.com/problems/sequence-range-exceeded",
  "title": "Sequential number range exceeded",
  "status": 422,
  "code": "SEQUENCE_RANGE_EXCEEDED",
  "detail": "The requested quantity exceeds the configured numbering range.",
  "request_id": "req_example"
}
```

Untuk checkout, pembayaran, penerbitan tiket, penukaran gelang, konfirmasi penerimaan, refund dan pencairan, gunakan identitas operasi stabil seperti `Idempotency-Key` atau kunci bisnis yang setara. Sales, redemption, dan retry scan mengikuti prinsip yang sama. Kaitkan key ke actor/tenant/operation, fingerprint dan outcome. Tolak pemakaian key yang sama untuk payload berbeda. Masa simpan mencakup jangka waktu retry yang disepakati. Lindungi verifier serta data identitas pada payload dan catatan hasil. Dua transaksi provider berbeda untuk order yang sama tetap dicatat sebagai dua penerimaan (§16.1).

## 16. External integrations

```text
services/core/modules/payments/src/
├── application/ports/payment_gateway.rs
└── infrastructure/gateways/xendit/

services/core/modules/fulfillment/src/
├── application/ports/shipping_provider.rs
└── infrastructure/providers/biteship/

services/core/modules/notifications/src/
├── application/ports/email_provider.rs
└── infrastructure/providers/resend/
```

### 16.1 Xendit

Backend membuat permintaan bayar dengan nominal dan mata uang dari snapshot order. Verifikasi autentikasi webhook, referensi merchant/order, referensi transaksi provider, nominal, mata uang, dan status. Gunakan idempotensi yang didukung produk provider, simpan hasil penerimaan secara durable, serta rekonsiliasi hasil yang belum pasti. Bukti pembayaran berasal dari konfirmasi provider yang valid.

**Pembayaran ganda.** Pengiriman ulang webhook untuk transaksi yang sama mengembalikan hasil semula. Bila dua transaksi provider yang benar-benar berbeda sama-sama terverifikasi untuk order, nominal, dan mata uang yang sama, catat keduanya. Hanya satu pembayaran dapat memicu pemenuhan order. Untuk pesanan tiket, Core memeriksa alokasi sesuai §13.2. Untuk pesanan gelang, Core menggunakan waktu pembayaran berhasil pada penyedia saat menerapkan §12.2. Jika pembayaran gelang ber-QR yang tepat waktu baru terkonfirmasi setelah cadangan UID dilepas, Core mempertahankan harga dan ongkir tagihan asal saat memeriksa kembali kapasitas. Untuk pembayaran setelah tenggat, Core memeriksa juga perubahan harga dan ongkir. Untuk pesanan yang dilanjutkan dengan total lebih rendah, tautkan satu refund atas penyesuaian harga ke transaksi yang melunasi pesanan. Catat selisih tiap item dan selisih ongkir sebagai komponennya. Tandai transaksi lain sebagai kelebihan bayar dan **ajukan refund otomatis** atas kelebihan tersebut. Simpan key refund per transaksi surplus serta status permintaan sampai hasil provider terkonfirmasi. Perbedaan data atau hasil yang belum pasti masuk pemeriksaan tim keuangan. Kasus ini berbeda dari dua pesanan berbeda yang memperebutkan satu tempat pada §13.2.

**Hasil penjualan dan pencairan organizer.** Organizer tercantum sebagai penjual tiket. Hitung dan rekonsiliasi bagian organizer per Activity. Sebelum acara selesai, pencairan **maksimal 30% secara kumulatif per Activity** dari hasil penjualan yang sudah tersedia dan menjadi bagian organizer. Pisahkan transaksi surplus serta dana yang sudah dialokasikan untuk pengembalian. Dasar 30% adalah total kumulatif bagian organizer yang telah tersedia setelah penyesuaian, sebelum pengurangan pencairan terdahulu. Sisa plafon adalah 30% dari dasar itu dikurangi pencairan yang sudah berhasil dan jumlah yang sedang diproses, dengan batas bawah nol. Otorisasi permintaan terhadap plafon serta saldo aktual secara atomik agar dua permintaan tidak memakai dana yang sama. Sebagai contoh, bagian tersedia Rp10 juta memberikan plafon Rp3 juta. Setelah Rp2 juta dicairkan, sisa batas sebelum acara adalah Rp1 juta bila dasar perhitungannya tetap.

Untuk Activity yang berjalan normal, plafon kumulatif 30% berlaku sampai petugas organizer mengonfirmasi *Acara selesai* sesuai §11, termasuk jika jam akhir terjadwal sudah lewat. Setelah konfirmasi, organizer dapat mengajukan pencairan sisa saldo yang memenuhi syarat berdasarkan hasil rekonsiliasi, dengan memperhitungkan dana refund serta pencairan yang sudah berhasil atau sedang diproses. Saat pembatalan sebelum kegiatan dimulai terkonfirmasi, catat kewajiban refund per e-ticket yang memenuhi syarat sesuai §13.2, termasuk yang masih menunggu pendanaan.

**Pencairan selama peninjauan refund.** Saat KEMXTRI membuka peninjauan atas Activity yang dihentikan permanen setelah dimulai, Core menunda pencairan baru dari saldo Activity itu. Core memeriksa status peninjauan bersama dengan plafon dan saldo saat mengotorisasi permintaan pencairan. Untuk Activity lain milik organizer yang sama, gunakan status peninjauan dan saldo Activity tersebut.

Setelah KEMXTRI menetapkan keputusan, jumlahkan refund yang masih harus dibayar per e-ticket sesuai hak program pada §13.2. Perhitungkan dana yang sudah disisihkan untuk kewajiban yang sama. Dalam satu transaksi, sisihkan dana tambahan yang diperlukan dari saldo yang tersedia, lalu akhiri penundaan. Organizer dapat mencairkan sisa saldo yang memenuhi syarat. Bila kewajiban refund melebihi dana yang tersedia, saldo yang dapat dicairkan adalah Rp0. Pemrosesan ulang keputusan merujuk ke alokasi refund yang sudah tercatat.

Jika acara dibatalkan dan saldo kurang untuk refund yang telah disetujui, **organizer menyetor selisihnya**. Misalnya, kewajiban refund Rp10 juta dengan saldo tersedia Rp7 juta memerlukan setoran Rp3 juta dari organizer. Catat saldo, setoran, pengajuan refund, serta hasilnya agar tim keuangan dapat menelusuri penyelesaian setiap pesanan. Aturan MFA pada §9.2 berlaku untuk perubahan rekening tujuan dan pengajuan pencairan.

**Tenggat setoran kekurangan dana refund.** Organizer wajib menyetor seluruh kekurangan paling lambat **satu hari kerja** sejak KEMXTRI mengirim pemberitahuan yang memuat Activity, nominal kekurangan, dan tenggat setoran. Hitung jatuh tempo pada jam yang sama di hari kerja berikutnya menurut kalender dan zona waktu yang digunakan. Catat waktu pengiriman pertama yang berhasil beserta tenggatnya. Pemberitahuan ulang untuk kekurangan yang sama merujuk ke tenggat awal.

**Ketepatan waktu setoran.** Gunakan waktu transfer berhasil yang diverifikasi penyedia pembayaran. Organizer memenuhi tenggat jika jumlah setoran yang berhasil pada atau sebelum tenggat menutup seluruh kekurangan yang diberitahukan. Kaitkan setiap setoran dengan Activity dan kewajiban terkait. Simpan referensi transaksi, nominal, waktu transfer berhasil, dan waktu dana tersedia pada saldo Activity. Jika konfirmasi tiba belakangan, gunakan waktu transfer terverifikasi untuk menilai ketepatan setoran.

**Tindak lanjut setoran yang lewat tenggat.** Setelah tenggat lewat, jika rekonsiliasi memastikan masih ada kekurangan yang belum disetor, KEMXTRI segera memberi tahu organizer jumlah yang masih terutang dan meneruskan kasus ke tim keuangan KEMXTRI. Hitung sisa kewajiban dari nominal yang diberitahukan dikurangi setoran berhasil yang sudah diverifikasi untuk kewajiban tersebut hingga saat rekonsiliasi, termasuk setoran yang dananya masih menunggu masuk ke saldo Activity. Catat Activity, tenggat, setoran terverifikasi, dan sisa yang perlu ditindaklanjuti. Pemrosesan ulang hasil yang sama merujuk ke kasus dan pemberitahuan semula. Setoran berikutnya memperbarui sisa pada kasus tersebut.

**Pengiriman refund bertahap per e-ticket.** Bila saldo Activity baru cukup untuk sebagian refund yang sudah disetujui, KEMXTRI mendanai e-ticket dari urutan terdepan dan mengirim permintaan ke penyedia untuk setiap e-ticket yang sudah terdanai penuh. Untuk setiap tiket, Core mengalokasikan seluruh nominal refund yang disetujui dari dana refund Activity dan mencatat pekerjaan pengiriman dalam satu transaksi. E-ticket yang belum mendapat alokasi penuh berstatus *menunggu pendanaan*.

**Urutan pendanaan refund.** Dalam setiap Activity, dahulukan e-ticket yang paling awal lunas di antara tiket dengan refund yang telah disetujui dan masih menunggu pendanaan. Acuannya adalah waktu pelunasan pada transaksi pembayaran asal yang dikonfirmasi penyedia. E-ticket yang dilunasi dalam satu transaksi memakai waktu pelunasan yang sama. Core memeriksa tiket terdepan dan saldo Activity dalam transaksi yang mengalokasikan dana.

Jika waktu pelunasan identik, dahulukan e-ticket dengan nomor urut penerbitan terkecil di Activity tersebut (§13.2). Aturan ini berlaku untuk e-ticket dari satu pembayaran maupun dari pembayaran berbeda yang tercatat lunas pada waktu yang sama. Misalnya, tiket bernomor urut 41 dan 42 berhak atas refund masing-masing Rp500.000 dan Rp200.000. Dengan saldo Rp300.000, keduanya menunggu sampai saldo cukup untuk mendanai tiket 41. Pemrosesan ulang menggunakan nomor urut yang sudah tersimpan.

**Saldo belum cukup untuk tiket terdepan.** Simpan sisa dana refund pada Activity untuk tiket terdepan sampai seluruh nominal refund tiket itu tersedia. Selama menunggu setoran, tiket tersebut dan tiket di belakangnya berstatus *menunggu pendanaan*, termasuk tiket bernominal lebih kecil yang sebenarnya dapat dibayar dari sisa saldo itu.

Gunakan setoran organizer untuk mendanai refund sejak dananya tersedia di saldo Activity. Begitu dana mencukupi, alokasikan seluruh nominal refund tiket terdepan dan gunakan saldo yang tersisa untuk tiket berikutnya sesuai urutan. Cocokkan setoran dengan referensi transaksi asal sehingga satu setoran menambah saldo satu kali. Saat pengiriman diulang atau hasilnya masih belum pasti, gunakan referensi refund yang sama untuk menelusuri hasilnya. Pembeli melihat status *dana dikembalikan* setelah penyedia mengonfirmasi keberhasilan untuk tiketnya.

Sebelum menerima transaksi riil marketplace, tim perlu memvalidasi kontrak dan produk provider yang mendukung model penjual, aliran dana, biaya, waktu ketersediaan dana, refund otomatis dan pencairan bertahap. Rincian sub-account, split, settlement, kanal yang didukung, penanganan sengketa dan pembulatan masih tercatat pada O-10/O-16.

Catat hasil uji per kanal dan lingkup pesanan sebelum menawarkannya di checkout (§13.2). Untuk pesanan rombongan, verifikasi bahwa refund dari beberapa e-ticket pada pembayaran yang sama dapat berhasil pada waktu berbeda. Cocokkan tiap nominal dan status ke e-ticket serta transaksi asal, termasuk ketika permintaan dikirim ulang.

### 16.2 Biteship

Integrasi address/area validation, shipping quote, courier booking, pickup, waybill dan tracking bila didukung layanan yang dipilih. Quote digunakan saat checkout. Untuk pembatalan per item, simpan dasar dan hasil perhitungan ongkir item yang tetap dikirim sesuai §12.2 bersama catatan pembatalan. Kurir dipesan saat item siap dikirim. Simpan quote snapshot, courier/service, expiry, shipment allocation dan provider reference. Tangani duplicate/out-of-order tracking, booking retry dan kegagalan provider tanpa menggandakan shipment. Tracking setiap kiriman disimpan tersendiri. Workflow penerimaan menilai kelengkapan seluruh pesanan sesuai §12.7.

### 16.3 Resend

Resend mengirim email verifikasi, reset password, hasil pengajuan organizer, bukti pembayaran, pembaruan kiriman, dan challenge penerimaan lengkap pesanan gelang. Gunakan durable job, versi template, delivery log, local dedupe dan idempotensi provider bila tersedia. Lindungi kode serta data sensitif dari log mentah. Konfigurasikan SPF/DKIM/DMARC dan verifikasi domain pengirim.

### 16.4 Webhooks

Proposed endpoints: `/webhooks/xendit`, `/webhooks/biteship`, `/webhooks/resend`. Verifikasi signature/token sesuai dokumentasi produk dan versi API aktual; jika signature mencakup raw body, pertahankan raw bytes sebelum parsing. Simpan provider event identifier atau dedupe fingerprint yang stabil, validasi state transition, terapkan replay protection bila didukung, dan berikan acknowledgement sesuai provider contract setelah durable acceptance. Worker memproses event berat dan retry. Provider secret hanya di backend secret store. Integrasi ini masih perlu contract testing dengan sandbox/akun yang sesuai; blueprint tidak menetapkan nama field provider yang belum diverifikasi.

## 17. Events, workflows and reliability

Synchronous application interfaces digunakan untuk request yang membutuhkan hasil langsung; asynchronous integration events digunakan untuk efek lanjutan. Tidak ada HTTP internal antarcrate. Workflows mengorkestrasi multi-step operation tanpa membuat circular dependencies.

```mermaid
sequenceDiagram
    participant X as Xendit
    participant A as Core API
    participant D as PostgreSQL
    participant W as Core Worker
    participant C as Commerce
    participant B as Wristbands
    X->>A: Payment webhook
    A->>A: Authenticate and validate
    A->>D: Record verified provider transaction and outbox atomically
    A-->>X: Acknowledgement
    W->>D: Claim order payment outcome
    alt Verified surplus payment
        W->>D: Record one refund request for surplus transaction
    else On-time wristband payment confirmed after UID capacity was released
        W->>C: Apply original invoice prices and shipping
        alt Full UID capacity can be reserved again
            C->>D: Atomically reserve all required capacity, confirm original order and record OrderConfirmed
        else Insufficient UID capacity
            C->>D: Close order and record one full refund with zero UID allocation
        end
    else Late payment for QR wristbands with insufficient UID capacity, regardless of prices or shipping
        W->>D: Atomically close original order, allocate zero UIDs and record one full refund including shipping
    else Late wristband payment with any item price or shipping increase and sufficient UID capacity if required
        W->>D: Close original order, record one full refund including shipping and offer new checkout
    else Late wristband payment with only rate reductions and sufficient UID capacity if required
        W->>C: Apply updated item prices and shipping rate to the original order
        C->>D: Atomically reserve any required UID capacity, record one itemized refund and OrderConfirmed
    else First wristband payment at original rates with sufficient UID capacity if required
        W->>C: Confirm order idempotently
        C->>D: Atomically secure any required UID capacity, confirm order and record OrderConfirmed
    end
    opt OrderConfirmed for wristband production
        W->>D: Claim OrderConfirmed for processing
        W->>B: Recheck order and items with cancellation guards before generating batches
        B->>D: Atomically consume any reserved UID capacity and persist units and jobs for eligible items
        W->>B: Export production assets for eligible items from persisted data
    end
```

Outbox memberikan at-least-once delivery; bukan exactly-once. Consumer harus idempotent, mengelola processed event/inbox, retry with backoff/jitter, lease/claim, dead-letter/failed job review dan replay yang terkontrol. Jangan menahan transaction saat network call; simpan state dan reconcile unknown outcomes. Untuk object storage/email, gunakan deterministic object key/idempotent operation dan status job; transaksi database tidak dapat menjamin atomic commit dengan provider eksternal.

Contoh event envelope:

```json
{
  "event_id": "018f0000-0000-7000-8000-000000000001",
  "event_type": "commerce.order_confirmed.v1",
  "occurred_at": "2026-12-04T10:00:00Z",
  "aggregate_id": "order_example",
  "organizer_id": "organizer_example",
  "correlation_id": "correlation_example",
  "causation_id": "previous_event_example",
  "data": { "order_id": "order_example" }
}
```

Nilai ID pada contoh bersifat ilustratif. Daftar event yang diusulkan mencakup `UserRegistered`, `OrganizerSubmitted`, `OrganizerApproved`, `OrganizerRejected`, `ActivityPublished`, `OrderCreated`, `PaymentSucceeded`, `SurplusRefundRequested`, `OrderConfirmed`, `WristbandBatchGenerated`, `ProductionApproved`, `ProductionCompleted`, `ShipmentCreated`, `ShipmentDelivered`, `OrderReceiptConfirmed`, `WristbandBatchActivated`, `TicketIssued`, `TicketExchanged`, `PayoutRequested`, `SaleCompleted`, `VoucherRedeemed`, `AccessGranted`, dan `AccessDenied`. Versikan event sesuai kontrak. Simpan OTP, identitas lengkap, nomor rekening dan dataset QR dalam penyimpanan terlindungi di luar event umum.

## 18. Offline operations

Pada rilis pertama, penukaran tiket dan keputusan akses gate memerlukan konfirmasi online dari Core. Jika jawaban belum diterima, tampilkan status *menunggu konfirmasi* dan kondisi jaringan. Petugas menunggu hasil Core sebelum menyerahkan gelang atau memberi izin masuk. Setelah layanan pulih, perangkat mengirim ulang permintaan dengan ID operasi semula. Jika Core sudah mencatat hasilnya, kembalikan keputusan yang sama. Jika permintaan belum diproses, Core memeriksa syarat penukaran atau akses lalu mencatat hasil satu kali. Sasaran pemulihan pilot tercantum di §20. Verifikasi pembayaran POS serta konsumsi benefit mengikuti prinsip ini ketika fiturnya diluncurkan.

Tahap offline yang diusulkan: IndexedDB untuk minimal assigned data, device ID, policy snapshot, checkpoint, local operation queue, synchronization dan conflict state. Cache harus scoped, expired dan dibersihkan saat logout/revoke sejauh memungkinkan. PWA tidak boleh menganggap background sync selalu berjalan; sediakan foreground sync dan UI untuk antrean pending.

Keterbatasan: dua device offline tidak dapat menjamin one-time ticket/benefit tidak dikonsumsi ganda. Jika offline diperlukan, tentukan risk policy per gate/redemption point, misalnya fail-closed untuk high-risk entitlement, atau bounded provisional mode yang memerlukan reconciliation. Jangan menyatakan offline operation final tanpa authoritative confirmation. Opsi POS cash offline dan pembayaran eksternal pending perlu policy terpisah. Sinkronisasi harus mempertahankan audit dan menampilkan conflict untuk operator.

## 19. Security and privacy

| Area | Baseline control |
| --- | --- |
| Authentication | Secure password hashing, rotasi dan pencabutan sesi, verifikasi email, serta MFA wajib sesuai §9.2 |
| Authorization | Tenant/resource/activity/assignment scope; deny by default |
| Web | TLS, CSRF, strict origin/CORS, CSP, secure cookies, redirect allowlist |
| Native | System-browser auth, OS-secure storage, minimal capabilities, signed release/update |
| Sensitive data | Field access control, encryption, masking, audit, data minimization |
| Uploads | Size/type validation, malware scanning as appropriate, sanitize active formats, private object storage |
| QR and CSV | No PII in payload, unique identifiers, protected exports, formula-injection handling |
| Payments | Backend-only secrets, verified webhooks, idempotency, reconciliation |
| Activation | Short-lived scoped single-use challenge, attempt limits, protected verifier |
| Logging | Redact secret/token/OTP, identity and account numbers; trace IDs for correlation |
| Audit | Actor, action, target, tenant, activity, timestamp, outcome, reason; protected append-oriented storage |
| Resilience | Backups, restore drills, rate limiting, dependency scanning, incident runbook |

Dokumen pengajuan organizer, rekening dan identitas Ticket Holder memerlukan pembatasan akses berdasarkan tujuan. Di loket, petugas yang ditugaskan harus dapat mencocokkan nama lengkap, jenis dan nomor identitas dengan dokumen yang ditunjukkan, termasuk negara penerbit untuk paspor peserta tanpa NIK. Untuk pemeriksaan identitas di loket, simpan catatan sesuai §13.2. Telusuri hasil melalui referensi e-ticket tanpa melampirkan salinan dokumen peserta pada tiket, catatan pemeriksaan, atau kasus yang ditinjau supervisor. Gate menggunakan keputusan akses gelang. QR, email, CSV produksi, data analitik, log, dan respons ke pembeli lain mengecualikan nomor identitas lengkap. Lengkapi ketentuan masking, alur koreksi, pemberitahuan kepada peserta dan penanganan insiden sebelum data nyata diproses. Kebutuhan dokumen serta kewajiban per yurisdiksi dan kontrak provider memerlukan validasi tersendiri. Batasi serta audit akses administratif dan ekspor sensitif. Simpan secrets hanya dalam secret store backend.

**Penghapusan nomor identitas lengkap dari e-ticket.** Segera hapus NIK atau nomor paspor lengkap dari data operasional e-ticket ketika Activity sudah resmi selesai atau dibatalkan dan layanan loket untuk Activity itu telah berakhir, kecuali ada penundaan yang telah disetujui untuk nomor tersebut sesuai ketentuan sengketa di bawah. Jika peserta pernah memperbarui paspor, terapkan ketentuan yang sama pada masing-masing nomor lengkap paspor lama dan baru yang tersimpan untuk e-ticket itu. Untuk laporan yang masuk setelah penghapusan, petugas menggunakan referensi e-ticket untuk menelusuri catatan pemeriksaan loket (§13.2) selama catatan itu masih tersedia.

**Masa simpan catatan pemeriksaan loket.** Simpan catatan pemeriksaan identitas (§13.2) selama 30 hari kalender. Hitung dari waktu yang lebih akhir antara penutupan resmi Activity (selesai atau dibatalkan) dan berakhirnya layanan loket untuk Activity tersebut. Gunakan zona waktu Activity. Saat tenggat tercapai, hapus catatan pemeriksaan pada tiket itu, kecuali penundaan untuk catatan tersebut masih berlaku. Pembacaan catatan atau pemrosesan ulang penutupan mengikuti tenggat semula.

**Penundaan penghapusan saat sengketa identitas.** Hanya petugas KEMXTRI yang ditugaskan menangani sengketa pada e-ticket tersebut yang boleh menyetujui penundaan. Selagi data masih tersedia, catat referensi kasus dan e-ticket, jenis data yang masih diperlukan, alasan, petugas, dan waktu persetujuan. Gunakan referensi tiket tanpa menyalin nomor identitas lengkap ke catatan keputusan. Penundaan hanya berlaku untuk data yang disebut dalam persetujuan. Data lain, termasuk data pada tiket lain dalam pesanan yang sama, mengikuti tenggatnya masing-masing.

Begitu pemeriksaan selesai menggunakan suatu data, petugas mengakhiri penundaan untuk data itu dan mencatat waktunya, meski sengketa masih berjalan. Core memeriksa penundaan yang masih sah untuk tiket dan data tersebut saat menjalankan penghapusan. Begitu penundaan terakhir berakhir, segera hapus data yang tenggat semulanya sudah tercapai. Jika tenggat masih akan datang, gunakan tenggat semula. Pengulangan keputusan menggunakan catatan yang sama tanpa memulihkan data yang sudah dihapus.

## 20. Infrastructure and deployment

```text
Public network / HTTPS
  └── Edge / Reverse Proxy
      ├── Main Web
      ├── Auth Web
      ├── Organizer Web
      ├── Team Web
      └── Core API
          └── Private network
              ├── PostgreSQL
              ├── Core Worker
              ├── Object Storage access
              └── Redis (optional)

Core API / Worker -> external providers over TLS
Windows Console / Studio -> HTTPS API
```

Docker Compose untuk local development. Staging dan production memiliki database, provider account/credentials, storage, domain dan secrets terpisah. Worker/API dapat scale berdasarkan resource dan queue depth; worker concurrency, row locks dan job leases harus diuji. Jangan mengekspos PostgreSQL ke internet. Health endpoints `GET /health/live` dan `GET /health/ready` (proposed) tidak mengungkap secrets. Jalankan migrations melalui controlled release job. Lakukan backup terenkripsi, restore drills dan dokumentasikan recovery procedures. Anggaran pilot dan hasil verifikasi pemulihan ditindaklanjuti pada O-15.

**Beban puncak pilot online.** Untuk satu Activity, uji 1.500 peserta selama 30 menit. Setiap peserta menukar satu e-ticket dengan gelang di loket lalu memindai gelangnya sekali di gate masuk. Kedua alur berjalan bersamaan selama jendela uji. Semua loket pada Activity itu secara keseluruhan melayani 50 penukaran per menit, dan semua gate masuk secara keseluruhan melayani 50 pemindaian per menit.

**Waktu respons pada beban puncak.** Ukur pada perangkat petugas sejak permintaan dikirim hingga hasil dari Core tampil. Untuk penukaran, pengukuran dimulai saat petugas mengirim konfirmasi setelah memeriksa identitas. Selama 30 menit uji, sedikitnya 95% permintaan pemindaian gate harus menampilkan keputusan dalam 1 detik dan sedikitnya 95% permintaan konfirmasi penukaran loket harus menampilkan hasil dalam 2 detik. Hitung persentase masing-masing alur terhadap seluruh permintaan yang dikirim pada alur tersebut. Permintaan yang belum menampilkan hasil dari Core saat batas waktunya tercapai dihitung melampaui target.

**Pemulihan loket dan gate saat pilot.** Pada jam puncak, jika gangguan pada layanan KEMXTRI menghentikan keputusan online, target waktu pemulihan (RTO) adalah paling lama 5 menit. Hitung sejak gangguan mulai menghalangi layanan hingga konfirmasi penukaran yang sah dapat diterima di perangkat loket dan keputusan akses yang sah dapat diterima di perangkat gate. Catat waktu awal gangguan dan waktu pulih masing-masing alur. Waktu pulih yang lebih akhir menentukan apakah target tercapai.

**Data yang harus pulih.** Target kehilangan data (RPO) adalah nol untuk seluruh penukaran dan check-in yang sudah dikonfirmasi Core. Pulihkan hasil tiap operasi, termasuk ikatan e-ticket dengan gelang dan pemakaian hak masuknya. Jika cadangan yang dipakai lebih lama dari transaksi terkonfirmasi terakhir, pulihkan pula transaksi setelah cadangan tersebut sebelum kedua alur dinyatakan pulih. Permintaan yang jawabannya belum sampai ke perangkat mengikuti aturan pengulangan dengan ID semula di §18.

CI/CD baseline: lint, typecheck, Rust fmt/clippy, unit tests, database integration, contract/codegen drift check, security scans, build, staging deploy, smoke test dan controlled production rollout. Windows build dilakukan pada runner yang cocok; verifikasi signing, installer dan update. Environment config dapat mengikuti prefix seperti `KEMXTRI_ENV`, `DATABASE_URL`, `OBJECT_STORAGE_BUCKET`, `XENDIT_*`, `BITESHIP_*`, `RESEND_*`, `GOOGLE_OAUTH_*` sebagai placeholder, tanpa nilai rahasia.

Observability: structured logs, trace/correlation ID, error rates, latency, payment reconciliation backlog, failed webhooks, outbox age, queue depth, review SLA overdue, production export failures, scan denial/latency, redemption conflicts. Alert dan retention disesuaikan target operasi. Internal monitoring tidak boleh menyebarkan PII atau credential payload.

## 21. Development conventions and testing

### 21.1 Repository conventions

- Folder TypeScript: `kebab-case`; Rust source file/module identifiers: `snake_case`; package/crate names: `kebab-case`; SQL: `snake_case`.
- Pin toolchain, commit lockfiles, gunakan deterministic code generation. Hindari blanket `pub` pada crate internal.
- DTO transport dipisahkan dari domain entity/persistence row. Validate inputs pada boundary dan invariant di domain.
- Use case naming mengikuti intent (`activate_batch`, `redeem_voucher`, `confirm_order`), bukan generic CRUD untuk business transition.
- Shared primitives/package memiliki owner dan public API. Business rules baru membutuhkan tests, migration bila diperlukan, dan contract update.
- ADR untuk perubahan yang berdampak pada boundary, provider, auth, data model, offline policy atau deployment.

Contoh perintah setelah workspace diimplementasikan:

```bash
pnpm install --frozen-lockfile
pnpm --filter @kemxtri/web-organizer dev
cargo run -p kemxtri-api
cargo run -p kemxtri-worker
cargo fmt --all --check
cargo clippy -p kemxtri-api -p kemxtri-worker --all-targets -- -D warnings
cargo test -p kemxtri-wristbands
```

Commands bergantung pada manifest/scripts aktual; bukan hasil eksekusi repository. `justfile` menyediakan `install`, `db`, `api`, `worker`, `check`, `test`, `generate` dan `installers`; setiap recipe hanya membungkus skrip pnpm atau perintah cargo. CI juga perlu mencakup crate lain dan native secara eksplisit.

### 21.2 Testing strategy

| Test type | Location | Purpose |
| --- | --- | --- |
| Domain unit | Near Rust module code | Invariants, transitions, range validation |
| Module integration | `services/core/modules/*/tests` | SQL constraints, transactions, ports and adapters |
| Frontend unit/component | Near app/package feature | Forms, editor, accessibility, state and UI behavior |
| API/contract | `tests/contract` | OpenAPI compatibility, provider fixtures, event schema |
| End-to-end | `tests/e2e` | Daftar, review, pesan gelang, bayar, produksi, terima lengkap, aktivasi, beli tiket, tukar di loket, scan gelang di gate |
| Security | `tests/security` | Cross-tenant isolation, access scope, session, upload, OTP abuse |
| Load/concurrency | `tests/load` | Ticket oversell, UID collisions, duplicate scan, payment retry, redemption, beban dan waktu respons loket/gate pada §20 |
| Native integration | Native app test suite / Windows CI | Auth callback, printer/export, filesystem capabilities, update |

Gunakan fixture sintetis untuk identitas dan data keuangan. Selain pemeriksaan signature webhook, crash/retry worker, akses lintas tenant, collision UID, overflow serial, tarif pengiriman kedaluwarsa, dan ekspor berulang, uji hasil bisnis berikut.

#### Organizer, verifikasi dan izin

| Skenario | Hasil yang diharapkan |
| --- | --- |
| Satu User memiliki organizer Personal yang disetujui serta organisasi lain yang ditinjau | Hak akses mengikuti organizer terpilih. Organisasi dalam peninjauan dapat menyimpan draf privat. Publikasi, penjualan dan pembayaran gelang memerlukan persetujuan. |
| Pengajuan lengkap Jumat pukul 15.00 dan satu putaran perbaikan | Dengan kalender Senin–Jumat tanpa libur, tenggat pertama Rabu pukul 15.00. Pengiriman ulang lengkap memiliki tiga hari kerja berikutnya dan riwayat putaran pertama tersimpan. |
| Petugas pertama menolak pengajuan organizer. Pemilik mengirim banding lengkap pada Jumat pukul 15.00, lalu mengulangi pengiriman. Kalender memakai Senin–Jumat tanpa hari libur | Catat satu banding pada pengajuan asal dengan tenggat Rabu pukul 15.00. Pengiriman ulang mempertahankan tenggat. Keputusan hanya dapat disimpan oleh petugas verifikasi lain. Uji hasil diterima maupun penolakan dikuatkan, riwayat kedua keputusan, dan batas satu banding pada pengajuan itu. |
| Pengguna Console/Studio, pengelola rekening/pencairan organizer, dan petugas gate | Akses dua kelompok pertama memerlukan MFA. Izin petugas yang hanya memindai gelang dievaluasi pada scope gate dan Activity. |

#### Pembayaran dan pembatalan pesanan gelang

| Skenario | Hasil yang diharapkan |
| --- | --- |
| Dua checkout gelang memakai kapasitas terakhir pada ruang UID yang sama | Hanya pesanan dengan kapasitas penuh yang mendapat tagihan. Retry menggunakan reservasi sama. Kedaluwarsa melepaskan kapasitas. |
| Tagihan untuk 100 gelang jatuh tempo pukul 10.00. Penyedia mencatat pembayaran Rp450.000 pukul 09.59, terdiri dari Rp400.000 harga gelang dan Rp50.000 ongkir. Notifikasi tiba pukul 10.05 setelah cadangan dilepas. Tersedia 100 UID dan tarif sudah berubah | Core mencadangkan kembali 100 UID dan mengonfirmasi pesanan asal satu kali pada harga gelang Rp400.000 dan ongkir Rp50.000. Total tetap Rp450.000, baik tarif terbaru lebih tinggi maupun lebih rendah. Notifikasi ulang merujuk pada konfirmasi yang sama. |
| Pembayaran Rp450.000 termasuk ongkir untuk 100 gelang berhasil sebelum tenggat. Saat notifikasi tiba, cadangan sudah dilepas dan hanya tersedia 99 UID. Setelah kapasitas kembali menjadi 100 UID, notifikasi pembayaran yang sama tiba lagi | Pesanan asal ditutup dengan satu refund Rp450.000 termasuk ongkir. Pesanan memakai 0 UID dan tidak menghasilkan batch. Notifikasi ulang merujuk pada refund semula. |
| Penyedia mencatat pembayaran 100 gelang ber-QR setelah tenggat dan cadangan asal sudah dilepas. Harga dan ongkir masih berlaku. Tersedia tepat 100 UID | Core mencadangkan kembali 100 UID sekaligus dan mengonfirmasi pesanan asal. Webhook yang dikirim ulang merujuk pada reservasi dan pemenuhan yang sama. |
| Untuk pembayaran lewat tenggat dengan harga dan ongkir yang masih berlaku, Reguler membutuhkan 60 UID dan VIP membutuhkan 40 UID pada ruang nomor lain. Setelah pelepasan cadangan, masing-masing ruang hanya menyediakan 60 dan 39 UID | Core mengembalikan seluruh pembayaran termasuk ongkir satu kali. Percobaan ini tidak memakai satu pun dari 60 UID Reguler atau 39 UID VIP dan tidak menghasilkan batch. Jika kapasitas bertambah kemudian, webhook yang sama tetap merujuk pada refund semula. |
| Organizer membayar tagihan Rp450.000 setelah tenggat untuk 100 gelang seharga Rp4.000 per unit dan ongkir Rp50.000. Harga gelang turun menjadi Rp3.800 per unit. Cadangan lama telah dilepas dan hanya 99 UID tersedia. Notifikasi pembayaran tiba dua kali | Pesanan 100 gelang ditutup dengan satu refund Rp450.000 termasuk ongkir. Pesanan asal memakai 0 UID dan tidak menghasilkan batch. Jika organizer memilih memesan 99 gelang, checkout baru memeriksa harga dan ongkir saat itu. Tagihan baru hanya dapat terbit jika seluruh 99 UID masih bisa dicadangkan. |
| Tagihan Rp450.000 untuk 100 gelang ber-QR dibayar setelah tenggat. Harga satuan naik dari Rp4.000 menjadi Rp4.200 dan ongkir tetap Rp50.000. Hanya tersedia 99 UID. Notifikasi yang sama diulang setelah kapasitas mencapai 100 | Pesanan lama ditutup dengan satu refund Rp450.000 termasuk ongkir. Pesanan memakai 0 UID dan tidak menghasilkan batch. Pengulangan mengembalikan hasil semula. Pemesanan ulang memerlukan pilihan organizer dan checkout baru. |
| Tagihan Rp450.000 untuk 100 gelang ber-QR dibayar setelah tenggat. Semua harga item tetap Rp4.000 per unit dan hanya ongkir yang turun, dari Rp50.000 ke Rp40.000. Tersedia 99 UID. Organizer kemudian memilih memesan 99 gelang | Catat satu refund penuh Rp450.000 untuk pesanan lama dengan 0 UID dan tanpa produksi. Untuk pesanan baru, bila 99 UID masih tersedia, harga satuan tetap Rp4.000 dan ongkir yang dikutip untuk 99 gelang Rp40.000, cadangkan 99 UID dan terbitkan tagihan baru Rp436.000. |
| Organizer membayar tagihan lama Rp450.000 setelah tenggat. Harga gelang tetap Rp400.000. Untuk alamat dan layanan kurir yang sama, ongkir awal Rp50.000 kini Rp60.000. UID cukup dan notifikasi pembayaran diterima dua kali | Core mencatat satu refund Rp450.000 untuk transaksi asal. Pesanan lama tidak masuk produksi. Tawaran checkout baru menampilkan total Rp460.000. Selama organizer belum memilih checkout baru, kapasitas yang dilepas tetap tersedia. Jika organizer memilih memesan lagi, Core memeriksa ulang kapasitas sebelum menerbitkan tagihan baru. |
| Tagihan gelang Rp450.000 dibayar setelah tenggat. Harga gelang tetap Rp400.000 dan ongkir turun dari Rp50.000 menjadi Rp40.000 untuk alamat dan layanan yang sama. Seluruh UID masih tersedia. Notifikasi pembayaran tiba dua kali | Core mencadangkan seluruh kapasitas satu kali dan mengonfirmasi pesanan asal dengan total Rp440.000. Pembayaran asal tetap tercatat Rp450.000 dan hanya ada satu refund ongkir Rp10.000. |
| Refund ongkir Rp10.000 sudah dialokasikan dari ongkir awal Rp50.000. Organizer membatalkan satu item sebelum produksi sehingga ongkir kiriman yang tersisa menjadi Rp35.000 | Tambahan refund ongkir Rp5.000 di luar harga item yang dibatalkan. Jika semua item tersisa kemudian dibatalkan sebelum produksi, total pengembalian untuk transaksi itu tepat sebesar pembayaran asal. |
| Tagihan Rp450.000 dibayar setelah tenggat. Subtotal Reguler turun dari Rp200.000 menjadi Rp170.000, subtotal VIP naik dari Rp200.000 menjadi Rp210.000, ongkir tetap Rp50.000, dan seluruh UID tersedia | Kenaikan harga VIP menutup pesanan asal. Core mencatat satu refund Rp450.000 termasuk ongkir dan menawarkan checkout baru dengan total Rp430.000. Notifikasi ulang merujuk pada refund yang sama. |
| Setelah tenggat, organizer membayar tagihan Rp450.000 untuk 100 gelang Reguler seharga Rp2.000 per unit, 50 VIP seharga Rp4.000 per unit, dan ongkir Rp50.000. Harga satuan terbaru Reguler Rp1.800 dan VIP Rp3.800. Ongkir tetap dan 150 UID tersedia. Notifikasi tiba dua kali | Core mencadangkan 150 UID dan mengonfirmasi pesanan asal satu kali dengan total Rp420.000. Satu refund Rp30.000 mencakup Rp20.000 untuk Reguler dan Rp10.000 untuk VIP. Jika item Reguler kemudian dibatalkan sebelum produksi dengan ongkir tetap, tambahan refund untuk Reguler Rp180.000. |
| Tagihan Rp450.000 dibayar setelah tenggat. Harga gelang turun dari Rp400.000 menjadi Rp370.000. Ongkir untuk alamat dan layanan yang sama naik dari Rp50.000 menjadi Rp60.000. Seluruh UID tersedia | Catat satu refund penuh Rp450.000 dan tawarkan checkout baru dengan total Rp430.000. Uji juga harga gelang naik Rp10.000 bersamaan dengan ongkir turun Rp10.000. Walau total tetap, hasilnya tetap refund penuh dan tawaran checkout baru. |
| Setelah tenggat, organizer membayar Rp450.000 untuk 100 gelang seharga Rp4.000 per unit dengan ongkir Rp50.000. Harga satuan turun menjadi Rp3.800 dan ongkir untuk layanan yang sama turun menjadi Rp40.000. Seluruh UID tersedia dan notifikasi tiba dua kali | Core mencadangkan kembali 100 UID dan mengonfirmasi pesanan asal satu kali dengan total Rp420.000. Catat satu refund Rp30.000 untuk pembayaran asal, terdiri dari Rp20.000 penurunan harga gelang dan Rp10.000 penurunan ongkir. |
| Tagihan gelang tanpa QR dibayar tepat waktu. Notifikasi baru tiba setelah tenggat dan tarif kirim sudah naik | Core mengonfirmasi pesanan pada harga dan ongkir tagihan yang dibayar. Pesanan ini tidak memerlukan reservasi UID. |
| Tagihan gelang tanpa QR sebesar Rp230.000 dibayar setelah tenggat. Harga gelang tetap Rp200.000 dan ongkir turun dari Rp30.000 menjadi Rp20.000 untuk alamat dan layanan yang sama. Notifikasi tiba dua kali | Core mengonfirmasi pesanan asal satu kali dengan total Rp220.000 tanpa mencadangkan UID. Pembayaran asal tetap tercatat Rp230.000. Satu refund Rp10.000 dikaitkan dengan transaksi asal sebagai selisih ongkir. |
| Setelah tenggat, organizer membayar tagihan Rp230.000 untuk 100 gelang tanpa QR seharga Rp2.000 per unit dan ongkir Rp30.000. Harga satuan naik menjadi Rp2.100 dan ongkir turun menjadi Rp20.000. Notifikasi tiba dua kali | Meski total terbaru tetap Rp230.000, Core menutup pesanan asal, mencatat satu refund penuh Rp230.000 termasuk ongkir, dan menawarkan checkout baru dengan rincian tarif terbaru. Pesanan asal tidak masuk produksi. |
| Template katalog diperbarui setelah pembayaran atau Studio perlu menggeser QR | Pesanan memakai versi yang disetujui saat checkout. Cetak tanpa perubahan dapat berjalan setelah review teknis. Perubahan tampilan menunggu persetujuan atas pratinjau baru. |
| Pesanan gelang lunas berisi dua item. Desain item pertama sudah disetujui dan item kedua sedang direvisi. Belum ada produksi fisik | Organizer dapat membatalkan seluruh pesanan. Pesanan dan pekerjaan produksi dibatalkan, batch yang telah dibuat dicabut, dan pembayaran asal tetap tercatat. Pengulangan permintaan mengembalikan pembatalan yang sama. |
| Organizer membayar Rp1.000.000 untuk gelang dan Rp50.000 untuk ongkir. Desain sudah ditinjau, produksi fisik belum dimulai, dan kurir belum dipesan. Seluruh pesanan dibatalkan | Nilai refund penuh Rp1.050.000, termasuk seluruh ongkir. Potongan peninjauan desain Rp0. Permintaan pembatalan atau notifikasi refund yang diulang tetap merujuk pada satu refund untuk pembayaran asal. |
| Studio mencoba memulai batch pertama pada satu item ketika organizer membatalkan seluruh pesanan | Jika pembatalan tercatat lebih dulu, perintah mulai produksi ditolak. Jika transisi pertama ke `IN_PRODUCTION` tercatat lebih dulu, pembatalan seluruh pesanan ditolak meskipun item lain masih antre. Penolakan tersebut tidak menghasilkan refund pembatalan penuh. Pembatalan penuh juga ditolak saat batch pertama sudah mencapai `QUALITY_CHECK`. |
| Pembayaran pesanan gelang dikonfirmasi. Sebelum worker memproses `OrderConfirmed`, pembatalan yang sah sudah tercatat untuk satu item. Event yang sama kemudian dikirim dua kali | Worker melewati item yang dibatalkan. Item yang tetap dipesan menghasilkan satu set unit, batch dan pekerjaan sesuai kuantitasnya, termasuk saat event diulang. |
| Gelang VIP sedang dicetak. Desain Reguler masih direvisi dan belum ada batch Reguler yang pernah mulai diproduksi. Organizer membatalkan item Reguler dua kali | Hanya satu pembatalan tercatat untuk seluruh item Reguler. Pekerjaan dan alokasi kirimnya dibatalkan, serta batch-nya dicabut. VIP tetap diproduksi dan dikirim. Setelah seluruh VIP diterima layak dan pesanan dikonfirmasi, batch VIP aktif dan batch Reguler tetap dicabut. |
| Organizer membayar Rp400.000 untuk item Reguler. Desainnya sudah ditinjau, belum ada batch Reguler yang diproduksi, dan selisih ongkir untuk pembatalannya Rp15.000 | Refund sebagian Rp415.000 terdiri dari Rp400.000 harga item dan Rp15.000 selisih ongkir. Potongan peninjauan desain Rp0. Jika permintaan diulang, kedua komponen tetap tercatat satu kali. |
| Ongkir awal Rp50.000. Item Reguler yang dibatalkan menyumbang 40% berat kiriman. Dengan alamat dan layanan kurir yang sama, ongkir untuk VIP saja menjadi Rp35.000 | Refund ongkir Rp15.000. Uji juga saat ongkir VIP tetap Rp50.000 atau naik menjadi Rp55.000. Dalam kedua keadaan itu, refund ongkir Rp0. |
| Pesanan berisi tiga item dengan ongkir awal Rp50.000. Dua pembatalan berturut-turut menurunkan ongkir sisa pesanan menjadi Rp35.000 lalu Rp30.000 | Alokasikan refund ongkir Rp15.000 pada pembatalan pertama dan Rp5.000 pada pembatalan kedua. Pemrosesan ulang salah satu pembatalan mempertahankan total refund ongkir Rp20.000. |
| Studio mulai mencetak batch pertama Reguler bersamaan dengan pembatalan item Reguler. Batch Reguler lainnya masih antre | Jika produksi tercatat lebih dulu, pembatalan seluruh item Reguler ditolak. Jika pembatalan tercatat lebih dulu, semua batch Reguler dikeluarkan dari produksi. Dalam kedua urutan, item VIP tetap mengikuti alurnya sendiri. |
| Sebelum satu pun item mulai diproduksi, organizer membatalkan item terakhir yang masih dipesan. Refund item terdahulu sudah tercatat | Total refund untuk seluruh pesanan mencapai 100% dari pembayaran asal termasuk ongkir. Refund terdahulu dihitung sekali saat menentukan sisa yang perlu dikembalikan. |

#### Produksi, pengiriman dan aktivasi

| Skenario | Hasil yang diharapkan |
| --- | --- |
| Satu gelang gagal QC sebelum pengiriman | UID lama boleh digunakan ulang jika pemusnahan terdokumentasi. Jika unit hilang, UID lama dicabut dan UID baru merujuk pada pengganti. Jumlah unit layak tetap sesuai order. |
| Pesanan satu item berisi 1.000 gelang dikirim dalam dua kiriman sesuai rencana, 600 lalu 400. Petugas memeriksa kiriman pertama tanpa lampiran | Catatan kiriman pertama memuat 600 gelang diterima, 600 layak, identitas petugas, dan waktu pemeriksaan. Pesanan masih menunggu 400 gelang dan seluruh batch belum aktif. Setelah 400 gelang sisanya tercatat layak dan penerima yang ditunjuk mengonfirmasi dengan kode valid, seluruh batch aktif sekali. Uji kode salah, kedaluwarsa, penerbitan ulang, dan retry konfirmasi. |
| Dalam pesanan 600 gelang, 580 tiba dalam kondisi layak, 12 sobek, dan 8 lainnya memiliki pengunci patah | Catatan memuat 600 diterima dan 580 layak. Laporan kerusakan memuat jumlah untuk tiap jenis dan lengkap setelah foto contoh gelang sobek serta foto contoh pengunci patah terlampir. Seluruh batch menunggu karena pesanan masih kekurangan 20 gelang layak. |
| Tim pemenuhan menyetujui penggantian 20 gelang dengan pengunci patah. Tim meminta 1 sampel dikembalikan dan mengizinkan pemusnahan sisanya di lokasi | Organizer menyisihkan seluruh 20 gelang. Laporan mencatat arahan untuk mengembalikan 1 gelang dan memusnahkan 19 di lokasi. Organizer mencatat jumlah yang dikembalikan dan dimusnahkan setelah masing-masing tindakan dilakukan. Untuk kelengkapan pesanan, 20 unit pengganti dihitung setelah diterima layak. |
| Dua gelang tiba rusak, kedua QR terbaca. Setelah penggantian disetujui, satu gelang dikembalikan sebagai sampel dan satu dimusnahkan di lokasi | Kedua UID lama dicabut sejak persetujuan. Setiap pengganti mendapat satu UID baru yang berbeda dan tertaut ke unit asalnya. Pengulangan persetujuan merujuk pada dua pengganti yang sama. Setelah batch aktif, loket tetap menolak kedua QR lama, termasuk salinannya. |
| Organizer sudah menerima 100 gelang ber-QR dalam kondisi baik. Semua unit aktif dan siap ditukar. Dua gelang rusak saat disimpan sebelum dipakai, dan petugas mengirim ulang laporan yang sama | Organizer menanggung biaya dua gelang pengganti. Sebelum stok pengganti masuk, ada 98 gelang siap tukar. Loket menolak kedua UID yang rusak. Pengulangan laporan mempertahankan jumlah tersebut. |
| Pesanan 1.000 gelang. Surat jalan kiriman pertama mencantumkan 600 gelang dan 400 dijadwalkan menyusul. Setelah kurir pergi, petugas menghitung 580 gelang, semuanya layak | Laporan cukup dengan nomor surat jalan dan catatan 600 seharusnya tiba, 580 diterima, dan 20 kurang pada kiriman pertama. Untuk aktivasi, pesanan masih menunggu 420 gelang layak. |
| Laporan menyebut 20 gelang kurang pada satu item. Tim pemenuhan memastikan 8 dari 20 gelang itu masih dalam perjalanan | Pengiriman susulan menunggu persetujuan tim meski laporan sudah lengkap. Setelah tim menyetujui 12 gelang, pemrosesan ulang persetujuan itu hanya mengalokasikan 12 gelang susulan. Untuk kelengkapan pesanan, seluruh 20 gelang baru dihitung saat masing-masing diterima dan dinyatakan layak. |
| Daftar kiriman memuat 600 UID. Ada 580 gelang fisik dan semuanya memiliki UID berbeda yang cocok dengan daftar. Satu gelang terpindai dua kali | Hasil tetap 580 UID diterima dan 20 belum diterima. Jika tim memastikan seluruh 20 gelang itu hilang, persetujuan penggantian mencabut tepat 20 UID tersebut. |
| Dari 580 gelang yang tiba pada kiriman 600 UID, satu QR tak terbaca atau menunjukkan UID dari kiriman lain | Jumlah fisik tetap 580. Ada 579 UID yang cocok dan 21 UID dalam daftar yang belum cocok. Tim memeriksa gelang yang bermasalah sebelum menetapkan UID mana yang benar-benar hilang. |
| Tim pemenuhan menyetujui kiriman susulan karena jumlah yang tiba kurang atau kiriman pengganti untuk gelang yang tiba rusak. Klaim kepada mitra masih diproses | Dalam kedua kasus, kiriman dapat diberangkatkan. KEMXTRI menanggung biaya gelang dan ongkir. Tambahan pada tagihan organizer sebesar Rp0, termasuk jika pemesanan kurir diulang. |
| Tim menyetujui penggantian satu gelang yang hilang dalam pengiriman dan UID-nya diketahui. Gelang lama ditemukan sebelum pengganti dicetak | UID lama langsung dicabut saat persetujuan dan gelang yang ditemukan disisihkan. Pemrosesan ulang menghasilkan satu pengganti dengan UID baru. Setelah pengganti diterima layak dan seluruh pesanan dikonfirmasi, gelang pengganti tersedia untuk penukaran e-ticket di loket. Loket dan gate tetap menolak QR lama setelah batch aktif. |
| Rina dan Dika sama-sama berizin aktivasi pada satu Activity. Organizer menunjuk Rina untuk satu pesanan yang sudah lengkap dan layak | Hanya Rina dapat meminta kode dari akunnya. Kode dikirim ke email terverifikasi Rina. Core menolak permintaan kode dan percobaan konfirmasi dari akun Dika. Konfirmasi Rina dengan kode yang valid mengaktifkan seluruh batch pesanan sekali. |
| Rina berhalangan setelah kode terbit. Sebelum aktivasi, organizer menggantinya dengan Dika yang berizin pada Activity yang sama | Pergantian langsung berlaku dan tercatat. Kode Rina menjadi tidak berlaku. Setelah memeriksa seluruh pesanan dan memastikan gelang lengkap serta layak, Dika meminta kode baru yang dikirim ke email terverifikasinya. Konfirmasi Dika mengaktifkan seluruh batch pesanan satu kali. |
| Pergantian penerima dan konfirmasi dengan kode lama diproses bersamaan | Jika pergantian tercatat lebih dulu, kode lama ditolak dan batch menunggu konfirmasi pengganti. Jika konfirmasi sah lebih dulu, penerimaan sudah selesai dan identitas petugas yang mengonfirmasi tetap tercatat pada pesanan. |

#### Stok loket dan penggantian gelang

| Skenario | Hasil yang diharapkan |
| --- | --- |
| Kuota 1.500 tiket, baru 1.000 gelang dipesan | Batas penjualan mengikuti kuota dan periode tiket. Jumlah gelang tersedia dapat dipantau untuk keperluan loket. |
| Ada 1.000 e-ticket sah yang belum ditukar dan 800 gelang QR aktif siap tukar dari pesanan yang sudah diterima lengkap | Loket dapat dibuka dan menyelesaikan 800 penukaran. Setelah 800 gelang ditautkan dan diserahkan, masih ada 200 e-ticket sah yang belum ditukar. Saat gelang tambahan tersedia, tiket tersebut dapat dilayani sesuai syarat penukaran. |
| Dua loket mencoba menautkan gelang terakhir ke dua e-ticket berbeda yang sama-sama sah | Hanya satu penukaran berhasil. Gelang memiliki satu ikatan, dan tiket peserta yang belum mendapat gelang masih berstatus belum ditukar. |
| Ticket Holder membawa gelang dengan pengunci patah ke loket sebelum masuk. Identitas dan ikatan gelang cocok, hak masuk belum dipakai, dan stok pengganti tersedia | Petugas mengajukan penggantian. Core menolak penggantian dengan izin loket saja atau dengan persetujuan supervisor dari Activity lain. Setelah Supervisor Activity yang tepat menyetujui, dua permintaan serentak menghasilkan satu pengganti pada e-ticket semula. QR lama dicabut, hak masuk semula tersedia satu kali, dan persetujuan dapat ditelusuri ke supervisornya. |
| Verifikasi laporan kerusakan di loket dan pemindaian QR lama di gate terjadi bersamaan | Jika blokir tercatat lebih dulu, gate menolak pemindaian dan hak masuk tetap tersedia. Jika check-in tercatat lebih dulu, Core menolak pengajuan melalui alur sebelum masuk karena hak masuk sudah terpakai. |
| Supervisor Activity menolak pengajuan gelang rusak | Jika gelang masih sah dan tertaut ke tiket dengan hak masuk yang masih berlaku dan belum terpakai, blokir laporan tersebut dilepas dan QR dapat dipakai kembali. Uji juga saat ada pencabutan atau blokir lain pada gelang tersebut. Gate tetap menolaknya. |
| Supervisor Activity menyetujui penggantian gelang rusak ketika stok pengganti kosong | Gate tetap menolak QR lama yang diblokir dan hak masuk tetap tersedia. Setelah stok tersedia, penggantian mencabut QR lama secara permanen dan menautkan satu gelang baru ke e-ticket yang sama. |
| Pada dua kesempatan sebelum masuk venue, peserta menyerahkan gelang rusak yang saat itu tertaut ke e-ticket yang sama. Supervisor Activity menyetujui masing-masing penggantian | Biaya bagi peserta Rp0 pada kedua penggantian. Loket menyelesaikan setiap laporan tanpa tagihan atau pembayaran dari peserta. Setelah penggantian kedua, satu gelang aktif tertaut ke e-ticket dan hak masuk semula masih tersedia. |
| Peserta yang sudah check-in menyerahkan gelang rusak di loket dalam venue. Identitas, ikatan e-ticket, dan check-in cocok. Supervisor Activity yang ditugaskan menyetujui penggantian. Dua permintaan penyerahan untuk laporan yang sama tiba bersamaan | Organizer menanggung biaya satu gelang pengganti dan peserta membayar Rp0. Satu pengganti tertaut pada e-ticket yang sama, dan QR lama dicabut. Pintu masuk venue tetap menolak masuk ulang. Gate zona memeriksa sisa hak peserta pada e-ticket itu. |
| Ticket Holder kehilangan gelang setelah penukaran dan belum masuk. Identitas cocok dan stok pengganti tersedia | Petugas berwenang mengganti gelang pada e-ticket yang sama. QR lama ditolak di semua gate. Gelang pengganti dapat dipakai masuk satu kali. Pengulangan permintaan mengembalikan gelang pengganti yang sama. Riwayat kedua gelang tersimpan. |
| Activity A menetapkan tarif kehilangan Rp15.000 dan Activity B menetapkan Rp0. Di setiap Activity, satu peserta kehilangan gelang sebelum masuk dan peserta lain kehilangan gelang saat masih di dalam venue | Sebelum pembelian, checkout menampilkan Rp15.000 untuk A dan Rp0 untuk B. Di A, tiap peserta dikenai Rp15.000 untuk penggantiannya. Meneruskan satu laporan ke loket lain tetap menghasilkan satu biaya sebesar Rp15.000 untuk laporan itu. Di B, biaya kedua peserta masing-masing Rp0. |
| QR gelang yang hilang dipindai di gate bersamaan dengan pemrosesan laporan kehilangan di loket | Jika check-in berhasil lebih dahulu, penggantian sebelum masuk ditolak karena hak masuk sudah terpakai. Jika pencabutan berhasil lebih dahulu, gate menolak QR lama dan hak masuk tetap tersedia, termasuk ketika stok pengganti kosong. |
| Laporan kehilangan disetujui saat stok pengganti kosong. Peserta kemudian menemukan gelang lamanya | QR lama segera dicabut dan tetap ditolak di semua gate, termasuk setelah ditemukan. Laporan berstatus menunggu gelang pengganti. Tiket tetap sudah ditukar dengan satu hak masuk yang belum terpakai dan tanpa ikatan gelang aktif. |
| Laporan kehilangan disetujui saat stok kosong. Tarif Activity Rp15.000. Stok kemudian tersedia dan dua petugas mencoba menyelesaikan laporan yang sama | Saat stok kosong, QR lama sudah dicabut dan jumlah yang dipungut Rp0. Peserta membayar Rp15.000 satu kali ketika satu gelang pengganti siap diserahkan kepadanya. Kedua petugas merujuk pembayaran dan laporan yang sama. Hanya satu gelang tertaut ke e-ticket semula, laporan selesai sekali, dan peserta tetap memiliki satu hak masuk. |
| Stok gelang pengganti tetap kosong sampai hak masuk berakhir. Tarif Activity Rp15.000 | QR lama tetap dicabut dan jumlah yang dipungut dari peserta Rp0. |

#### Reservasi tiket dan identitas Ticket Holder

| Skenario | Hasil yang diharapkan |
| --- | --- |
| Satu pembeli memesan untuk dua orang, salah satunya tanpa akun | Pembeli wajib login. Setiap e-ticket mencatat satu Ticket Holder berbeda beserta ketiga data identitas dan, jika menggunakan paspor, negara penerbit. Checkout dan bukti pembelian menampilkan organizer sebagai penjual. |
| Dua akun serentak mereservasi untuk Ticket Holder yang sama, termasuk pada dua jenis tiket di Activity yang sama | Satu reservasi aktif diperoleh. Pesanan kedua ditolak sebelum pembayaran. Pembeli kedua tidak mendapat data pembeli pertama. |
| Peserta memiliki NIK serta paspor | Acuan reservasi dan penukaran peserta ini adalah NIK. Dua akun pembeli yang mereservasi NIK tersebut pada Activity yang sama hanya memperoleh satu klaim aktif. |
| Peserta tanpa NIK menggunakan paspor | Negara penerbit dan nomor paspor wajib dicatat dan dicocokkan di loket. Pasangan negara/nomor yang sama hanya memperoleh satu klaim aktif per Activity. Dua peserta berbeda dengan nomor paspor sama dari negara penerbit berbeda memiliki acuan yang berbeda. |
| Peserta tanpa NIK menunjukkan paspor baru dan paspor lama yang cocok dengan acuan pada tiket. Petugas memastikan keduanya milik peserta dan acuan baru masih tersedia | Acuan pada e-ticket yang sama diperbarui dan perubahan tercatat. Peserta dapat menukar tiket menggunakan paspor baru. Selama klaim aktif, pemesanan lain dengan acuan lama atau baru terhalang. |
| Paspor lama sudah diserahkan. Peserta menunjukkan paspor baru dan bukti resmi penerbit yang berhasil diverifikasi dan menghubungkan nomor lama pada tiket dengan nomor baru. Acuan baru belum dipakai | Petugas memperbarui acuan pada e-ticket yang sama. Status penukaran dan riwayat penggunaan hak masuk tetap tercatat. Selama klaim aktif, nomor lama dan baru sama-sama menghalangi pemesanan lain dengan acuan tersebut. |
| Peserta menunjukkan paspor baru tanpa bukti penghubung yang sah. Uji paspor lama yang tidak cocok serta bukti penerbit yang gagal diverifikasi atau tidak menghubungkan kedua nomor. Uji pula bukti sah ketika acuan baru sudah dipakai pada reservasi atau tiket aktif lain di Activity yang sama | Pembaruan ditolak. Acuan tiket semula dan alokasi peserta lain tetap utuh. Jika reservasi baru dan pembaruan paspor diproses bersamaan, hanya satu klaim aktif dapat memakai acuan baru. |
| Data rombongan diisi sebelum instruksi pembayaran tersedia | Semua metode mendapat 15 menit penuh dari waktu tersedia. Pada batas kedaluwarsa, reservasi belum dibayar melepaskan klaim pemegang dan kuota bersama. |
| Pesanan dua tiket benar-benar dibayar setelah tenggat | Jika kedua tempat dan kedua pemegang dapat dialokasikan kembali, terbit dua tiket. Jika satu tempat habis atau satu pemegang sudah teralokasi, kembalikan seluruh pembayaran lewat proses refund. |
| Pembeli membayar Rp210.000 (termasuk biaya layanan Rp10.000) pukul 14.14 dengan tenggat 14.15. Saat konfirmasi diterima pukul 14.20, tempat terakhir sudah terjual dan tiket pembeli lain sudah terbit | Sistem otomatis mengajukan satu refund Rp210.000 dan memberi tahu pembeli. Pesanan itu tidak menerbitkan tiket, dan tiket pembeli lain tetap sah. Pengulangan notifikasi memakai refund yang sama. Status berubah dari sedang diproses menjadi dana dikembalikan setelah penyedia mengonfirmasi keberhasilan. |
| Pembayaran tepat waktu baru terkonfirmasi setelah tenggat, dan seluruh kuota serta identitas masih dialokasikan untuk pesanan | Semua e-ticket diterbitkan satu kali untuk pesanan tersebut. Pengulangan notifikasi mengembalikan hasil penerbitan semula. |
| Pembayaran pesanan dua e-ticket berhasil sebelum tenggat. Saat notifikasi pertama diterima, reservasi asal sudah dilepas dan kedua kuota serta kedua identitas tersedia | Core mencadangkan kembali kedua tempat dan identitas dalam satu transaksi dan menerbitkan dua e-ticket satu kali. Notifikasi berikutnya merujuk pada penerbitan yang sama. |
| Pesanan dua tiket dibayar pukul 14.14 sebelum tenggat 14.15. Saat konfirmasi tiba pukul 14.20, reservasi asal sudah dilepas dan kuota cukup, tetapi satu identitas ada pada reservasi lain sampai 14.31. Notifikasi diulang pukul 14.25. Reservasi lain kedaluwarsa tanpa pembayaran | Pesanan asal menunggu dengan tenggat reservasi lain tetap 14.31. Setelah klaim dilepas dan kedua tempat serta kedua identitas dapat dialokasikan kembali, terbitkan dua e-ticket untuk pesanan asal satu kali. |
| Pembayaran tepat waktu Rp210.000 termasuk biaya layanan Rp10.000 baru terkonfirmasi setelah reservasi asal dilepas. Kuota masih ada. Untuk Ticket Holder yang sama, e-ticket pesanan lain sudah terbit atau terbit saat pesanan asal menunggu | Pertahankan e-ticket tersebut dan ajukan satu refund Rp210.000 kepada pembayar pesanan asal. Notifikasi ulang dan pemeriksaan kedaluwarsa merujuk pada refund yang sama. |
| Reservasi yang menghalangi pesanan dua Ticket Holder sudah dilepas. Saat alokasi ulang, hanya satu dari dua tempat atau identitas yang dapat dialokasikan | Pesanan asal menerbitkan 0 tiket. Ajukan satu refund sebesar seluruh pembayaran termasuk biaya layanan. |
| Satu webhook dikirim dua kali, lalu muncul transaksi sukses kedua dengan referensi berbeda | Webhook ulangan idempoten. Dua penerimaan riil dicatat, order dipenuhi sekali, dan kelebihan yang sesuai otomatis diajukan refund sekali. Ketidakcocokan data masuk review. |
| Ticket Holder datang sendiri, tanpa akun, dan dua loket mencoba menukar tiket yang sama | Loket mencocokkan nama, jenis dan nomor identitas, serta negara penerbit jika menggunakan paspor. Ketidakcocokan menolak penukaran. Hanya satu transaksi dapat menautkan gelang aktif dan menandai tiket sudah ditukar. |
| Peserta menunjukkan dokumen fisik asli atau identitas digital resmi pada penukaran e-ticket dan pada penggantian gelang | Uji kedua bentuk bukti pada masing-masing alur. Petugas menerima dokumen fisik asli yang datanya cocok. Untuk identitas digital resmi, petugas juga berhasil memeriksa keasliannya melalui layanan penerbit sebelum melanjutkan. |
| Petugas memeriksa identitas saat penukaran tiket dan penggantian gelang. Uji juga pembaruan paspor melalui kedua jalur bukti, untuk pemeriksaan yang berhasil dan yang gagal | Setiap catatan memuat referensi e-ticket, jenis bukti, hasil, petugas, dan waktu. Hasil dapat ditelusuri melalui referensi tiket. Catatan pemeriksaan, lampiran kasus, dan log tidak memuat salinan dokumen atau nomor identitas lengkap, termasuk saat supervisor meninjau hasilnya. |
| Activity resmi selesai pukul 21.00. Loket terakhir masih melayani sampai pukul 21.15. Peserta pernah memperbarui paspor dan tiketnya bebas dari kasus yang memerlukan nomor lengkap | Pukul 21.00 layanan loket masih berjalan. Segera setelah layanan berakhir pukul 21.15, nomor lengkap paspor lama dan baru dihapus dari data operasional e-ticket. Saat peserta melapor keesokan harinya, petugas dapat menelusuri hasil pemeriksaan lewat referensi e-ticket. |
| Activity resmi dibatalkan sebelum loket dibuka dan seluruh layanan loket untuk Activity itu berakhir. Satu tiket menggunakan NIK dan bebas dari kasus yang memerlukan nomor lengkap. Tiket lain di Activity itu sedang disengketakan. Pemberitahuan pembatalan diulang | Core segera menghapus NIK pada tiket pertama. Sengketa pada tiket lain tidak menunda penghapusan itu. Pengulangan menghasilkan keadaan yang sama dan referensi tiket tetap bisa dipakai untuk tindak lanjut. |
| Activity resmi selesai pada 1 Juni pukul 20.00 dan layanan loket berakhir pukul 20.15 di zona waktu Activity. Tiket bebas dari kasus terbuka. Petugas menelusuri catatan pada 1 Juli pukul 20.14 | Nomor identitas lengkap sudah dihapus sejak 1 Juni pukul 20.15. Catatan pemeriksaan masih tersedia pukul 20.14 pada 1 Juli. Tepat pukul 20.15 masa 30 hari kalender berakhir dan catatan dihapus. Pembacaan semenit sebelumnya tidak memperpanjang tenggat. |
| Dua e-ticket dibeli bersama. Activity resmi selesai dan loket akan ditutup. Hanya tiket pertama yang disengketakan. Supervisor Activity dan petugas KEMXTRI dari kasus lain mencoba menunda penghapusan NIK. Petugas KEMXTRI yang ditugaskan kemudian menyetujui penundaan NIK tiket pertama sebelum penghapusan | Kedua permintaan awal ditolak. Persetujuan yang sah mencatat tiket pertama, kasus, jenis data, alasan, petugas dan waktu. NIK tiket kedua dihapus saat penutupan. NIK tiket pertama dihapus begitu pencocokan selesai, walaupun sengketa masih berjalan. Catatan loket kedua tiket mengikuti tenggat 30 hari. |
| Petugas KEMXTRI yang ditugaskan menyetujui penundaan khusus untuk catatan loket pada satu tiket. Nomor paspor lengkap sudah dihapus. Uji kebutuhan catatan yang berakhir pada hari ke-10 atau hari ke-35 setelah penutupan | Bila kebutuhan berakhir pada hari ke-10, hapus catatan pada tenggat semula, hari ke-30. Bila kebutuhan berakhir pada hari ke-35, segera hapus catatan saat itu. Persetujuan dan pemrosesan ulang tidak memulihkan nomor paspor. |
| Peserta hanya menunjukkan foto kartu atau tangkapan layar, atau layanan penerbit belum dapat memverifikasi bukti digital | Petugas menunggu bukti yang memenuhi syarat sebelum menyetujui penukaran, laporan kehilangan, atau penyerahan gelang pengganti. Percobaan ini mempertahankan status tiket, ikatan gelang, dan hak masuk. Peserta dapat menunjukkan dokumen fisik asli yang sesuai. |
| Permintaan mengganti nama kepada orang lain atau membetulkan salah ketik | Pengalihan ditolak. Koreksi untuk orang yang sama memerlukan petugas berwenang, verifikasi, pemeriksaan duplikasi, dan jejak audit. |

#### Refund sukarela dan pembelian ulang

| Skenario | Hasil yang diharapkan |
| --- | --- |
| Dua organizer menjual tiket untuk Activity berbeda pada periode kebijakan yang sama | Kedua checkout menampilkan kebijakan refund sukarela KEMXTRI yang sama. Dua permintaan dengan kondisi yang sama dinilai dengan syarat, tenggat, dan cara perhitungan refund yang sama. |
| E-ticket belum ditukar dan Activity dijadwalkan mulai Sabtu pukul 18.00 waktu setempat | Dengan kondisi lain yang sama, pengajuan Kamis pukul 18.00 memenuhi syarat waktu meskipun ditinjau sesudahnya. Pengajuan Kamis pukul 18.01 melewati batas 48 jam. |
| Dika menerima gelang empat hari sebelum acara. Pembeli mengajukan refund sukarela tiga hari sebelum acara dan gelang Dika belum pernah dipindai di gate | Core menolak pengajuan karena e-ticket sudah ditukar. Pembeli melihat alasan penolakan. Tidak ada instruksi refund ke penyedia pembayaran, dan hak akses gelang tetap mengikuti ketentuan Activity. |
| Refund sukarela disetujui untuk tiket seharga Rp250.000 dengan diskon Rp50.000 dan biaya layanan terpisah Rp10.000 | Dari pembayaran Rp210.000, pembeli menerima refund Rp200.000. Bila tiket dengan harga setelah diskon yang sama dibeli tanpa biaya layanan, pembayaran dan refund masing-masing Rp200.000. |
| Rina mengajukan refund tepat waktu untuk satu dari tiga e-ticket. Tiket Dika belum ditukar, pembayarannya terverifikasi dan cocok, harga setelah diskon Rp200.000, serta belum ada refund untuk tiket itu | Core menyetujui otomatis, mencabut QR Dika, dan mengajukan refund Rp200.000 sekali meski request diulang. Dua tiket lain tetap berlaku. Sebelum konfirmasi sukses dari penyedia, pembeli melihat pengembalian sedang diproses. Setelah konfirmasi sukses, status menjadi dana dikembalikan. |
| Data pembayaran untuk satu tiket dalam pesanan rombongan berbeda dari pesanan saat pembeli mengajukan refund tepat waktu | Permintaan masuk pemeriksaan tim keuangan dan penukaran tiket itu ditahan. Dua loket yang memindainya sama-sama melihat status pemeriksaan. Tiket peserta lain yang memenuhi syarat masih dapat ditukar. |
| Tim keuangan menyelesaikan pemeriksaan refund atas tiket yang ditahan | Jika disetujui, QR dicabut dan hanya satu instruksi refund dikirim meski keputusan diulang. Jika ditolak, tiket yang masih berlaku dapat ditukar kembali. Untuk tiket yang telah kedaluwarsa atau dicabut karena alasan lain, loket tetap menolak penukaran. |
| E-ticket belum ditukar, pembatalan disetujui, refund selesai, QR lama dicabut dan penjualan Activity masih terbuka | Ticket Holder dapat memesan lagi atas nama sendiri jika kuota tersedia. Dua permintaan serentak hanya memperoleh satu reservasi aktif. Setelah pesanan baru dibayar, loket menerima QR baru yang sah dan menolak QR lama. Riwayat refund lama tersimpan, dan notifikasi refund berulang tidak melepas klaim pesanan baru. |

#### Gate dan akses zona

| Skenario | Hasil yang diharapkan |
| --- | --- |
| QR e-ticket, gelang aktif tanpa ikatan, dan dua gate masuk yang secara serentak memindai gelang dengan satu hak masuk | Hanya gelang dengan ikatan dan grant yang sesuai dapat digunakan untuk masuk. Tepat satu check-in berhasil di antara kedua gate. Retry operasi yang berhasil mengembalikan hasil semula dan jumlah check-in tetap satu. Uji pencabutan pada scan berikutnya. |
| Pada satu Activity, 1.500 peserta masing-masing menukar satu e-ticket yang sah dan memindai gelangnya setelah penukaran. Jalankan kedua alur bersamaan pada laju total masing-masing 50 permintaan per menit selama 30 menit | Tercatat 1.500 penukaran dan 1.500 check-in, satu per peserta. Dari 1.500 permintaan pada tiap alur, sedikitnya 1.425 keputusan gate tampil dalam 1 detik dan sedikitnya 1.425 hasil konfirmasi loket tampil dalam 2 detik. Ukur dari perangkat petugas sesuai §20. |
| Pada jam puncak, gangguan layanan KEMXTRI menghentikan loket dan gate pukul 18.00. Dalam simulasi pemulihan, cadangan terakhir mendahului beberapa penukaran dan check-in yang sudah dikonfirmasi Core | Paling lambat pukul 18.05, perangkat loket menerima konfirmasi penukaran yang sah dan perangkat gate menerima keputusan akses yang sah. Cocokkan seluruh operasi yang sudah dikonfirmasi sebelum gangguan dengan hasil setelah pemulihan. Semua ikatan tiket–gelang dan hak masuk yang sudah terpakai tercatat. Jika salah satu alur melewati lima menit atau satu transaksi terkonfirmasi hilang, uji gagal. |
| Koneksi terputus sebelum perangkat menerima hasil. Untuk loket dan gate, uji permintaan yang sudah tersimpan di Core dan permintaan yang belum sampai. Setelah layanan pulih, perangkat mengirim ulang ID operasi yang sama | Selama menunggu, perangkat menahan penyerahan gelang atau izin masuk terkait. Operasi yang telah tersimpan mengembalikan hasil semula. Untuk operasi yang belum diproses, Core memeriksa syarat tiket dan gelang lalu mencatat satu hasil. Setiap penukaran atau check-in yang berhasil tercatat satu kali. |
| Pengunjung Reguler atau VIP sudah masuk, lalu keluar dari venue dan mencoba masuk lagi melalui pintu yang sama atau pintu lain | Scan masuk baru ditolak dengan alasan sudah masuk, baik ada maupun tanpa catatan check-out. Hak akses ke zona internal diperiksa terpisah dari hak masuk venue. |
| Tiket VIP yang dibeli memberi kunjungan berulang ke lounge selama jam akses. Peserta sudah check-in ke venue, keluar dari lounge ke area umum, lalu kembali | Kedua kunjungan lounge diizinkan dan tercatat. Tiket Reguler tanpa hak lounge dan pemindaian di luar periode akses ditolak. Hak masuk venue tetap terpakai. |
| Sebelum penjualan, organizer menetapkan dua kunjungan per tiket VIP untuk satu zona. Checkout menampilkan batas dua. Setelah pemakaian pertama, peserta mengganti gelang dan dua gate zona memproses dua kunjungan baru secara bersamaan | Gate membaca batas pada pembelian dan satu kunjungan tersisa pada e-ticket yang sama. Hanya satu kunjungan tambahan berhasil. Pengulangan ID operasi yang berhasil merujuk pada hasil itu, dan permintaan baru setelah batas habis ditolak. |
| Peserta VIP yang sudah check-in kehilangan gelang di dalam venue dan masih memiliki hak zona VIP. Identitas, ikatan tiket, dan check-in terverifikasi | QR lama dicabut dan ditolak di zona VIP. Satu gelang pengganti tertaut ke e-ticket semula meski laporan diproses ulang. Pemindaian gelang pengganti di zona VIP diterima selama haknya berlaku. Pintu masuk venue menolak gelang pengganti dengan alasan “sudah masuk”. |
| Pada fase benefit, peserta sudah menukar satu-satunya voucher minuman sebelum kehilangan gelang di dalam venue | Riwayat penukaran tetap melekat pada e-ticket. Pemindaian gelang pengganti untuk voucher yang sama ditolak karena jatahnya sudah terpakai. |
| Check-in Dika tercatat ketika pintu gagal terbuka, dan Dika masih berada di depan gate | Izin scan saja tidak memberi akses koreksi. Supervisor pada gate dan Activity yang tepat memverifikasi kejadian, mencatat alasan, dan memulihkan satu hak masuk. Scan awal serta koreksi bisa diaudit. Dua permintaan koreksi untuk check-in yang sama hanya memulihkan satu hak, dan satu scan masuk berikutnya dapat berhasil jika tiket serta gelang masih berlaku. |

#### Pencairan, pembatalan Activity dan pendanaan refund

| Skenario | Hasil yang diharapkan |
| --- | --- |
| Bagian organizer tersedia Rp10 juta dan dua permintaan pencairan masuk bersamaan | Total pencairan sebelum acara maksimal Rp3 juta. Jika sudah dicairkan Rp2 juta, tersedia maksimal Rp1 juta lagi selama dasar perhitungannya sama. Setelah petugas mengonfirmasi *Acara selesai* untuk Activity yang berjalan normal, gunakan sisa saldo yang memenuhi syarat sesuai §16.1. |
| Program dijadwalkan selesai pukul 21.00 dan baru berakhir pukul 21.20. Dasar plafon pencairan Rp10 juta, dan organizer sudah mencairkan Rp3 juta. Petugas yang ditunjuk memilih *Acara selesai* pukul 21.20 | Pukul 21.00 plafon 30% sudah terpakai. Pukul 21.20 Core mencatat waktu dan identitas petugas serta mengubah status Activity menjadi `COMPLETED`. Jika saldo bersih hasil rekonsiliasi Rp7 juta dan syarat pencairan terpenuhi, organizer dapat mengajukan pencairan hingga Rp7 juta. |
| Petugas yang hanya ditugaskan pada Activity lain mencoba memilih *Acara selesai*. Petugas yang berwenang kemudian mengonfirmasi dan mengulangi tindakan itu | Core menolak percobaan pertama. Konfirmasi yang sah menghasilkan satu catatan waktu dan identitas petugas pada Activity yang tepat. Pengulangan merujuk ke catatan yang sama. |
| Dua Activity milik organizer yang sama memiliki saldo tersedia. KEMXTRI meninjau refund karena Activity pertama dihentikan permanen. Organizer meminta pencairan baru dari keduanya | Pencairan baru dari Activity pertama tertunda selama peninjauan. Permintaan untuk Activity kedua dinilai menurut saldo, plafon, dan statusnya sendiri. |
| Saat peninjauan selesai, saldo Activity yang tersedia untuk dialokasikan Rp10 juta dan keputusan menetapkan total refund Rp4 juta. Belum ada dana yang disisihkan dan syarat pencairan lainnya terpenuhi | Core menyisihkan Rp4 juta sebelum membuka pencairan kembali. Saldo yang dapat dicairkan Rp6 juta, termasuk ketika permintaan pencairan tiba bersamaan dengan finalisasi keputusan. Pengulangan keputusan tetap menghasilkan satu alokasi Rp4 juta. |
| Gate dibuka pukul 17.00, jadwal mulai pukul 18.00, dan kegiatan baru dimulai pukul 18.30. Petugas yang ditunjuk menekan *Mulai acara* saat itu | Core mencatat pukul 18.30 dan identitas petugas sebagai acuan yang langsung berlaku untuk refund pembatalan. Jika tindakan diulang, waktu dan identitas pada catatan pertama tetap menjadi acuan. |
| Jadwal mulai pukul 18.00 sudah lewat dan gate sudah dibuka. Pukul 18.10 organizer mengonfirmasi pembatalan sebelum kegiatan sempat dimulai | KEMXTRI memulai refund otomatis untuk e-ticket lunas. Waktu mulai aktual masih kosong karena acara batal sebelum dimulai. |
| Waktu mulai aktual yang dicatat petugas organizer dipersengketakan | Tim KEMXTRI dapat menelusuri Activity, waktu, dan identitas petugas pada catatan awal serta mencatat hasil pemeriksaan sengketa. |
| Organizer membatalkan Activity sebelum acara dimulai. Harga tiket Rp250.000 mendapat diskon Rp50.000 dan dikenai biaya layanan Rp10.000. E-ticket sudah lunas dan belum ditukar | Pembeli sudah membayar Rp210.000. Refund e-ticket adalah Rp200.000 sesuai harga setelah diskon, dan biaya layanan Rp10.000 tetap dikenakan. |
| Satu pesanan berisi tiga e-ticket lunas seharga Rp200.000 per tiket setelah diskon, ditambah biaya layanan. Saat organizer membatalkan Activity sebelum acara dimulai, tiket pertama belum ditukar, pemegang tiket kedua sudah mengambil gelang, dan pemegang tiket ketiga sudah masuk venue | KEMXTRI otomatis memulai refund Rp200.000 untuk setiap e-ticket, total Rp600.000. Biaya layanan tetap dikenakan. Check-in peserta ketiga tetap tercatat sebagai penggunaan hak masuk. |
| Pembatalan Activity sebelum acara dimulai sudah dikonfirmasi. Pembeli tidak mengajukan refund. Proses berhenti setelah mencatat sebagian tiket, lalu konfirmasi pembatalan diproses ulang | KEMXTRI melanjutkan pencatatan untuk seluruh e-ticket yang memenuhi syarat dan memberi tahu pembeli. Satu e-ticket hanya mendapat satu pengembalian harga tiket, termasuk bila refund untuk tiket itu sudah diproses dari pengajuan sukarela. |
| Sebelum organizer membatalkan Activity, gelang peserta sempat dipindai tetapi pintu gagal terbuka. Supervisor telah mengoreksi check-in, dan peserta belum masuk saat acara dibatalkan sebelum dimulai | Refund otomatis mencakup e-ticket lunas itu satu kali. Riwayat akses menyimpan pemindaian awal dan koreksi supervisor. |
| Acara berdurasi 120 menit dihentikan permanen setelah 60 menit. Penampil utama belum tampil. Setelah meninjau laporan program dari organizer, KEMXTRI menetapkan refund 60%. Harga tiket setelah diskon Rp200.000 | Pembeli menerima penjelasan atas keputusan 60% dan nominal Rp120.000. Pemrosesan ulang keputusan merujuk ke refund e-ticket yang sama. |
| Konser dihentikan setelah pertunjukan utama selesai. Reguler mencakup pertunjukan utama, sedangkan VIP juga mencakup sesi temu artis yang batal. Pada peninjauan Activity ini, KEMXTRI menetapkan 0% untuk Reguler dan 40% untuk VIP. Dua tiket VIP dengan hak yang sama dibayar Rp500.000 dan Rp400.000 setelah diskon | Pembeli Reguler mendapat penjelasan dan nominal Rp0. Kedua tiket VIP memakai persentase 40% sehingga nominal refund masing-masing Rp200.000 dan Rp160.000. Alasan keputusan VIP merujuk pada sesi temu artis yang dijanjikan saat pembelian. |
| Rincian program pada katalog jenis tiket telah diperbarui ketika KEMXTRI meninjau penghentian acara | Peninjau dapat menelusuri rincian program yang ditampilkan saat tiket itu dibeli dan memakai hak tersebut untuk menentukan persentase refund. |
| Pada dua Activity yang dihentikan permanen setelah dimulai, peninjauan menghasilkan keputusan 0% untuk Activity pertama dan 100% untuk Activity kedua. Harga tiket masing-masing Rp200.000 setelah diskon | Pembeli tiket pertama mendapat penjelasan dengan nominal Rp0 dan tidak ada instruksi pengembalian ke penyedia. Pembeli tiket kedua mendapat penjelasan dan refund harga tiket Rp200.000. |
| Pemberitahuan kekurangan dana refund Rp3 juta dikirim kepada organizer pada Jumat pukul 15.00. Hari kerja Senin–Jumat tanpa hari libur. Organizer menerima pengingat pada Senin pukul 09.00 | Tenggat setor Rp3 juta adalah Senin pukul 15.00. Pengingat merujuk ke waktu jatuh tempo yang sama. Jika Senin merupakan hari libur dalam kalender yang dipakai dan Selasa hari kerja, tenggat untuk pemberitahuan Jumat itu adalah Selasa pukul 15.00. |
| Tenggat setoran pukul 15.00. Penyedia memverifikasi transfer untuk seluruh kekurangan berhasil pukul 14.55. Dana baru tersedia di saldo Activity pukul 15.10, dan saldo sebelumnya belum cukup untuk tiket terdepan | Setoran tepat waktu dengan sisa kewajiban setor Rp0. Refund yang memerlukan dana itu tetap berstatus menunggu pendanaan sampai pukul 15.10. Setelah saldo tersedia, Core mendanai refund sesuai urutan pelunasan tiket. |
| Kekurangan Rp3 juta jatuh tempo pukul 15.00. Penyedia memverifikasi dua transfer berhasil, Rp1 juta pukul 14.55 dan Rp2 juta pukul 15.05 | Saat tenggat, Rp1 juta telah disetor tepat waktu dan sisa Rp2 juta dipenuhi lewat tenggat. Setiap transfer menambah dana untuk refund satu kali ketika tersedia di saldo Activity. |
| Tenggat setoran Rp3 juta telah lewat. Rekonsiliasi pukul 15.05 memastikan organizer baru menyetor Rp1 juta. Hasil rekonsiliasi yang sama diproses dua kali | Organizer segera diberi tahu sisa Rp2 juta. Tim keuangan KEMXTRI langsung menerima satu kasus untuk menindaklanjuti Rp2 juta pada Activity tersebut. Pengulangan merujuk ke catatan pemberitahuan dan kasus yang sama. |
| Sepuluh e-ticket masing-masing disetujui refund Rp1 juta. Dana refund Activity yang tersedia Rp7 juta, lalu organizer menyetor Rp3 juta | Seluruh kewajiban Rp10 juta dicatat dan pembeli diberi tahu. KEMXTRI mengirim tujuh permintaan masing-masing Rp1 juta ke penyedia, sedangkan tiga tiket berstatus menunggu pendanaan. Setelah dana setoran tersedia di saldo Activity, KEMXTRI mengirim tiga refund sisanya. |
| Dalam satu Activity, tiga e-ticket lunas pukul 09.00, 09.05, dan 09.10 menurut transaksi asal. Notifikasi pembayaran untuk tiket pukul 09.00 tiba paling akhir. Ketiga refund telah disetujui dengan nominal berturut-turut Rp500.000, Rp250.000, dan Rp250.000. Dana tersedia Rp500.000 | Core mengalokasikan Rp500.000 untuk tiket yang lunas pukul 09.00 dan mengirim satu permintaan refund untuk tiket itu. Dua tiket lainnya berstatus menunggu pendanaan. |
| Dua e-ticket dari satu pembayaran memiliki nomor urut penerbitan 41 dan 42. Refund yang disetujui masing-masing Rp500.000 dan Rp200.000. Saldo Activity Rp300.000, lalu setoran tambahan Rp200.000 tersedia. Proses alokasi diulang | Kedua tiket menunggu saat saldo Rp300.000. Setelah dana tambahan tersedia, Core mendanai tiket 41 dan mengirim satu refund Rp500.000. Saldo tersisa Rp0 dan tiket 42 masih menunggu. Pengulangan merujuk ke alokasi dan refund yang sama. |
| Dua pembayaran berbeda dalam satu Activity tercatat lunas pada waktu yang identik. Refund Rp500.000 untuk tiket bernomor urut 52 disetujui lebih dahulu daripada refund Rp200.000 untuk tiket 51. Dana Rp300.000 tersedia setelah keduanya disetujui | Core mendanai tiket 51 lebih dahulu dan mengirim satu refund Rp200.000. Sisa Rp100.000 disimpan untuk tiket 52 yang masih menunggu pendanaan. |
| Kanal hanya mampu memproses satu refund per transaksi. Seluruh skenario tiket tunggal telah lulus, termasuk refund sebagian nominal pembayaran. Pembeli memilih kanal itu untuk satu tiket lalu menambah tiket jenis lain sebelum membayar | Kanal tersedia saat jumlah tiket satu dan hilang dari pilihan saat jumlah menjadi dua. Core menolak pilihan kanal lama sebelum menerbitkan instruksi bayar. Jika tidak ada kanal rombongan yang memenuhi syarat, checkout memberi tahu pembeli dan melepas alokasi persiapan. Uji juga kanal yang gagal pada skenario refund tiket tunggal. Kanal tersebut tidak ditawarkan untuk tiket tunggal. |
| Dalam uji kanal untuk pesanan rombongan, tiga e-ticket dibayar sekaligus. Dua refund untuk tiket berbeda disetujui dan didanai pada hari berbeda. Permintaan untuk tiket kedua dikirim ulang | Kedua refund berhasil terhadap pembayaran yang sama. Setiap nominal dan hasil dapat dicocokkan dengan e-ticket masing-masing. Pengulangan merujuk ke refund kedua yang sama dan e-ticket ketiga tetap sah. |
| Refund yang disetujui untuk satu e-ticket Rp400.000. Dana refund yang belum dialokasikan Rp300.000. Konfirmasi ketersediaan dana untuk setoran Rp100.000 yang sama diterima dua kali | Pada saldo Rp300.000, tiket tetap menunggu pendanaan. Saat dana setoran tersedia, saldo bertambah Rp100.000 satu kali. Core mengalokasikan Rp400.000 dan mengirim satu refund untuk tiket tersebut. |

Uji POS, konsumsi benefit serentak, dan konflik offline dijalankan bersama fase fitur masing-masing.

## 22. Implementation roadmap and acceptance criteria

**Batas rilis pertama adalah Fase 06.** Pilot mencakup satu alur utuh dari pesanan gelang sampai pemeriksaan pengunjung di gate, serta alur keuangan minimum untuk penjualan tiket sungguhan. Fase menunjukkan urutan dependensi. Bangun dan uji tiap alur dari antarmuka pengguna hingga hasil di backend.

| Phase | Scope | Exit criteria |
| --- | --- | --- |
| 01 - Foundation | Workspaces, Core API/Worker, PostgreSQL, UI/SDK, identity, audit | Lingkungan lokal dapat direproduksi. Sesi, isolasi tenant, dan pemeriksaan MFA untuk akses wajib diuji. |
| 02 - Organizer & Activities | Akun pembeli, pengajuan organizer, Console dasar, draf Activity | Satu User dapat mengelola beberapa organizer. Uji tenggat setiap putaran, draf privat, pembatasan saat ditinjau, dan publikasi setelah persetujuan. Satu banding pada pengajuan yang ditolak diputus oleh petugas lain dalam tiga hari kerja sejak banding lengkap diterima. Riwayat kedua keputusan dapat ditelusuri. |
| 03 - Wristband Commerce | Catalog, checkout, editor, quote Biteship, pembayaran Xendit | Harga, ongkir, template, desain, dan kuantitas tercatat. Untuk item ber-QR, kapasitas UID dicadangkan sebelum tagihan. Jika notifikasi terlambat untuk pembayaran tepat waktu, pertahankan harga dan ongkir tagihan asal. Pada pembayaran tepat waktu atau pembayaran setelah tenggat dengan tarif asal yang masih berlaku, cadangkan kembali seluruh kapasitas yang telah dilepas atau refund penuh termasuk ongkir jika kapasitas kurang. Uji perubahan harga per item dan ongkir setelah tenggat, baik secara terpisah maupun bersamaan, sesuai §12.2. Jika satu ruang UID kurang setelah tenggat, tutup seluruh pesanan dengan 0 UID dan satu refund penuh termasuk ongkir, apa pun perubahan harga atau ongkir. Uji checkout baru pada tarif dan kapasitas saat organizer memilih memesan lagi. Untuk pesanan tanpa QR atau pesanan dengan seluruh UID tersedia, uji dua hasil perubahan tarif. Kenaikan satu komponen menghasilkan refund penuh dan tawaran checkout baru meskipun total tetap atau turun. Jika hanya ada penurunan, pesanan asal berlanjut dengan satu refund sebesar jumlah penurunan harga tiap item sesuai kuantitas ditambah penurunan ongkir. Organizer dapat membatalkan seluruh pesanan lunas selama belum ada item yang mulai diproduksi dan memperoleh refund penuh termasuk ongkir, meski desain sudah ditinjau. Untuk item yang dibatalkan sebelum produksi, refund mencakup sisa harga item dan selisih ongkir yang masih terutang, dengan potongan peninjauan desain Rp0. Pemenuhan satu kali dan penanganan pembayaran ganda teruji. |
| 04 - Production & Fulfillment | Batch/UID, registry minimum, CSV, Studio, review, booking/tracking Biteship, challenge Resend | Versi aset tepat, aturan approval dan reprint dipatuhi. Per kiriman, catat jumlah diterima dan layak per item. Catat nomor surat jalan dan selisih per item jika jumlah kurang, serta jumlah terdampak dan foto contoh untuk tiap jenis kerusakan. Jika UID yang hilang belum diketahui, cocokkan hasil pindai dengan daftar UID kiriman. Tim pemenuhan menyetujui jumlah susulan atau pengganti sebelum dikirim dan menentukan gelang rusak yang dikembalikan atau dimusnahkan di lokasi. Untuk gelang ber-QR yang hilang dalam pengiriman atau tiba rusak, persetujuan penggantian mencabut UID lama secara permanen. Setiap pengganti mendapat UID baru. KEMXTRI menanggung biaya gelang dan ongkir untuk kekurangan atau kerusakan sebelum penerimaan. Untuk unit yang diterima layak lalu rusak selama penyimpanan, organizer menanggung biaya gelang pengganti dan unit rusak dikeluarkan dari stok siap tukar. Batch dari item yang tetap dipesan aktif sekali setelah petugas yang ditunjuk mengonfirmasi penerimaan lengkap dan layak. Batch dari item yang dibatalkan tetap dicabut. |
| 05 - Ticket Marketplace | Main, penjual organizer, reservasi dan Ticket Holder, e-ticket dan registry, pembayaran, refund dan saldo/pencairan per Activity | Login pembeli, 15 menit semua metode, reservasi unik, penerbitan seluruh pesanan, refund surplus, refund penuh saat konfirmasi terlambat dan kuota habis, batas 30%, penundaan pencairan selama peninjauan, dan pengiriman refund bertahap per e-ticket sesuai urutan pelunasan saat dana kurang diuji. Untuk waktu pelunasan identik, uji prioritas nomor urut penerbitan terkecil dalam Activity. Jika pembayaran tepat waktu dan identitas berbenturan, uji penantian selama sisa masa reservasi lain, penerbitan seluruh pesanan saat alokasi ulang berhasil, serta satu refund penuh termasuk biaya layanan jika identitas sudah bertiket atau alokasi ulang gagal. Checkout menampilkan dan menyimpan hak, periode dan batas kunjungan zona yang dibeli serta satu tarif kehilangan gelang per Activity yang berlaku sebelum dan sesudah check-in. Verifikasi aliran dana dan hasil uji refund per kanal sebelum penjualan riil. Uji pilihan kanal saat jumlah tiket berubah serta pemeriksaan kelayakan sebelum instruksi pembayaran terbit (§13.2). |
| 06 - Loket & Gate Access | Team, assignment loket dan gate, verifikasi identitas, ikatan tiket dengan gelang, aturan akses | Loket dapat dibuka sesuai stok siap tukar. Setiap Ticket Holder menukar tiket satu kali. Uji kedua cara pembaruan paspor pada §13.2 serta penolakan jika acuan baru sudah dipakai di Activity yang sama. Periksa isi catatan pemeriksaan loket dan pastikan dokumen identitas peserta hanya diperlihatkan. Uji tenggat penghapusan nomor lengkap dan catatan loket, kewenangan petugas yang ditugaskan pada sengketa, serta pelepasan penundaan per tiket dan jenis data (§19). Verifikasi laporan gelang rusak sebelum masuk venue memblokir QR lama sementara. Uji penolakan di gate, pelepasan blokir saat pengajuan ditolak, dan pencabutan saat penggantian yang disetujui Supervisor Activity dilaksanakan. Peserta membayar Rp0 saat menyerahkan gelang rusak untuk penggantian yang disetujui sebelum masuk atau di loket dalam venue setelah check-in. Pada penggantian setelah check-in, organizer menanggung biaya gelang dan hak masuk peserta tetap terpakai. Untuk gelang yang hilang sebelum masuk atau saat peserta masih di dalam venue, semua loket menggunakan tarif Activity yang sama seperti saat pembelian. QR gelang hilang dicabut permanen setelah verifikasi, termasuk saat stok kosong. Untuk kehilangan sebelum masuk, peserta membayar tarif di atas Rp0 saat gelang pengganti siap diserahkan dan tetap memiliki satu hak masuk. Setelah check-in, penggantian di dalam venue mempertahankan pemakaian hak masuk dan hanya memberi akses ke hak yang tersisa. Setiap tiket mengizinkan satu kali masuk ke venue untuk semua jenis tiket, di seluruh pintu masuk. Gate zona menggunakan aturan per jenis tiket yang disimpan saat pembelian. Uji kunjungan berulang, batas bersama antar-gate zona, pengulangan ID operasi, penggantian gelang, pencabutan, dan alur menyeluruh pada §21.2. Verifikasi beban puncak dan waktu respons masing-masing alur. Simulasikan gangguan saat jam puncak dan buktikan kedua alur pulih dalam lima menit dengan nol kehilangan penukaran dan check-in yang sudah dikonfirmasi Core (§20). |
| 07 - Redemption | Benefit/voucher, redemption points, consume/reversal | Eligible benefit redeemed once or within limit. Audit and conflict tests pass. |
| 08 - POS | Outlet, terminal, cashier session, sales, payment/refund | Scoped staff completes sale. Totals and reconciliation match. Retry does not duplicate sale. |
| 09 - Advanced Operations | Offline sync, reporting lanjutan, otomasi settlement lanjutan, scale | Kebijakan offline, rekonsiliasi, dan sasaran operasi untuk fitur lanjutan diuji. |

Registry minimum dibutuhkan saat nomor gelang dan credential tiket diterbitkan. Antarmuka serta kebijakan pengecekan gate menyusul pada Fase 06. Bangun audit, otorisasi, serta pelaporan keuangan minimum bersamaan dengan fitur yang menghasilkan transaksi.

## 23. Open decisions and risks

### 23.1 Ringkasan audit

Kesebelas keputusan wawancara lanjutan untuk pilot tercantum pada alur produk terkait. Tabel ini merujuk nomor pertanyaan dalam wawancara. Untuk menilai kesiapan pilot online, gunakan skenario Fase 01–06 pada §21.2 dan bukti yang tercantum di bawah.

| Sebelum | Keputusan wawancara lanjutan | Bukti atau keputusan yang diperlukan |
| --- | --- | --- |
| Mengumpulkan identitas dan rekening | **3–7.** Peserta menunjukkan paspor baru disertai paspor lama atau bukti resmi penerbit yang menghubungkan kedua nomor. Loket menyimpan catatan pemeriksaan. Untuk tiket tanpa kasus yang menunda penghapusan, nomor identitas lengkap dihapus setelah Activity dan layanan loket berakhir, sedangkan catatan loket disimpan 30 hari kalender. Hanya petugas KEMXTRI yang ditugaskan pada sengketa dapat menyetujui penundaan. Lihat §13.2 dan §19. | Tetapkan bukti pengajuan organizer, cara memverifikasi bukti penerbit dan rincian akses per peran. Uji kedua jalur pembaruan paspor, penghapusan per tiket, persetujuan dan pelepasan penundaan, isi catatan loket dan pembatasan akses pada gate. Lihat O-04, O-05, O-11 dan O-14. |
| Menerima pembayaran atau mencairkan dana | **1 dan 8.** Jika waktu pelunasan sama, tiket dengan nomor urut penerbitan terkecil didanai lebih dahulu. Pembelian rombongan hanya menggunakan kanal yang lulus uji beberapa refund terpisah dari pembayaran yang sama. Lihat §13.2 dan §16.1. | Dokumentasikan hasil uji kanal yang akan dipakai untuk tiap jumlah tiket yang ditawarkan. Verifikasi pengembalian pada hari berbeda dan pengulangan permintaan. Rekonsiliasi nominal, biaya dan pencairan per Activity. Lihat O-10 dan O-16. |
| Menerima pesanan gelang dan mencetak batch | **2 dan 9.** Untuk gelang tanpa QR yang dibayar lewat tenggat, kenaikan harga item atau ongkir menghasilkan refund penuh dan tawaran checkout baru. Jika hanya ada penurunan, pesanan berlanjut dengan refund selisih. Untuk gelang ber-QR yang dibayar lewat tenggat, kekurangan UID menghasilkan refund penuh termasuk ongkir pada semua kondisi tarif. Lihat §12.2. | Uji batas kapasitas saat harga atau ongkir berubah serta pemesanan ulang pada kuantitas baru. Cocokkan pratinjau, CSV dan hasil cetak pada printer yang dipakai, termasuk keterbacaan QR dan batas nomor. Lihat O-06 dan O-07. |
| Membuka loket dan gate saat pilot | **10 dan 11.** Beban puncak satu Activity adalah 1.500 peserta dalam 30 menit. Sedikitnya 95% keputusan gate tampil dalam 1 detik dan 95% konfirmasi loket dalam 2 detik. Kedua alur harus pulih dalam 5 menit dengan nol kehilangan penukaran dan check-in yang sudah dikonfirmasi Core (§20). | Ukur di perangkat saat kedua alur berjalan bersamaan. Uji pemindaian serentak di dua gate, putusnya koneksi sebelum jawaban diterima, dan pemulihan dari cadangan. Cocokkan waktu pulih serta hasil transaksi dengan target. Lihat O-15. |

### 23.2 Daftar keputusan terbuka

Tabel ini mencatat hal yang masih terbuka setelah wawancara. Penanggung jawab dan fase di bawah merupakan usulan untuk tindak lanjut. Keputusan O-09 tentang pemeriksaan kiriman dan penanganan gelang yang tiba rusak sudah tercantum di §12.7, dengan skenario uji di §21.2.

| ID | Keputusan yang masih diperlukan | Penanggung jawab usulan | Paling lambat sebelum |
| --- | --- | --- | --- |
| O-01 | Konfirmasi nama `main` untuk aplikasi publik. | Produk | Scaffolding Fase 01 |
| O-02 | Evaluasi domain branding hanya bila ada kebutuhan migrasi dari host awal. | Produk dan platform | Perubahan domain |
| O-03 | Tetapkan pembagian tugas rinci Console/Studio dan petugas QC. | Operasi produksi | Pilot produksi Fase 04 |
| O-04 | Konfirmasi bukti verifikasi, detail formulir, kalender kerja/libur, zona waktu, dan jam layanan. | Verifikasi dan produk | Fase 02 |
| O-05 | Pilih implementasi OIDC, siklus sesi, metode MFA dan pemulihan untuk peran wajib. | Identity dan keamanan | Akses internal pertama |
| O-06 | Validasi dimensi/bleed, font, toleransi cetak, QR minimum dan format upload dengan fixture printer. | Studio dan produksi | Persetujuan template Fase 03 |
| O-07 | Tetapkan alfabet/padding prefix dan ruang keunikan. Uji benturan UID dan batas kapasitas. | Wristbands dan pembayaran | Pembayaran gelang Fase 03 |
| O-08 | Konfirmasi ongkir bila penggantian stok yang rusak selama penyimpanan memerlukan kiriman baru, serta status QR selama pengajuan kerusakan setelah check-in menunggu keputusan atau jika ditolak. Biaya gelang pengganti untuk stok dan peserta sudah diatur di §12.7 dan §13.2. | Produksi dan produk | Alur yang bersangkutan di Fase 04/06 |
| O-10 | Validasi kontrak provider, implementasi rekening/sub-account, biaya dan pembulatan bagian organizer, ketersediaan dana, kalender kerja dan zona waktu setoran, mekanisme penyetoran dan rekonsiliasi, serta penanganan sengketa. Untuk setiap kanal, verifikasi refund tiket tunggal dan, jika akan ditawarkan untuk rombongan, beberapa refund terpisah dari satu pembayaran sesuai §13.2 dan §16.1. | Keuangan dan integrasi | Penjualan tiket riil Fase 05 |
| O-11 | Tentukan layanan penerbit untuk verifikasi identitas digital di loket, cara memeriksa keaslian bukti resmi penerbit yang menghubungkan kedua nomor paspor sesuai §13.2, serta prosedur untuk ketidaksesuaian data lainnya. | Ticketing, produk dan privasi | Reservasi tiket riil Fase 05 |
| O-12 | Tetapkan pemilik produk, daftar harga dan stok untuk barang outlet POS. Konfirmasi pajak/fee, metode pembayaran, diskon, retur dan cash drawer. | Produk POS | Fase 08 |
| O-13 | Sebelum operasi offline, tentukan perangkat yang dipercaya, keputusan sementara yang diizinkan, dan cara menyelesaikan konflik saat sinkronisasi. Aturan kunjungan zona untuk rilis online tercantum di §13.5. | Operasi lapangan | Sebelum pilot offline terkait |
| O-14 | Lengkapi tujuan pemrosesan, rincian akses, masking, dan pemberitahuan bagi organizer, pembeli, dan Ticket Holder. Tetapkan retensi serta penghapusan untuk data lain yang belum diatur. Tenggat untuk nomor identitas dan catatan loket, penundaan oleh petugas KEMXTRI yang ditugaskan pada sengketa, serta berakhirnya penundaan tercantum di §19. | Privasi dan keamanan | Pengumpulan data nyata terkait |
| O-15 | Konfirmasi anggaran pilot. Buktikan beban puncak, waktu respons, waktu pemulihan maksimal 5 menit, dan nol kehilangan penukaran serta check-in terkonfirmasi sesuai §20. Catat hasil uji beban, simulasi gangguan dan pemulihan dari cadangan. | Operasi dan platform | Pilot terkait |
| O-16 | Konfirmasi versi, kontrak, kapabilitas produksi dan sandbox untuk setiap provider yang dipakai. | Tim integrasi | Rilis integrasi terkait |

Risiko yang perlu diukur dalam pilot mencakup pembayaran ganda, kuota atau klaim pemegang teralokasi dua kali, keterlambatan webhook, kekurangan gelang saat loket dibuka, duplikasi QR fisik, kebocoran identitas, dan pencairan yang melampaui saldo. Verifikasi hasil dengan skenario pada §21.2 serta fixture kontrak provider.

## 24. Architecture decision records

Create `docs/adr/` with one short ADR per consequential decision. Suggested filenames and status:

| ADR | Topic | Initial status |
| --- | --- | --- |
| `0001-monorepo.md` | Monorepo, separate web/native apps | Accepted direction |
| `0002-modular-monolith.md` | Multi-Crate Modular Monolith | Accepted direction |
| `0003-app-naming.md` | Main/Auth/Organizer/Team/Console/Studio/Core | Proposed baseline |
| `0004-domain-boundaries.md` | Module ownership and layering | Proposed |
| `0005-database-tenancy.md` | PostgreSQL, schema ownership, tenant isolation | Proposed |
| `0006-identity-sso.md` | SSO, native login and authorization | Proposed |
| `0007-api-contracts.md` | REST/OpenAPI and generated SDK | Proposed |
| `0008-outbox-worker.md` | Durable events, jobs and idempotency | Proposed |
| `0009-wristband-production.md` | Immutable design, UID, CSV, production | Proposed |
| `0010-batch-activation.md` | Receipt confirmation and six-digit challenge | Proposed |
| `0011-credential-entitlements.md` | Ticket/wristband registry and rights | Proposed |
| `0012-offline-policy.md` | Team online-first and future offline constraints | Proposed |
| `0013-provider-integrations.md` | Xendit, Biteship, Resend adapters and contracts | Proposed |
| `0014-repository-layout-erp-and-studio-crates.md` | Repository layout (R-01): ERP as Core modules, Studio crates in Core, crate renames | Accepted |

ADR template:

```markdown
# ADR NNNN: Decision title

- Status: Proposed / Accepted / Superseded
- Date: YYYY-MM-DD
- Owner: Team or role

## Context
## Decision
## Alternatives considered
## Consequences and trade-offs
## Validation / follow-up
```

## 25. Glossary

| Term | Meaning |
| --- | --- |
| User | Individual identity that authenticates |
| Organizer | Personal or organization tenant |
| Membership | Relationship between user and organizer |
| Assignment | Permission scope for activity, outlet, terminal, gate or redemption point |
| Activity | Organizer-owned event/activity and operational scope |
| Buyer | User yang masuk ke akun untuk memesan dan membayar. Satu pembeli dapat memesan bagi beberapa peserta berbeda. |
| Ticket Holder | Peserta bernama pada satu e-ticket dengan nama lengkap, jenis dan nomor identitas. Pemegang NIK memakai NIK. Acuan peserta tanpa NIK adalah nomor paspor beserta negara penerbit. Peserta dapat menukar tiket tanpa akun sendiri. |
| Ticket reservation | Klaim eksklusif atas kuota dan Ticket Holder pada satu Activity, selama 15 menit sejak instruksi pembayaran tersedia. |
| Ticket exchange | Pemeriksaan identitas di loket dan pengikatan satu e-ticket kepada satu gelang QR aktif. |
| Credential | Pengenal e-ticket untuk penukaran atau gelang terikat untuk keputusan akses gate. |
| Entitlement | Specific right, access or benefit associated with an eligible credential/holder |
| Order | Commercial transaction with immutable item snapshots |
| Batch | Production group of physical wristband units |
| Sequential Number | Human-readable incremental identifier within chosen scope |
| QR UID | Bounded identifier encoded in a QR payload |
| Production Manifest | Versioned metadata tying design, batch, units and exported assets |
| Receipt Confirmation | Petugas yang ditunjuk pada pesanan menggunakan kode enam digit untuk mengonfirmasi bahwa seluruh gelang diterima lengkap dan layak. |
| Activation | Pengaktifan batch yang layak setelah semua item yang tetap dipesan diterima lengkap dan dikonfirmasi. Pemeriksaan gate juga memerlukan ikatan dan hak peserta. |
| Outbox | Durable event record committed with authoritative state |
| Idempotency | Same logical operation can retry without duplicate business effect |
| Modular Monolith | One logical backend with explicit internal module boundaries |

---

**Baseline rilis pertama.** KEMXTRI menggunakan monorepo, aplikasi web dan native terpisah, serta Core berbentuk multi-crate modular monolith. Xendit, Biteship, dan Resend adalah provider yang dipilih. Kesiapan pilot mengacu pada alur Fase 01–06, hasil uji pada §21.2, serta penyelesaian keputusan operasional terkait pada §23.
