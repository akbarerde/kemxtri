# Pembanding F01-04

| Antarmuka | Konsumen dan generator |
| --- | --- |
| `POST /api/v1/rpc/{command}` | Console dan Studio memakai paket `@workspace/api-client` dengan transport HTTP Tauri. `pnpm api:client` menghasilkan [`commands.gen.ts`](../../packages/sdk/api-client/src/rpc/commands.gen.ts) dari [registri RPC](../../services/core/api/src/rpc/mod.rs). |
| `GET /api/v1/events` | [Console](../../apps/native/console/src/lib/server-events.ts) memakai [klien SSE](../../packages/sdk/api-client/src/rpc/events.ts) dengan bearer yang sama untuk menyegarkan data setelah mutasi. |
| `/api/organizer/quote` | [Kalkulator Organizer](../../apps/web/organizer/src/components/price-calculator.tsx) memakai tipe dari [`protocol.gen.ts`](../../apps/web/organizer/src/lib/protocol.gen.ts). `pnpm organizer:types` menghasilkan tipe ini dari `kemxtri-organizer-core`. |
| IPC Tauri | `pnpm bindings` menjalankan kedua exporter Specta dan menghasilkan binding lokal [Console](../../apps/native/console/src/lib/ipc/bindings.ts) dan [Studio](../../apps/native/studio/src/lib/ipc/bindings.ts). |

Fixture RPC membutuhkan Node.js dan instance Hub atau Core pada `127.0.0.1:18084` dengan PostgreSQL 17+ serta direktori data sementara. Buat akun internal sintetis dengan `create-owner`, lalu masuk melalui `POST /api/auth/sign-in/email` tanpa header `Origin`. Simpan token hasilnya sebagai `F01_04_TOKEN` hanya di lingkungan proses penguji. Gunakan `F01_04_ORIGIN` bila port berbeda. Fixture menambah satu kategori dan satu item unik di database sementara.

```powershell
node --test tests/contract/f01-04-rpc-baseline.mjs
```

Pembanding mempertahankan status dan JSON RPC untuk `minStock: null`, nilai yang hilang, `minStock: 0`, pengulangan key pada input yang sama, serta request tanpa sesi. Ia juga memeriksa format error command tak terdaftar dan akses anonim SSE. Pada RPC lama, `X-Request-ID` yang dikirim fixture tidak dikembalikan. Format `application/problem+json` dan pasangan header `X-Request-ID` dengan `request_id` akan diperiksa pada resource Core.

Untuk menjalankan fixture dengan akun dan database baru, gunakan Docker dengan image `postgres:17` yang tersimpan di komputer dan path binary Core API. Runner menerbitkan port loopback, memakai direktori sementara, dan menutup kedua proses setelah pengujian.

```powershell
node tests/contract/run-f01-04.mjs target/debug/kemxtri-core-api.exe tests/contract/f01-04-rpc-baseline.mjs
```

Untuk uji resource quote, tambahkan `tests/contract/f01-04-quote.mjs` ke perintah tersebut dengan binary dari `cargo build --locked -p kemxtri-core-api`. Fixture menerbitkan tarif sintetis melalui RPC, membandingkan hasil quote lama dengan kedua URL resource, dan memeriksa Problem Details. `pnpm api:core` menghasilkan snapshot OpenAPI dari Rust dan SDK TypeScript dari snapshot itu.

## Bukti persiapan

