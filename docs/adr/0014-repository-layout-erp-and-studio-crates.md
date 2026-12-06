# ADR 0014 · Layout repositori R-01: ERP sebagai modul Core dan crate Studio di Core

| Status | Tanggal | Pemilik tindak lanjut |
| --- | --- | --- |
| Accepted | 2026-12-06 | Engineering dan platform |

## Konteks

Sebelum R-01, kode Rust berada di `crates/` (kernel, postgres, modul ERP, crate Studio) dan sebagian di `services/core`. Paket TypeScript memakai scope `@workspace` dengan duplikat (`packages/api-client` dan `packages/sdk/api-client`, `packages/session` dan `packages/sdk/auth-client`). Berkas deployment berada di `deploy/` dan dokumen di `docs/` tanpa pengelompokan. Pengguna meminta struktur yang sama dengan [KEMXTRI.md §5](../../KEMXTRI.md#5-monorepo-structure) dan keputusan produk mempertahankan ERP Console (partners, inventory, sales, purchasing, finance).

## Keputusan

1. **Core menjadi satu pohon Rust.** Semua crate server berada di `services/core`: `api`, `worker`, `modules/*`, `platform` (crate `kemxtri-postgres`) dan `shared-kernel` (crate `kemxtri-kernel`). `crates/` dihapus. Hanya `kemxtri-core-api` dan `kemxtri-core-worker` yang berganti nama menjadi `kemxtri-api` dan `kemxtri-worker`; nama crate lain tidak berubah agar kode yang sedang dikerjakan tetap valid.
2. **ERP adalah modul Core ditambah fitur Console.** `partners`, `inventory`, `sales`, `purchasing` dan `finance` berada di `services/core/modules`; layar ERP tetap menjadi fitur `apps/native/console/src/features`. KEMXTRI.md §3.5, §5.1, §6.2 dan §8 mencatatnya.
3. **Crate Studio berada di `services/core/modules`.** `engine`, `production`, `artwork`, `dataset`, `merge`, `export`, `projects` dan `project-file` dipakai oleh aplikasi Studio dan oleh impor berkas `.kemxtri` di Core API. Menaruhnya di `apps/native/studio` akan membuat server bergantung pada `apps/`, arah yang dilarang. Aplikasi native bergantung ke `services/core` lewat path dependency.
4. **Crate khusus native.** `kemxtri-desktop-session` (keychain, device id, URL server) hanya dipakai Console dan Studio, sehingga berada di `apps/native/shared/desktop-session`.
5. **Paket TypeScript.** Scope menjadi `@kemxtri`. `@kemxtri/api-client` memuat klien RPC (root export) dan klien OpenAPI (`./core`); `@kemxtri/auth-client` memuat helper web (root) dan kode sesi (`./session`, `./session/web`). `packages/ui` menjadi `packages/ui/components`, konfigurasi menjadi `packages/config/{eslint,typescript}`. Paket aplikasi bernama `@kemxtri/web-*` dan `@kemxtri/native-*`.
6. **Infra dan root.** `deploy/` menjadi `infra/{docker,proxy,deployment}`, compose lokal dan `.env.example` berada di root, `tests/fixtures` masuk `tests/contract/fixtures`. `docs/` dikelompokkan menjadi architecture, business, database, security, runbooks, serta evidence, fixtures dan reference untuk bukti tugas. `docs/superpowers` dihapus; riwayatnya tetap ada di git.

## Pilihan lain

- Menaruh crate Studio di `apps/native/studio/crates`: ditolak karena server akan bergantung pada aplikasi.
- Mengganti nama `kemxtri-kernel`, `kemxtri-postgres` dan `kemxtri-organizer` agar sama dengan direktori: ditolak untuk sekarang karena memaksa edit impor di hampir seluruh kode yang sedang dikerjakan. Dapat dilakukan nanti sebagai perubahan mekanis tersendiri.
- Memisahkan ERP menjadi layanan sendiri: tidak diperlukan; ERP tetap bagian dari modular monolith.

## Konsekuensi

Satu tempat untuk setiap jenis kode dan dokumen, dan dokumen sama dengan repositori. Cabang yang dibuat sebelum R-01 perlu di-rebase memakai [peta jalur](../architecture/R-01-PATH-MAP.md). Crate `organizer` akan berganti menjadi `organizers` saat fitur organizer F01 lengkap.

## Validasi dan tindak lanjut

`pnpm check`, `cargo test` untuk workspace server, build Console dan Studio, regenerasi binding IPC dan klien OpenAPI tanpa selisih (lihat peta jalur untuk hasil).

[§5](../../KEMXTRI.md#5-monorepo-structure) · [ADR 0001](0001-monorepo.md) · [Indeks dokumen](../README.md)