| Build dan lingkungan | Penguji dan perintah | Hasil |
| --- | --- | --- |
| Baseline Hub `f33d853e9367`, Windows dan PostgreSQL 17.12 | Pengujian lokal 5 Desember 2026 dalam [rekaman pembanding F01-02](../../docs/business/TASKS.md#hasil-pembanding-f01-02) | Item dengan `minStock: null` menghasilkan `422 error.rpc.invalidArguments`. Item dengan `minStock: 0` berhasil. |
| Basis branch `a4ed0c1`, Windows 11 Pro 10.0.26300 dan Node.js 26.13.1 | Codex F01-04, `node --check tests/contract/f01-04-rpc-baseline.mjs` | Sintaks fixture lulus. Replay HTTP pada build terintegrasi masih menunggu F01-02 dan F01-03. |
| Binary debug Hub yang tersedia, SHA-256 `dc1059d144cb0338c7bdc5597d739b3f38b7f3a0595172efac200c5bda756363`, Windows 11 Pro dan PostgreSQL 17.12 dalam container loopback sementara | Codex F01-04, 5 Desember 2026, `pg_isready`, `postgres --version`, `kemxtri-server create-owner --email f01-04-owner@example.test --name "F01-04 Fixture Owner"`, `GET /api/health` | PostgreSQL siap dan akun sintetis dibuat. Hub gagal mencapai keadaan sehat dalam percobaan ini sehingga fixture RPC belum dijalankan. Commit asal binary belum terverifikasi. |
| Core API F01-02 pada basis `fca0e9ec`, SHA-256 binary debug `a9631100b6b8cfe8dde00fed654b68c3e5b4c57c65dab6d73c0ce14b4cd8b801`, Windows 11 Pro, Node.js 26.13.1, PostgreSQL 17.12 | Codex F01-04, 5 Desember 2026, `node tests/contract/run-f01-04.mjs <binary> tests/contract/f01-04-rpc-baseline.mjs` | 2 lulus. RPC menolak `null` dan nilai yang hilang dengan 422, menerima `0`, dan mengembalikan item yang sama saat key diputar ulang. Error 401/404 RPC dan SSE serta header request ID lama sesuai pembanding. Container uji sebelumnya berhasil dihapus saat Docker kembali merespons. |

## Bukti resource quote

| Build dan lingkungan | Penguji dan perintah | Hasil |
| --- | --- | --- |
| Diff F01-04 pada `fca0e9ec`, SHA-256 binary debug `f7ac4619b51b74fdc0735378ba9c43e238dbf9411e09760ac2598b380565481c`, Windows 11 Pro, Cargo 1.100.0, Node.js 26.13.1, PostgreSQL 17.12 | Codex F01-04, 5 Desember 2026, `cargo build --locked --offline -p kemxtri-core-api --bin kemxtri-core-api --example openapi` dan `node tests/contract/run-f01-04.mjs target/debug/kemxtri-core-api.exe tests/contract/f01-04-rpc-baseline.mjs tests/contract/f01-04-quote.mjs` | 3 lulus. Quote lama dan kedua URL baru menghasilkan Rp165.000. Input ditolak dengan 422, tarif yang belum terbit menghasilkan 404, dan `request_id` di setiap Problem Details sama dengan `X-Request-ID`. Replay RPC lama lulus pada build yang sama. |
| Snapshot [`core.v1.json`](../../contracts/openapi/core.v1.json) dan oasdiff CLI `v1.42.0` dalam container lokal dengan jaringan dinonaktifkan | Codex F01-04, 5 Desember 2026, `oasdiff breaking --fail-on WARN base.json revision.json` | Snapshot identik lulus. Salinan yang menghapus `POST /catalog/wristband-quotes` ditolak dengan exit code 1 dan `api-path-removed-without-deprecation`. |
| Diff F01-04 pada `fca0e9ec`, Windows 11 Pro, Cargo 1.100.0, Node.js 26.13.1, pnpm 11.25.0 | Codex F01-04, 5 Desember 2026, `pnpm api:core`, `pnpm --filter @workspace/core-api-client --filter organizer lint`, `pnpm --filter @workspace/core-api-client --filter organizer typecheck`, `pnpm --filter organizer build` | SHA-256 snapshot dan SDK identik setelah regenerasi. Lint, typecheck, build client dan build server Organizer lulus. |
| Diff F01-04 pada `fca0e9ec`, Windows 11 Pro, Cargo 1.100.0 | Codex F01-04, 5 Desember 2026, `pnpm api:client`, `pnpm organizer:types`, `cargo clippy --locked --offline -p kemxtri-core-api --all-targets --features client-types -- -D warnings`, `cargo fmt --all --check` | Keluaran generator RPC dan Organizer identik dengan file yang tercatat. Clippy dan pemeriksaan format Rust lulus. |

## Pemeriksaan setelah F01-03

Resource inventaris memakai pemeriksaan akun internal, transaksi audit, use case, dan notifikasi SSE yang sama dengan RPC `add_inventory_item`. Resource membutuhkan `Idempotency-Key`. Replay dengan key dan input yang sama berbagi hasil antartransport. Kedua jalur menolak perubahan input saat fingerprint tersedia. RPC tetap bisa memutar ulang hasil lama saat kolom fingerprint kosong. Console memakai RPC untuk retry yang sudah jatuh ke jalur RPC dan belum menerima hasil.

```powershell
node tests/contract/run-f01-04.mjs target/debug/kemxtri-core-api.exe tests/contract/f01-04-rpc-baseline.mjs tests/contract/f01-04-quote.mjs tests/contract/f01-04-inventory.mjs
```

Pada build dengan antrean durable F01-08, tambahkan `--worker <path-ke-kemxtri-core-worker>` agar fixture inventaris menerima notifikasi SSE dari Worker. Runner F01-08 meneruskan database kosong sintetis pada loopback melalui `F01_04_DATABASE_URL` dan menjalankan pembanding ini tanpa membuat container tambahan.

Untuk uji aplikasi, siapkan build Organizer (`pnpm --filter organizer build`), atur `F01_04_ORGANIZER_DIR` ke `apps/web/organizer/dist/client`, lalu tambahkan `--hold`. Runner menampilkan origin loopback dan lokasi file sesi sintetis. Buka `/products` dari origin tersebut dan arahkan `F01_04_SESSION_FILE` ke file sesi. Dari terminal kedua, jalankan perintah berikut dengan path instalasi `playwright-core` (pengujian lokal memakai 1.65.2).

```powershell
cargo run --locked -p kemxtri-desktop-session --example f01_04_fixture -- seed
node tests/contract/f01-04-console.cjs target/release/kemxtri-console.exe <playwright-core-dir>
cargo run --locked -p kemxtri-desktop-session --example f01_04_fixture -- clear
```

Harness membuka binary dari `pnpm console:build` dengan profil WebView2 sementara, mengisi formulir Inventaris serta mengirimkannya dari UI Console. Runner mencatat status, kode Problem Details, dan hasil perbandingan header dengan ID di body. Setelah pengujian, hentikan runner dengan Enter.

`node --test tests/contract/f01-04-console-retry.mjs tests/contract/f01-04-organizer-response.mjs` menguji kedua adapter SDK dengan respons sintetis. Jika body `201` kosong, JSON terpotong, atau stream gagal, pengiriman ulang Console memakai key yang sama dan menerima item yang sama. Organizer menampilkan pesan kalkulasi tidak tersedia bila respons `200` kosong atau nominal tidak lengkap. Workflow Windows menjalankan kedua pemeriksaan setelah generator.

| Lingkungan dan penguji | Hasil |
| --- | --- |
| Codex F01-04, 5 Desember 2026, basis `4c8683f`, Core API debug SHA-256 `4b8e9684f948844e72b22fedce84be99da2566fb41a6ffa3112db626f21f8818`, Windows 11 Pro, Node.js 26.13.1, PostgreSQL 17.12 loopback | Perintah fixture di atas lulus 5/5. Inventory mempertahankan `minStock: 0`, menolak `null` dan field yang hilang, mereplay hasil antartransport, dan menolak perubahan payload memakai key yang sama dalam dua urutan REST/RPC. Request serentak dengan key yang sama mengubah satu baris dan menghasilkan satu notifikasi SSE. Problem Details berisi request ID yang sama dengan header dan retry mendapat ID baru. |
| Codex F01-04, `pnpm --filter organizer build` pada basis `4c8683f`, tab browser T3 incognito | 100 gelang dengan QR dan nomor menampilkan Rp165.000 dari `POST /api/v1/catalog/wristband-quotes` (`200`). Pengiriman jumlah 1 dengan Enter mendapat `422`, menandai field jumlah sebagai tidak valid, dan menampilkan “Minimum pesanan bahan ini adalah 100 gelang.” bersama “Referensi permintaan [UUID tersamar]”. |
| Codex F01-04, 5 Desember 2026, `pnpm console:build` dan `node tests/contract/f01-04-console.cjs <binary> <playwright-core-dir>`, Console x64 0.1.0 SHA-256 `75bf1ec4be2985e136999dc4155e70d8fcd6c296707fd3da920b9b3d39c50e1f`, Windows 11 Pro, Tauri dan WebView2 dengan Playwright Core 1.65.2 | Lulus pada aplikasi Windows dengan profil sementara. Nilai pecahan menandai field dan menampilkan pesan bilangan bulat serta referensi permintaan. Proxy mencatat `422`, `error.inventory.wholeQuantity` dan `requestIdMatches: true`. Setelah diganti `0` dan dikirim lewat Enter, dialog menutup, item muncul, dan proxy mencatat `201` serta `requestIdPresent: true`. Sesi sintetis dan container dibersihkan. |
| Codex F01-04 pada PostgreSQL 17.12 terisolasi, `cargo test --locked --offline -p kemxtri-core-api --test f01_03_hub_data -- --ignored --exact prepare_legacy_copy` lalu `upgrade_legacy_copy` setelah `pg_dump` dan `pg_restore` | Kedua tahap lulus. Migrasi `system` v2 mempertahankan checksum data lama, termasuk hasil idempotensi sintetis sebelum tersedia kolom fingerprint. Pengulangan migrasi menghasilkan nol migrasi baru. |
| Codex F01-04 pada Windows 11 Pro, `pnpm bindings` | Exporter Console dan Studio lulus. Hasilnya identik dengan kedua file binding IPC di `master`. |
| Codex F01-04, Node.js 26.13.1, perintah fixture adapter SDK di atas | Lulus 6/6. Ketiga respons JSON `201` yang tak dapat dibaca menghasilkan error offline dan retry dengan key yang sama. Setelah fallback RPC menerima `200` dengan body `null`, retry tetap memakai RPC dan key yang sama. Organizer menolak quote `200` kosong dan nominal `null`, meneruskan quote valid, serta mempertahankan kode dan request ID untuk Problem Details `422`. |
| Codex F01-04, Cargo 1.100.0 dan pnpm 11.25.0, `pnpm api:core`, `pnpm api:client`, `pnpm organizer:types` dan `pnpm bindings` | Tipe RPC, tipe Organizer, dan binding IPC identik dengan `master`. OpenAPI dari Rust dan SDK hasil regenerasi cocok dengan artefak lokal. Ekspor bergantian lulus setelah Console dan Studio sempat berebut `target/debug/examples/export_bindings.exe` di Windows. |

## Pemeriksaan kandidat pada `b373544`

| Lingkungan dan perintah | Hasil |
| --- | --- |
| Codex F01-04, 5 Desember 2026, Windows 11 Pro, `pnpm exec turbo run typecheck lint build --concurrency=2`, `pnpm format:check`, `pnpm rust:lint` | 26/26 tugas lint, typecheck dan build lulus. Format TypeScript dan Clippy workspace dengan format Rust lulus setelah perbaikan F01-03 disinkronkan. |
| Codex F01-04, Windows 11 Pro, PostgreSQL 17.12 loopback, Core debug SHA-256 `0dc61618d913eb23b648e12feb4a23a910adbbbf66890b78c4c8648930fb0914` | Fixture HTTP lulus 5/5, termasuk penolakan quote di luar batas pada skema. Organizer dari build workspace kembali menampilkan Rp165.000 (`200`) dan pesan minimum 100 gelang dengan referensi permintaan (`422`). |
| Codex F01-04, `pnpm console:build` lalu harness di atas, Console x64 0.1.0 SHA-256 `325860177249ecccb7488f070479cd259cf764b1c0f9c8209daa7cd436c3d06d` | WebView2 lulus pada Core yang sama. Proxy mencatat `422 error.inventory.wholeQuantity` dengan `requestIdMatches: true` dan `201` dengan `requestIdPresent: true`. Enter menyimpan item dengan stok minimum `0` dan tabel menampilkan baris baru. Sesi, profil dan database sementara dibersihkan. |
| Codex F01-04, hasil regenerasi akhir OpenAPI SHA-256 `f981d2baa7d51ea5ac9e0d90d8bb2dcc735e8d141a3a20bdf1d65cb9eb4be8e7` dan Core debug SHA-256 `3984a228b7d4b1fc88ab2e494bed2eea819726fda81e3822600a5550c21a7b47` | Fixture HTTP lulus 5/5 setelah kontrak menetapkan panjang `Idempotency-Key` 1–100 karakter. Key sintetis 101 karakter menghasilkan `422 error.rpc.invalidIdempotencyKey`. |

Workflow mencakup pemeriksaan drift Windows dan perbandingan OpenAPI pada pull request. Pemeriksaan dijalankan secara lokal. Pembanding OpenAPI juga menolak salinan snapshot yang menghapus operasi inventaris dengan exit code 1. [Review independen pada basis `b373544`](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/thread:delegated-task:command%3Amcp%3Abaec967d-76ba-4cf2-bb7a-bdd7379aa582%3Adelegate-task%3Akemxtri-f01-04-recheck-b373544-v5)
