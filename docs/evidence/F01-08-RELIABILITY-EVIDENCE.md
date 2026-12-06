# F01-08 · Idempotensi RPC dan pemulihan Worker

Diterima secara lokal pada 5 Desember 2026. Hasil review akhir, pemeriksaan ulang, dan sisa temuan ada di [Penerimaan akhir](#penerimaan-akhir).

## Batas transaksi dan pemilik pekerjaan

| Jalur saat ini | Batas dan pemilik saat integrasi |
| --- | --- |
| RPC memeriksa sesi dan akses, lalu mengklaim `(user_id, key)`. Cache hit melewati handler. Saat cache miss, RPC menjalankan handler dalam savepoint dan dapat commit hasil 4xx setelah rollback SQL handler. F01-03 juga membuang callback `after_commit` yang didaftarkan di savepoint yang gagal. F01-04 memberi fingerprint pada `add_inventory_item` dan berbagi claim antara API dan RPC. Hasil lama dapat memiliki fingerprint kosong. | Core memeriksa izin resource dan tenant terkini sebelum membuka hasil tersimpan. Resource API dan RPC memetakan input yang efektif ke operasi yang sama. Klaim, perubahan bisnis, hasil dan event outbox memakai satu transaksi. Enqueue outbox sebagai SQL dalam savepoint use case agar rollback 4xx ikut menghapus intent. Kegagalan transient membatalkan klaim bersama perubahan. HTTP memakai hasil domain yang sama melalui serializer masing-masing. [RPC](../../services/core/api/src/rpc/http.rs) · [Use case](../../services/core/api/src/services/mod.rs) · [Transaksi](../../services/core/platform/src/tx.rs) |
| Browser memberi key eksplisit atau menyimpannya sementara untuk panggilan tulis. Studio menyimpan key bersama permintaan dalam antrean proyek SQLite. Untuk `codes_retire`, Studio membentuk ulang daftar kode dari status lokal pada tiap pengiriman, dengan key yang sama setelah timeout. Respons `409` membuat item gagal dan memblokir item berikutnya dalam scope yang sama. | Klien lama tetap memakai header dan bentuk respons yang sama. Uji retry lintas jalur memakai ID operasi asli. Antrean Studio tetap milik perangkat. [Klien web](../../packages/sdk/api-client/src/rpc/http.ts) · [Antrean Studio](../../apps/native/studio/src-tauri/src/sync/outbox.rs) · [Pengiriman Studio](../../apps/native/studio/src-tauri/src/sync/mod.rs) |
| SSE RPC dan unggahan bundle memakai broadcast dalam proses Hub setelah commit. Pelanggan melakukan refresh dari sumber otoritatif. | Hub/Core API tetap melayani SSE. Hubungkan topik penyegaran yang relevan dengan perubahan Worker melalui outbox/transpor yang disepakati saat integrasi. Uji koneksi ulang dan penyegaran setelah commit, termasuk saat proses API sempat mati. [SSE](../../services/core/api/src/events.rs) · [Bundle](../../services/core/api/src/rpc/bundles.rs) |
| Startup Hub menjalankan backup dan purge sesi/link/attempt serta baris idempotensi berusia lebih dari tujuh hari. | F01-05 memiliki jadwal dan perpindahan backup/purge. F01-08 menetapkan jendela retry dengan pemilik operasi. Purge mempertahankan bukti yang masih diperlukan pekerjaan, rekonsiliasi atau retry. Migrasi sistem dan riwayatnya mengikuti F01-03. [Startup dan purge](../../services/core/api/src/main.rs) · [Backup](../../services/core/api/src/backups.rs) · [Migrasi](../../services/core/platform/src/migrations.rs) |
| Undangan internal mendaftarkan callback `after_commit` yang mengirim melalui thread terpisah. Verifikasi/reset memakai jalur email autentikasi tersendiri. | F01-08 menyediakan mekanisme durable untuk efek eksternal. F01-09 memindahkan adapter dan memilih satu pengirim per alur. Token dan alamat tetap di penyimpanan terbatas, dengan acuan internal untuk job. [Undangan](../../services/core/api/src/services/users.rs) · [Auth](../../services/core/api/src/auth/routes.rs) |
| Kontrak provider, endpoint verifikasi dan keputusan domain bergantung pada integrasi terkait. | Core memverifikasi webhook sesuai produk provider sebelum klaim inbox. Commit penerimaan durable sebelum ACK. Worker memiliki dispatch, claim, retry, lookup dan replay. Handler domain memeriksa status terkini dalam transaksi lokal. F01-04 memiliki kontrak resource. F03-05 memiliki adapter pembayaran Xendit dan rekonsiliasi dana. [Kontrak integrasi](../architecture/API-AND-INTEGRATIONS.md#webhook-event-dan-pemulihan) · [F01-08](../business/TASKS.md#f01-08) |

## Keputusan untuk diuji saat integrasi

- Beri setiap operasi nama stabil yang dipakai kedua transport. Bandingkan fingerprint berversi dari input domain tervalidasi, dengan representasi eksak untuk nilai uang, urutan tetap untuk array yang bermakna, dan nilai default sesuai use case. Pada operasi yang menangani data berentropi rendah, gunakan digest berkunci dan simpan versi kuncinya sepanjang jendela retry. Batasi akses ke hasil tersimpan dan simpan data yang perlu untuk membentuk respons ulang.
- Pertahankan baris lama dan hasilnya. Baris tanpa fingerprint tidak dapat membuktikan kesamaan input. Untuk replay RPC lama, pertahankan perilaku pada lingkup yang bisa dibuktikan dari data lama dan cek ulang izin. Bila lingkup atau pemetaan hasil lintas versi belum terbukti, perlakukan key sebagai klaim yang perlu diselesaikan tanpa mengeksekusi penulisan baru. Uji pemulihan dalam jendela retry, rollback rilis dan operasi tanpa header yang selama ini diizinkan. Sebelum menerima penulisan dengan aturan baru, pastikan setiap jalur tulis server yang masih aktif memakai klaim yang sama.
- Pertahankan replay RPC `codes_retire` lama ketika izin atas lingkup asal masih berlaku. Jika percobaan pertama sudah commit, kembalikan hasil semula ketika daftar berubah, tanpa mengulang perubahan. Jika percobaan pertama rollback, proses daftar yang dikirim ulang setelah memeriksa kondisi terkini. Hub lama menyimpan hasil sukses `null` tanpa `wristbandId`. Untuk klaim tersebut, replay tetap aman bila izin global lama masih berlaku atas seluruh lingkup lama atau data server membuktikan resource asal dan izin terkini. Bila izin terbatas pada beberapa resource dan asal belum bisa dibuktikan, arahkan ke pemulihan klaim tanpa menjalankan ulang perubahan atau membuka hasil lama. Nama resource dari request retry saja tidak membuktikan resource asal. Pertahankan jalur kompatibel selama binary lama masih dapat membuat item baru. Aktifkan fingerprint ketat setelah semua klien yang memakai jalur tersebut mengunci payload pada tiap key dan item lama selesai dikuras atau dipulihkan. Uji baik item sebelum upgrade maupun yang dibuat binary lama sesudah upgrade. [Pembentukan daftar](../../apps/native/studio/src-tauri/src/sync/outbox.rs) · [Penolakan dan scope](../../apps/native/studio/src-tauri/src/sync/mod.rs) · [Hasil RPC](../../services/core/api/src/rpc/mod.rs) · [Skema lama](../../services/core/platform/src/migrations.rs)
- Untuk jalur rollback, tetapkan SHA build fallback yang bisa memulai layanan pada skema baru dan membaca klaim yang baru ditulis. Jalankan retry dengan key yang dibuat build baru setelah pengalihan writer. Jika fallback kompatibel belum tersedia, catat rollback sebagai terblokir. Hub baseline menolak versi migrasi yang lebih baru. [Startup Hub](../../services/core/api/src/main.rs) · [Pemeriksaan versi](../../services/core/platform/src/migrations.rs)
- Antrean Studio memuat semua item pending tanpa filter umur. Pastikan purge dan writer fallback mempertahankan klaim selama jendela retry yang disepakati serta selama pekerjaan atau rekonsiliasi masih mengacu padanya. Uji kedua sisi batas tujuh hari Hub lama, lalu ulangi tepat di sekitar batas yang disetujui. Buktikan hasil yang memenuhi syarat benar-benar terhapus dan bukti klaim tetap bisa dibaca kedua writer. Setelah cutover, key lama yang sudah dihapus Hub bisa terlihat sama dengan key yang belum pernah diterima. Dengan bukti otoritatif di server, pulihkan hasil yang sudah commit atau jalankan percobaan pertama tepat sekali, lalu selesaikan item Studio. Jika bukti belum cukup, pertahankan item untuk review tanpa penulisan ulang otomatis. [Purge Hub](../../services/core/api/src/main.rs) · [Antrean pending Studio](../../apps/native/studio/src-tauri/src/sync/outbox.rs)
- Dispatch dapat berulang. Konsumen lokal mencatat efek dan deduplikasi bersama di PostgreSQL. Worker mengakhiri transaksi claim sebelum I/O, dan menyimpan hasil hanya saat token lease masih berlaku. Setelah timeout atau lease hilang, rekonsiliasi dengan referensi provider yang sama. Lease hanya membatasi perubahan di PostgreSQL. Untuk mengirim ulang, gunakan deduplikasi provider yang masih berlaku pada referensi asli, atau buktikan percobaan lama tidak diterima dan tidak bisa lagi mengirim. Lookup kosong saja tidak cukup ketika Worker lama dapat melanjutkan I/O. Biarkan hasil ambigu menunggu review.
- Gunakan waktu PostgreSQL untuk kelayakan claim dan batas lease. Uji fencing pada hasil dari pemegang lease lama, backoff terbatas dengan jitter, serta penolakan replay tanpa izin. Replay sah mempertahankan ID event dan referensi operasi, memeriksa status domain dan mencatat petugas, alasan serta waktu. Tandai kegagalan dengan kategori aman dan referensi lokal acak yang dapat dicari petugas berwenang. Payload, header autentikasi, data pribadi dan pesan mentah provider berada di luar keluaran operasional.
- Bedakan identitas delivery dari identitas transaksi provider. Deduplikasi payload terverifikasi per provider, akun dan ID event sesuai kontrak adaptor. Jika ID delivery digunakan lagi dengan isi bisnis berbeda, pertahankan catatan awal dan keluarkan kasus review. Transaksi riil dengan ID baru tetap tercatat dan melewati kontrol pemenuhan/refund. [FR-19](../business/PRD.md#fr-19) · [UAT-079](../architecture/TEST-AND-UAT-PLAN.md#uat-079) · [ADR 0008](../adr/0008-outbox-worker.md)

## Bukti persiapan dan penerimaan

Fixture memakai pelaku, transaksi dan referensi sintetis. Vektor kebijakan bisa dijalankan tanpa basis. Skema operasi dan angka backoff di fixture khusus untuk pengujian. Skenario integrasi memerlukan checkpoint dan observasi pada aplikasi sebenarnya. [Data fixture](../fixtures/f01-08-reliability.json) · [Pemeriksaan kebijakan](../fixtures/f01-08-policy.test.cjs)

| Rekaman persiapan | Hasil aktual |
| --- | --- |
| Basis dan build | `a4ed0c184d5f4029ad818efce51571356db0e7a8`. Slot build Core/Worker belum tersedia. |
| Lingkungan dan penguji | Windows NT 10.0.26300.0, PowerShell 5.1.26100.10068, Node.js v26.13.1. Codex di worktree `impl/f01-08`, 5 Desember 2026, WIB. |
| `node --test docs/fixtures/f01-08-policy.test.cjs` | 8 lulus. Enam vektor fingerprint, lima sampel backoff dalam satu tes, dan proyeksi yang hanya mengeluarkan `correlationId` serta `category`. Enam canary tersamar absen dari proyeksi, termasuk token sintetis dengan dan tanpa prefiks `Bearer`. |
| Pemeriksaan fixture dan dokumen | `ConvertFrom-Json` membaca 13 ID skenario unik. `git diff --check` dan pemindaian whitespace ketiga file baru lulus. `Test-Path -PathType Leaf` menemukan semua 30 target tautan lokal. |

## Penyimpanan pada basis `df00aae`

- Migrasi `system` versi 3 menambah tabel outbox, inbox dan jobs. Versi 1 dan 2 tetap berurutan. Data klaim F01-04 tetap memakai format yang sama. Klaim fingerprint `NULL` untuk `codes_retire` dan fingerprint pada `add_inventory_item` bertahan identik sebelum dan sesudah migrasi. F01-04 sudah memakai pasangan `POST /v1/admin/inventory/items` dan RPC `add_inventory_item` untuk satu efek dan SSE pada retry serentak. [Migrasi](../../services/core/platform/src/migrations.rs) · [Bukti F01-04](../business/TASKS.md#f01-04)
- Core dapat memanggil `system.enqueue_outbox` dalam transaksi penulisan bisnis. `system.accept_inbox` dipanggil setelah verifikasi webhook dan menyimpan delivery serta job bersama. Duplikat memakai ID inbox yang sama. Konflik fingerprint mengisi `conflict_at` pada record asli untuk peninjauan. Konsumen pembayaran tetap perlu membedakan delivery ID dari referensi transaksi provider. [Penyimpanan dan fungsi](../../services/core/platform/src/durable_work.sql)
- `system.claim_job` mengambil satu job yang jatuh tempo dengan `FOR UPDATE SKIP LOCKED` dan token baru per claim. `system.settle_job` memeriksa token dan waktu PostgreSQL setelah lock. Efek lokal dan settlement berada dalam satu transaksi, dengan rollback jika settlement mengembalikan `false`. Retry transient memakai jitter hingga 60 detik. Hasil provider yang ambigu punya kategori kegagalan untuk peninjauan. Panggilan provider, penelusuran operator, dan replay berizin akan dipasang setelah F01-05.
- Migrator rilis F01-05 harus mengenal versi 3 sebelum menerapkannya. Build yang hanya mengenal versi 2 akan menolak database dengan riwayat versi 3. Pilih dan uji build fallback yang mengenal versi 3 sebelum rehearsal rollback. Tidak ada perubahan launcher Worker, konfigurasi deploy atau jadwal purge dalam tahap ini. [Pemeriksaan versi](../../services/core/platform/src/migrations.rs)

| Rekaman inkremental | Hasil aktual |
| --- | --- |
| Basis dan build | `df00aae1285568eadda2324f340a0699bb027966` · perubahan SQL di worktree, tanpa build Rust. |
| Lingkungan dan penguji | Codex, Windows NT 10.0.26300.0, Node.js v26.13.1, PostgreSQL 17.5 WASM melalui PGlite 0.3.15 in-memory. Satu koneksi, tanpa Docker. |
| `node tests/contract/f01-08-storage.mjs <path-to-pglite-dist/index.js>` | Lulus. Runner menerapkan SQL versi 1 dan 2, membandingkan dua klaim sintetis sebelum dan sesudah v3, lalu menjalankan fixture penyimpanan. Commit dan rollback outbox, rollback savepoint dan inbox, ID delivery ganda atau konflik, pemisahan akun provider, lease kedaluwarsa sebelum dan sesudah reclaim, backoff 1–2 detik dan cap 30–60 detik, serta rollback efek lokal bersama settlement lulus. |
| Isolasi dan keterbatasan | Arsip PGlite diverifikasi dengan SHA-512 registry. Pada salinan di direktori temp, JS loader memakai `node:fs.constants` sebagai pengganti `process.binding("constants")` agar berjalan dengan `node --permission`. Pengujian memakai izin baca hanya untuk worktree dan direktori temp pengujian, tanpa izin network/child process. Build Worker, balapan dua koneksi PostgreSQL, retry lintas HTTP, dan restart proses masih perlu diuji saat integrasi. |

[Runner SQL](../../tests/contract/f01-08-storage.mjs) · [Fixture SQL](../../services/core/platform/tests/durable_work.sql) · [PGlite single connection](https://pglite.dev/docs/)

## Bukti runtime pada basis `7346bf8`

Codex menguji di Windows 11, 5 Desember 2026 WIB. PostgreSQL 17.12 portabel memakai cluster SCRAM sementara di loopback. Callback Xendit memakai merchant dan token sintetis. Build Core dan Worker memakai `cargo build --locked --offline -j 1 -p kemxtri-core-api -p kemxtri-core-worker` pada Rust 1.100.0. Writer fallback memakai snapshot F01-05 dengan migrasi v3, aturan klaim serta purge dari kandidat, dan penyegaran SSE sinkron F01-05.

| Build | SHA-256 executable |
| --- | --- |
| Core API | `ffce7547164eccd09ced4a04a1a252a4932a196d4ee08cae2548636fdb1523e2` |
| Worker | `c9196a7baf717878018980fd6519520a8fd0f005c74c2c59c0604d2f46121dc6` |
| Writer fallback | `c5682bfb994fd367100d8611f58a24fabb14a5a45d77cfb473f593b0179aaf41` |

`node tests/contract/f01-08-runtime.mjs <pg-bin> <core-api> <worker> <fallback-api>` lulus pada 11 checkpoint berikut. [Runner runtime](../../tests/contract/f01-08-runtime.mjs)

| Checkpoint | Bukti aktual |
| --- | --- |
| Migrasi dan transaksi | Core memasang `system` v3. SQL asli lulus commit/rollback dan scope `tenant-a`/`tenant-b` untuk actor dan key yang sama. Purge mengosongkan hasil yang layak serta menjaga hasil dengan job belum selesai. |
| Klaim serentak | Saat sesi PostgreSQL pertama memegang row lock, sesi kedua melewati job. Setelah commit, batas lease mempertahankan klaim pertama. Fixture SQL menguji expiry, fencing, jitter dan rollback settlement. |
| Restart dan SSE | `F0108-RESTART` commit dengan satu job pending saat Worker mati. API direstart dan pelanggan SSE tetap terbuka selama Worker dijalankan. Job asli selesai, revision inventaris `1`, dan pelanggan menerima `changed` bertopik `inventory`. |
| Retry lintas jalur dan fingerprint | RPC memutar ulang hasil REST dengan ID item sama. REST dan RPC menolak input berubah dengan HTTP 409. Balapan menghasilkan HTTP 201 dan 200, satu item, satu outbox. Update item yang baru memiliki fingerprint mengulang hasil dan menolak input berubah. |
| Inbox sintetis | Header salah menerima 401 dan inbox kosong. Dua callback serentak untuk capture yang sama menghasilkan satu inbox. Perubahan nominal pada capture yang sama menandai kasus review. Capture berbeda menghasilkan dua intent `payments.capture_observed.v1` total. Metadata arbitrer tidak tersimpan. |
| Penelusuran dan replay | Owner membuka kasus konflik dan job gagal memakai UUID lokal. Lookup menampilkan status dan kategori. Tanpa sesi mendapat 401, Staff mendapat 403. Replay Owner menghasilkan satu audit dan satu penyelesaian setelah Worker direstart. Canary token dan payload tidak muncul di log API. |
| RPC Studio lama | Fixture mengirim bentuk request `codes_retire` lama. Retry dengan daftar yang menyusut memutar ulang `null` dan mempertahankan kode yang telah diaktifkan lagi. Key lama yang tidak tercatat dihentikan bila melampaui batas historis purge. Request lama tanpa header tetap berjalan. |
| Retensi | Purge menghapus payload hasil inventaris dari klaim kedaluwarsa. Key yang sama menerima 409 dan jumlah item tetap satu. Hasil `null` Studio tetap dapat diputar ulang. |
| Sesi | Sesi yang dicabut menerima 401 pada replay. Setelah login ulang, actor yang sama membuka outcome lama. |
| Savepoint 4xx | Trigger fixture membuat `invite_user` mencapai callback lalu menerima 404. SQL user dibatalkan, status 404 tersimpan, retry mengembalikan body yang sama, dan alamat sintetis tidak muncul di sink pengiriman. |
| Rollback writer | Writer fallback mengenali v3, melayani ulang klaim dari kandidat, menolak fingerprint yang berbeda dan key terkompaksi, serta mempertahankan satu item dan satu outbox. |

Scope inventaris dan Studio lama memakai lingkup internal `global`; penyimpanan mendukung kunci yang berbeda per lingkup tenant untuk pemanggil yang sudah mengotorisasi tenant. Uji Studio menjalankan bentuk RPC binary lama pada Core yang dibangun. Build fallback ialah artefak rehearsal. Sebelum rollout v3, siapkan fallback yang mengenali skema dan klaim v3 di rangkaian rilis yang akan dipakai.

Build awal mempromosikan capture terverifikasi menjadi intent `payments.reconcile` secara transaksional. Build pada bagian terbaru juga mengerjakan lookup read-only untuk intent tersebut. Pemenuhan, refund, dan status tagihan ditangani di F03-05. Penyelesaian mail provider berada di F01-09. Semua callback dan lookup pada fixture memakai provider sintetis. [Xendit Payments webhooks](https://docs.xendit.co/apidocs/payment-webhook-notification) · [Autentikasi dan duplikasi Xendit](https://docs.xendit.co/docs/handling-webhooks)

## Matriks pengujian untuk integrasi lanjutan

Pada kandidat revisi, klaim mutasi stabil memakai HMAC atas JSON dengan urutan properti kanonis. Fingerprint inventaris yang sudah dipakai F01-04 tetap dibaca dengan algoritme yang sama. Replay sukses untuk fakta dan registrasi Studio yang merujuk proyek memeriksa izin perangkat saat ini. Untuk `codes_retire` dari Studio lama, key yang belum dikenal membutuhkan bukti dari database: kode target sudah pensiun atau Core masih dapat membuktikan registrasi pertamanya. Waktu UUID perangkat tidak dipakai sebagai bukti. Klaim ambigu memperoleh referensi review. Owner dapat mempertahankan keadaan server dengan menutup intent tanpa menjalankannya. Retry Studio pada scope dan ID operasi yang sama kemudian dapat lanjut.

Rilis kandidat merekam compatibility writer dengan `pnpm prod:deploy --prepare-fallback` sebelum migrasi `system` v3 dan `studio` v8. `migration-plan` menjadi gerbang otomatis untuk kompatibilitas. Saat rollback, `verify-schema` dijalankan sebelum writer dihentikan. Mode kompatibilitas mempertahankan klaim dan mengirim penyegaran SSE inventaris di Core. Antrean durable tetap disimpan untuk Worker yang aktif berikutnya. [Runbook rollback](../runbooks/PRODUCTION-DEPLOYMENT.md) · [Fixture rilis](../../tests/contract/f01-08-release.sh)

Jalur undangan lama memakai helper redaksi F01-09. Log memakai jenis dan status saja. `HUB_LOCAL_MAIL_DIR` dapat menangkap tautan undangan pada origin lokal di direktori privat yang eksplisit. Pengiriman Resend tetap lewat pemanggil lama. [Helper lokal](../../services/core/api/src/local_mail.rs)

`bash tests/contract/f01-08-release.sh` lulus di Git Bash pada Windows. Fixture menjalankan skrip rilis aktual dengan Docker dan HTTPS stub. Deploy awal yang belum memiliki fallback berhenti pada skema v2. Persiapan mencatat layout tanpa migrasi atau pergantian aktif. Deploy normal menerapkan v3 sekali dan rollback memilih writer kompatibel. Startup kandidat yang dipaksa gagal sesudah migrasi juga pulih ke fallback karena writer v2 menolak skema baru.

### Hasil regresi kandidat revisi

Pada basis `7346bf89c522d8b80e881e3e5e449cb65e65f875`, Codex membangun ulang Core dan Worker dengan `cargo build --locked --offline -j 1 -p kemxtri-core-api -p kemxtri-core-worker`. Pengujian memakai Windows 11, Rust 1.100.0, Node 26.13.1 dan cluster PostgreSQL 17.12 portabel baru di loopback pada 5 Desember 2026 WIB. Build final disalin ke direktori fixture agar executable yang sedang berjalan tidak mengunci artefak Cargo.

| Executable revisi | SHA-256 |
| --- | --- |
| Core API | `70a5bdfaae1a11abb4f6bbb8707b5468c736e673fc68eb5a7b66e1dc7e3c14ee` |
| Worker | `cc51068c29bc2b60622b2d15d7a21d9fb1067733ee13fb5e45bce3f5f35b7a1e` |

`node tests/contract/f01-08-runtime.mjs <pg-bin> <core-api> <worker>` lulus 12 checkpoint dengan binary di atas. Regresi lima temuan review teramati sebagai berikut. [Fixture native](../../tests/contract/f01-08-runtime.mjs)

| Temuan | Hasil aktual |
| --- | --- |
| Fingerprint mutasi stok | Retry dengan urutan properti berbeda menerima HTTP 200. Kuantitas berubah menerima 409. PostgreSQL menyimpan satu stock movement. Retry API/RPC inventaris serentak tetap menghasilkan satu item dan satu outbox. |
| Rollback writer dan Worker | Manifest kandidat memuat `system` v3 dan `studio` v8. Writer kompatibel lulus `verify-schema`, membaca klaim lama, menolak fingerprint yang berubah, dan menulis inventaris tanpa membuat antrean refresh baru. Satu job lama tetap pending selama Worker kompatibel aktif. Ketika proses normal kembali, job asli selesai. |
| Bukti retirement Studio | Key hilang dari perangkat dengan jam maju menerima 409 dan membuka review. Kode yang direaktivasi tetap aktif. Owner menutup intent tanpa mutasi, retry dengan sufiks baru mengembalikan `null`, dan item berikutnya yang punya bukti registrasi pertama berhasil walau jam perangkat mundur. Retry berikutnya menjaga hasil dan perubahan wristband ditolak. |
| Guard proyek saat replay | Perangkat pengirim dapat mengulang fakta awal. Setelah perangkat lain memegang lock proyek, key dan body yang sama menerima 409. Pencabutan sesi juga tetap menghasilkan 401. |
| Redaksi undangan | Callback yang dipaksa rollback meninggalkan nol file dan tetap memutar ulang 404. Undangan yang commit pada origin lokal menulis satu tautan ke direktori privat sintetis. Origin nonlokal tanpa layanan mail hanya mencatat status `unconfigured`. Canary alamat dan token tidak muncul di log. |

Fixture PostgreSQL WASM, oracle 8/8, pengecekan syntax Bash dan Node, `rustfmt --check`, `git diff --check`, dan `docker compose config --quiet` juga lulus. Pengujian rilis memakai stub dan pengujian HTTP hanya memakai callback sintetis lokal.

### Hasil regresi setelah review kedua

Basis `7346bf89c522d8b80e881e3e5e449cb65e65f875`. Codex menguji pada Windows 11, Rust 1.100.0, Node 26.13.1 dan PostgreSQL 17.12 portabel pada 5 Desember 2026 WIB. Build API dan Worker memakai `cargo build --locked --offline -j 1 -p kemxtri-core-api -p kemxtri-core-worker`. Binary pembanding data dibangun dengan `cargo test --locked --offline -j 1 -p kemxtri-core-api --test f01_03_hub_data --no-run`.

| Executable | SHA-256 |
| --- | --- |
| Core API | `6d4e6b18e783e41e96f321ebf83ecbeec25cbf48b2105d34599be08494448260` |
| Worker | `9313a267b5bf31d9653f25a14679c42033e906459defd9088cd00498e4ec8c2d` |
| Pembanding F01-03 | `bc4c92e34dac6192c5f8bb9a365e67d5bd8083c18e67012b67793bbc4cdbdc15` |

`node tests/contract/f01-08-runtime.mjs <pg-bin> <core-api> <worker>` lulus 14 checkpoint F01-08. Variabel `F01_08_HUB_TEST_BINARY` menunjuk binary pembanding F01-03 untuk menjalankan kedua pembanding sebelumnya pada database sintetis terpisah. [Runner native](../../tests/contract/f01-08-runtime.mjs)

| Regresi | Hasil aktual |
| --- | --- |
| Gagal antarmodul | Trigger kegagalan menghentikan langkah `studio` v8 setelah `system` dimulai. Executable lama `70a5bdfa…` gagal pada asersi bahwa tabel `system.idempotency` dan riwayat migrasi hilang. Kandidat baru lulus asersi tersebut dan dapat bermigrasi ulang. |
| Retry rollback | Runner Bash mempertahankan layout fallback ketika startup rollback pertama dipaksa gagal sesudah migrasi. Retry berikutnya memilih writer kompatibel yang sama. Pengecekan akhir PostgreSQL juga membuktikan job pending tetap durable selama fallback dan selesai setelah Worker normal aktif lagi. |
| `codes:null` lama dan bukti sebelum v8 | Core menerima urutan RPC lama `studio_delete_facts` lalu `codes_retire` dengan `codes:null`. Penghapusan terotorisasi menjadi bukti server untuk memensiunkan kode manual lama. Backfill menandai satu registrasi pertama yang tercatat dalam audit dan membiarkan satu kode reaktivasi dalam status belum terbukti. |
| Lock sementara dan reautorisasi | Perangkat asli dengan UUID valid dapat replay fakta proyek. Saat lock pindah, replay ditolak. Request pertama yang mendapat `error.studio.locked` meninggalkan nol klaim final dan key yang sama berhasil setelah lock kembali. Replay penghapusan wristband menguji proyek asal yang tersimpan walau wristband sudah dihapus. |
| Ikatan key selama review | Retirement yang ambigu menyimpan `codes_retire:0`. Mutasi dengan jenis operasi lain ditolak di bawah key itu. Setelah dismiss Owner, retry dengan sufiks baru maupun key asli dapat lanjut tanpa memensiunkan kode yang sudah aktif lagi. |
| Pembanding lama | F01-03 lulus `prepare_legacy_copy`, `upgrade_legacy_copy` pada hasil `pg_dump`/`pg_restore`, `empty_tenants_and_rollback`, dan `upgrade_audited_studio_codes`. F01-04 lulus 5/5 pada kontrak RPC, quote, inventaris dan SSE, dengan Worker nyata dari build kandidat. |

### Hasil regresi setelah review ketiga

Codex membangun dan menguji basis `7346bf89c522d8b80e881e3e5e449cb65e65f875` pada 5 Desember 2026 WIB di Windows 11, Rust 1.100.0, Node 26.13.1 dan PostgreSQL 17.12 portabel pada loopback. `cargo build --locked --offline -j 1 -p kemxtri-core-api -p kemxtri-core-worker` dan `cargo test --locked --offline -j 1 -p kemxtri-core-api -p kemxtri-core-worker` selesai dengan exit 0. Perintah kedua membangun dan menemukan lima tes PostgreSQL bertanda `ignored`. Kelimanya kemudian dijalankan secara eksplisit oleh fixture native dengan database terpisah.

| Executable | SHA-256 |
| --- | --- |
| Core API | `19fdb6a080a728b84a04969d9e5071f7c2ef7815454b4830b27c77561d698d1c` |
| Core Worker | `a3c8af7e670c65135f36a2ef5ea50f55a4eab426161508e8071f67e880292d4f` |
| Pembanding integrasi F01-03 | `fc6b4b2612e66ba441cfd076ac8b9b614e6ca7315507c5fa93c2a83e1564e748` |
| Tes pustaka Core, termasuk wipe | `4e6605cee5f483098e774031886f3898479a279ba6e2cde1e2bceab6c504bf70` |

`node tests/contract/f01-08-runtime.mjs <pg-bin> <core-api> <worker>` lulus 17 checkpoint F01-08, lima pembanding F01-03 dan lima tes kontrak F01-04. `F01_08_HUB_TEST_BINARY` menunjuk binary pembanding integrasi dan `F01_08_CORE_TEST_BINARY` menunjuk binary tes pustaka agar wipe dijalankan. Oracle sintetis lulus 8/8. Runner Bash kembali lulus ketiga jalur persiapan fallback, deploy dan rollback dengan startup pertama gagal. [Fixture native](../../tests/contract/f01-08-runtime.mjs) · [Fixture rilis](../../tests/contract/f01-08-release.sh)

| Regresi | Observasi tersamar |
| --- | --- |
| Pensiun ulang Studio | Untuk masing-masing sumber manual dan impor, dua operasi ber-ID berbeda berhasil setelah registrasi ulang. Retry dengan sufiks baru pada ID operasi lama tetap mengembalikan `null` dan membiarkan aktivasi berikutnya aktif. Klaim hilang dengan riwayat yang tak dapat dibuktikan tetap memerlukan review. |
| ACK penghapusan sebelum upgrade | PostgreSQL memuat bentuk commit F01-05, yakni klaim `200 null` tanpa fingerprint dan audit delete dalam savepoint. Core menolak replay saat lease proyek dipegang perangkat lain. Perangkat yang kembali berwenang menerima `200 null`, request `codes:null` berikutnya menyelesaikan retirement, dan jumlah penghapusan wristband tetap satu. Fixture menguji payload Studio lama dan baris F01-05 sintetis melalui Core baru. |
| Perpindahan proyek ketika delete menunggu | Koneksi PostgreSQL kedua memindahkan wristband setelah Core tertahan pada advisory lock proyek lama. Percobaan pertama memberi 409 sementara dan menyimpan nol klaim. Retry menyimpan hanya proyek baru, lalu replay ditolak ketika izin pada proyek baru berpindah. |
| Wipe F01-03 | Tes wipe tetap mengasersi pelestarian proyeksi, audit dan rollback, dengan dua baris registry migrasi `hub_data`. Tes dump/restore, isolasi tenant, backfill audit dan seluruh fixture F01-04 kembali lulus. |

### Hasil regresi setelah review keempat

Basis `7346bf89c522d8b80e881e3e5e449cb65e65f875`. Codex membangun dengan Rust 1.100.0 di Windows 11, satu job, tanpa jaringan Cargo. `cargo build --locked --offline -j 1 -p kemxtri-core-api -p kemxtri-core-worker` dan `cargo test --locked --offline -j 1 -p kemxtri-core-api -p kemxtri-core-worker` berakhir dengan exit 0. Runner Node 26.13.1 menguji binary beku dengan PostgreSQL 17.12 di loopback pada 5 Desember 2026 WIB.

| Executable | SHA-256 |
| --- | --- |
| Core API | `993c9773bf6cf6af7d726164d6aa9933174bce167cd3b471f1a292a87be66991` |
| Core Worker | `d20f0789ed29c5ad9917e7fc3448eda477cf5515d56b978f57d2b22cf051a983` |
| Pembanding integrasi F01-03 | `47e9ea8f0511418a29e7aff7295f55391bf89378d1a5a87426610b0d9243c62b` |
| Tes pustaka Core, termasuk wipe | `909218489d7940ebb767891f87172a0ba59f0154509a618eb0eb208d218964fd` |

`node tests/contract/f01-08-runtime.mjs <pg-bin> <core-api> <worker>` lulus 20 checkpoint F01-08, lima pembanding F01-03 termasuk wipe dan dump/restore, serta lima tes F01-04 dengan SSE Worker. `bash tests/contract/f01-08-release.sh`, oracle 8/8, fixture penyimpanan PGlite dan `docker compose -f deploy/prod/compose.yaml config --quiet` lulus. [Runner native](../../tests/contract/f01-08-runtime.mjs) · [Runner rilis](../../tests/contract/f01-08-release.sh)

| Regresi | Observasi tersamar |
| --- | --- |
| Kode pra-v8 tanpa riwayat lengkap | Retry dengan kode pengganti ditolak pada key maupun sufiks berbeda. Pada kasus review lain, reaktivasi setelah snapshot membuat keputusan retire lama menerima 409. Dismiss mengembalikan `null` dan menjaga generasi baru aktif. Owner yang mengonfirmasi referensi baru untuk proyek tersebut memensiunkan generasi yang diperiksa satu kali. |
| Fakta dan penghapusan sebelum upgrade | Klaim fakta tanpa fingerprint pulih melalui proyeksi proyek dan wristband yang masih cocok. Cache tidak menjalankan handler kedua kali. Request penghapusan tanpa bukti asal memerlukan pengakuan Owner. Replay tetap memeriksa perangkat, menolak target pengganti, dan tidak membuat otoritas retirement. Delete no-op setelah kehilangan klaim juga memberi nol otoritas baru. |
| Rollback | Setelah deploy sudah terverifikasi, fixture memaksa startup rollback gagal. Jurnal menyimpan jenis operasi, target, dan layout. Percobaan berikutnya memulai fallback yang sama. Fixture terpisah menguji kegagalan startup saat deploy dan rollback sama-sama terputus. |
| Lookup capture | Worker melakukan GET berversi pada referensi yang tersimpan. Respons sintetis 503 menyebabkan retry. Perbedaan nominal menghasilkan kasus gagal yang dapat dicari lewat UUID job. Replay setelah koreksi memakai referensi yang sama dan menyimpan `matched`. Respons mentah, key, dan ID provider tidak tampil pada hasil operasi atau log. |
| Restart saat lookup | Callback sintetis memberi ACK saat Worker mati dan GET belum terjadi. Worker pertama mencapai provider lalu dihentikan sebelum settlement. Setelah lease dibuat kedaluwarsa di fixture, Worker pengganti memakai job dan referensi pembayaran yang sama. PostgreSQL mencatat dua percobaan dan satu hasil `succeeded` yang dikonfirmasi provider sintetis. |

Worker menyimpan observasi `matched`, `mismatch`, atau `unavailable` pada referensi job. Pemenuhan, refund dan status tagihan tetap berada di F03-05. Pemulihan klaim pra-upgrade yang ambigu memerlukan verifikasi operator karena commit lama tidak menyimpan fingerprint atau proyek asal. Pengujian memakai proyeksi sintetis dan RPC bentuk Studio lama. [Panduan recovery](../../services/core/api/README.md#recovery-operations) · [Kontrak lookup Xendit](https://docs.xendit.co/apidocs/get-payment)

### Hasil regresi setelah review kelima

Basis `7346bf89c522d8b80e881e3e5e449cb65e65f875`. Codex membangun kandidat pada 5 Desember 2026 WIB dengan Windows 11 dan Rust 1.100.0. `cargo build --locked --offline -j 1 -p kemxtri-core-api -p kemxtri-core-worker` dan `cargo test --locked --offline -j 1 -p kemxtri-core-api -p kemxtri-core-worker` berakhir dengan exit 0. Runner memakai Node 26.13.1 dan PostgreSQL 17.12 pada loopback.

| Executable | SHA-256 |
| --- | --- |
| Core API | `af0cc8eeb99b389607cf14c4fc9200a7fc5c14cd576d0980ad2652a0ee58273d` |
| Core Worker | `fb621fe06f2a4c13f910509f85021d413bc2bced0a114be444bc47ff290d6df8` |
| Pembanding integrasi F01-03 | `986e077c9663df922755229dabf0aea112c3f8a4c460314facfc85f15324ad73` |
| Tes pustaka Core, termasuk wipe | `892e15c4da4da67aecb07163c70b03042ca85f4ae2d6d049e3948221ac8fba22` |

`node tests/contract/f01-08-runtime.mjs <pg-bin> <core-api> <worker>` lulus 20 checkpoint F01-08 dan seluruh pembanding F01-03 serta F01-04 masing-masing 5/5. Pemeriksaan Compose, format Rust, dan syntax Bash/Node lulus. [Runner native](../../tests/contract/f01-08-runtime.mjs)

Fixture Bash mencatat kandidat terverifikasi dan meninggalkan jurnal deploy seolah proses terhenti sebelum penghapusan jurnal. Salinan skrip pada tree sebelumnya `0f4255f3d9ecd425bb75efd66e15fcdd0e392342` gagal memilih layout predecessor. Kandidat baru memilih layout kompatibel yang tercatat, mempertahankannya saat startup pertama gagal, dan sukses pada retry. Jalur deploy gagal juga tetap lulus. Oracle 8/8 dan PGlite kembali lulus. [Fixture rilis](../../tests/contract/f01-08-release.sh)

| Regresi native | Observasi tersamar |
| --- | --- |
| Sufiks retry Studio | Sufiks berbeda menggunakan satu klaim untuk proyek, wristband, dan penghapusan lama. Retry sebelum dan sesudah keputusan Owner menjaga wristband yang dibuat ulang. PostgreSQL menunjukkan nol klaim alias dan tidak ada penghapusan tambahan. Percobaan dengan 404 boleh diulang setelah prasyarat ada dengan intent sama. Sufiks yang mengganti parameter atau jenis mutasi menerima 409. |
| Bukti ACK fakta | Dua proyeksi dari pelaku yang sama dibuat dalam jendela waktu yang sebelumnya dianggap bukti. Retry memakai klaim fingerprint kosong milik proyek pertama dan isi proyek kedua. Core mengembalikan 409 dan membiarkan fingerprint asli kosong. ACK fakta historis yang benar menunggu keputusan Owner melalui referensi review dan kemudian mereplay `null`. |
| Otorisasi retirement | Perangkat yang kehilangan lock proyek mendapat 409 `error.studio.locked` dan kode tetap aktif. Tidak ada klaim final sebelum hak pulih. Retry dengan ID sama setelah lock dilepas membuat satu retirement. Jalur `codes:null` tetap membutuhkan otoritas penghapusan dan pengecekan akses terkini. |
| Desimal provider | Dua representasi JSON dari nominal sintetis `9007199254740993.25`, termasuk bentuk eksponen, menghasilkan satu baris inbox tanpa konflik. PostgreSQL menyimpan nilai bertipe JSON number. Perbedaan `0.01` membuka review, dan lookup GET dengan trailing zero mencocokkan nominal asal secara eksak. Fixture juga mengulang recovery Worker setelah GET dan redaksi hasil operasi. |

### Hasil regresi setelah review keenam

Basis `7346bf89c522d8b80e881e3e5e449cb65e65f875`. Codex membangun pada 5 Desember 2026 WIB di Windows 11 dengan Rust 1.100.0. `cargo build --locked --offline -j 1 -p kemxtri-core-api -p kemxtri-core-worker` dan `cargo test --locked --offline -j 1 -p kemxtri-core-api -p kemxtri-core-worker` berakhir dengan exit 0. Runner Node 26.13.1 menjalankan binary beku pada PostgreSQL 17.12 di loopback.

| Executable | SHA-256 |
| --- | --- |
| Core API | `eea7fffa9e1075c052ece816bae53eb4157e2b086209485fbde87c02abdb5657` |
| Core Worker | `c0b23e84d89dee1bc947ad5b902c7c423d98497731090b00d9dc46133be3f54a` |
| Pembanding integrasi F01-03 | `af4eccd9001fca93affe2cf3a5a64132263430c74b5d4e1f518f4d5102070e96` |
| Tes pustaka Core, termasuk wipe | `ee61ac9084f6793760f96cbad63230e2be2e1fb8966a67610e9b96d5b2e7f26b` |

`node tests/contract/f01-08-runtime.mjs <pg-bin> <core-api> <worker>` selesai dengan exit 0. PostgreSQL lulus 21 checkpoint F01-08, pembanding F01-03 lulus 5/5 termasuk wipe dan dump/restore, dan kontrak F01-04 lulus 5/5 dengan SSE Worker. [Runner native](../../tests/contract/f01-08-runtime.mjs)

Fingerprint file runner Bash, skrip rilis dan Compose identik dengan kandidat `c56a3927` yang sudah lulus tiga skenario rollback dan validasi konfigurasi. Oracle 8/8 serta fixture penyimpanan PGlite kembali lulus pada kandidat ini.

| Regresi | Hasil PostgreSQL dan Core |
| --- | --- |
| Mutasi retirement | Lock perangkat lain menolak request tanpa key, key standar, dan key outbox Studio. Jalur tanpa key dengan `codes:null` juga menolak. Kode tetap aktif ketika akses hilang. Setelah akses pulih, operasi lama dan baru tetap menerima bentuk respons `200 null`. |
| ACK retirement | Core menyimpan proyek yang diperiksa pada hasil baru. Retry dengan sufiks lain ditolak setelah lock berpindah. ACK legacy tanpa binding masuk review sebelum dapat dikonfirmasi Owner. Pencabutan izin proyek sesudah konfirmasi kembali menolak replay. |
| Penghapusan setelah purge | Fixture membuat proyeksi proyek dan wristband, meniru transaksi Hub F01-05 yang sudah commit berikut audit dan hasil lama, menjalankan SQL hard purge tujuh hari dari basis, lalu memulihkan kedua ID. Core baru menahan kedua delete di review durable. Owner mengakui ACK tanpa menjalankan delete. Kedua proyeksi tetap ada dan tidak muncul otoritas retirement tambahan pada wristband. Delete pertama yang mempunyai riwayat audit lengkap tetap berjalan untuk klien lama. |
| Batas desimal | Acceptance mengirim `1e-1022` sebagai capture sintetis, menyimpan representasi desimalnya sepanjang 1.024 karakter, lalu mencocokkan lookup setelah restart Worker. Intake menolak `1e-1024` sebelum menyimpan inbox. |

### Hasil regresi setelah review ketujuh

Basis `7346bf89c522d8b80e881e3e5e449cb65e65f875`. Codex membangun pada 5 Desember 2026 WIB di Windows 11 dengan Rust 1.100.0. `cargo build --locked --offline -j 1 -p kemxtri-core-api -p kemxtri-core-worker` dan `cargo test --locked --offline -j 1 -p kemxtri-core-api -p kemxtri-core-worker` berakhir dengan exit 0. Pengujian binary beku memakai Node 26.13.1 dan PostgreSQL 17.12 pada loopback.

| Executable | SHA-256 |
| --- | --- |
| Core API | `4c9af8ff1f39b9d403610d29a32e3d17a5065de7c6f8f7c45b0a887e1ce6732f` |
| Core Worker | `ebd14565ece996372541f360e8abab430a899aa8caf94f7126f48556aefd0833` |
| Pembanding integrasi F01-03 | `03f9db28f8742818e5744ec3bb5a5f05eb3a1d8f091dbb729f0cbde89eb9606d` |
| Tes pustaka Core, termasuk wipe | `5f662e4b91094b8f44aa3a84c2279c9a82e5fdf9b88f2e7da592919d1bfc12d0` |
| Harness SQLite Studio | `ba26aaf69d8645998e181db93d9e449be3928456edd2a6a96ea27f002450d358` |

`node tests/contract/f01-08-runtime.mjs <pg-bin> <core-api> <worker>` lulus 25 checkpoint, empat pembanding F01-03 termasuk wipe dan dump/restore, serta lima kontrak F01-04 dengan SSE melalui Worker. Bukti baru memakai `studio` v7 bawaan dan `system` v3. Migrasi eksperimental penanda riwayat registrasi pada kandidat sebelumnya sudah digantikan oleh pemisahan namespace, sehingga uji khusus kolom tersebut ikut dihapus. Tiga jalur fixture Bash, validasi Compose dan oracle 8/8 lulus. [Runner native](../../tests/contract/f01-08-runtime.mjs) · [Runner rilis](../../tests/contract/f01-08-release.sh)

`cargo test --offline -j 1 --manifest-path <temp>/Cargo.toml legacy_and_new_roots_stay_stable_when_retry_changes_the_suffix` lulus 1/1. Harness mengompilasi modul outbox Studio sebenarnya, memuat DDL `sync_outbox` dari migrasi aktual ke SQLite in-memory, dan menjalankan tes modul tanpa membangun desktop. Tes membuktikan UUIDv7 lama, UUIDv4 baru, perubahan sufiks, dan pemilihan namespace HTTP. Fixture PGlite juga kembali lulus. [Tes antrean Studio](../../apps/native/studio/src-tauri/src/sync/outbox.rs) · [DDL SQLite](../../services/core/modules/project-file/src/db.rs)

| Regresi | Observasi |
| --- | --- |
| Provenance Studio | Klien baru memakai UUIDv4 dari antrean dan mengirim ke route outbox khusus. Core menolak UUIDv4 pada RPC lama dan UUIDv7 pada route baru. Basis F01-05 belum memiliki route tersebut. Payload dan key UUIDv7 lama dipertahankan. Setelah transaksi lama dipurge, replay delete dan retirement yang dahulu sukses sebagai no-op membiarkan proyeksi dan kode yang baru dibuat tetap utuh. Replay fakta lama juga membiarkan fakta terbaru utuh. |
| Persetujuan Owner dan izin | Proyek tempat wristband kini berada tersimpan sebagai petunjuk. Owner mengonfirmasi proyek asal yang berbeda. Replay selanjutnya memeriksa proyek yang diverifikasi. Fakta pada proyek berbundle dengan lock kosong tetap bisa direplay. Retirement yang memerlukan holder dapat diulang dengan key yang sama setelah checkout. |
| Retirement bulk | Pemanggil yang berizin tanpa otoritas penghapusan gagal memensiunkan `codes:null` pada ketiga bentuk request. Penghapusan yang terotorisasi mengizinkan bulk melalui alur normal. |
| Retensi produksi | Hasil sukses `production_event` dan `production_return` tetap bisa direplay dengan sufiks baru sesudah purge. Event dicoba lagi setelah return juga mendapat hasil historisnya. |
| Outbox dan SSE | Stock movement menyimpan satu event untuk inventaris dan keuangan. Worker dihentikan sebelum commit dan API direstart sebelum dispatch. Pelanggan SSE menerima refresh keuangan setelah Worker kembali. Check-in bundle dengan respons yang direplay membuat satu job refresh, lalu job diselesaikan Worker. |

### Hasil regresi setelah review kedelapan

Basis `7346bf89c522d8b80e881e3e5e449cb65e65f875`. Codex membangun pada 5 Desember 2026 WIB di Windows 11 dengan Rust 1.100.0. `cargo build --locked --offline -j 1 -p kemxtri-core-api -p kemxtri-core-worker` dan `cargo test --locked --offline -j 1 -p kemxtri-core-api -p kemxtri-core-worker` selesai dengan exit 0. Pengujian memakai Node 26.13.1 dan PostgreSQL 17.12 di loopback.

| Executable | SHA-256 |
| --- | --- |
| Core API | `450088de0985b5096a585a8ae69979cbcb3de1a9b456e990220bae0abae372ef` |
| Core Worker | `010e8a46a469cca2b60b7c0cbb06475a08899941974f28b7b42f3b9354ef1ebf` |
| Pembanding integrasi F01-03 | `e20a2fe873766ed24f1cb30700e85d265309d939575abd50d186e1c20caf5d8e` |
| Tes pustaka Core, termasuk wipe | `482e06d70771e1e287247ab08134abfb8749a123c81cefe8601945c7c3f827be` |
| Harness SQLite Studio | `cb4276fe07f14303c241eeb7a06051e50eb65d9fa603b2a1c413a8aee169389e` |

`node tests/contract/f01-08-runtime.mjs <pg-bin> <core-api> <worker>` selesai dengan exit 0. Lulus 28 checkpoint PostgreSQL, pembanding F01-03 4/4 dan F01-04 5/5. Writer fallback mengecek payload v4 lengkap dan mempertahankan replay v7 yang kompatibel. Skrip rollback, Compose, parser webhook dan lookup Xendit identik dengan tree `f53ade0` yang lulus fixture rilis dan provider sintetis. [Runner native](../../tests/contract/f01-08-runtime.mjs)

`cargo test --locked --offline -j 1 --manifest-path <temp>/Cargo.toml outbox::tests` lulus 2/2. Harness mengompilasi modul Studio yang asli dan memakai DDL `sync_outbox` aktual pada SQLite in-memory. Uji kedua mengubah status kode lokal sesudah percobaan awal, menaikkan sufiks, dan memastikan daftar v4 yang dikirim tetap sama. PGlite kembali lulus. [Tes SQLite](../../apps/native/studio/src-tauri/src/sync/outbox.rs)

| Regresi | Observasi PostgreSQL |
| --- | --- |
| Resolusi intent lama | Owner menerapkan satu fakta v7 dan satu delete v7 pada generasi yang diperiksa. Payload berbeda, generasi yang sudah berubah, apply ulang, dan apply atas klaim historis yang sudah 200 menerima 409. Retry atas 404 yang sudah terikat fingerprint berhasil sesudah prasyarat tersedia, tetap terbatas pada intent asal. |
| Retirement v4 | Retry persis sama menerima `200 null`. Perubahan daftar dan perubahan menjadi `codes:null` menerima 409, termasuk pada sufiks baru. Delete atas kode yang terdaftar sebelum fakta wristband menghasilkan otoritas generasi. Registrasi selanjutnya di luar generasi memerlukan review dan tetap aktif. |
| ACK fakta dan produksi | Owner yang mengajukan proyek berbeda untuk fakta ditolak. Setelah persetujuan yang sah, perpindahan lock pada proyek tersimpan kembali menahan replay. Report produksi pra-upgrade yang sudah diretur pulih setelah klaim dipurge. Payload berbeda ditolak. Tombstone return tanpa report tidak menghasilkan ACK report. |

### Hasil regresi setelah review kesembilan

Basis `7346bf89c522d8b80e881e3e5e449cb65e65f875`. Codex membangun pada 5 Desember 2026 WIB di Windows 11, Rust 1.100.0. `cargo build --locked --offline -j 1 -p kemxtri-core-api -p kemxtri-core-worker` dan `cargo test --locked --offline -j 1 -p kemxtri-core-api -p kemxtri-core-worker` selesai dengan exit 0. Pengujian memakai Node 26.13.1 dan PostgreSQL 17.12 pada loopback.

| Executable | SHA-256 |
| --- | --- |
| Core API | `8eb508cd671235763f9b83c7c0e6ef8b9bcab81da53fc6b4257fb0b55ff06c08` |
| Core Worker | `242037449068cb4368a120916d3b195c98dc81d5c7faffb2e2f7893a614ea79f` |
| Pembanding integrasi F01-03 | `823b9f876aceafe1aec50c8b706433b5c955319cf5d45555cbdb8a12131cc75c` |
| Tes pustaka Core, termasuk wipe | `52d11788a355fd9a60f707b2ca203191d62ef69e801804f0cbb92a293db5be01` |
| Harness SQLite Studio | `3c744ebae365656426c6beeabe16972ae20c4e6d8e3f358839989a266a33c6c6` |

`cargo test --locked --offline -j 1 --manifest-path <temp>/Cargo.toml outbox::tests` lulus 2/2. Test harness mengompilasi modul outbox dengan DDL SQLite aktual di memori. Payload retry mempertahankan daftar awal dan bukti generasi yang disimpan. Skrip rollback, Compose, parsing webhook, dan lookup Xendit identik dengan blob yang telah lulus pada tree `5f103c1`.

`node tests/contract/f01-08-runtime.mjs <pg-bin> <core-api> <worker>` lulus 30 checkpoint PostgreSQL, empat pembanding F01-03 dan lima kontrak F01-04. Oracle 8/8 dan PGlite kembali lulus. [Runner native](../../tests/contract/f01-08-runtime.mjs)

| Regresi | Hasil aktual |
| --- | --- |
| Lingkup proyek | Apply perpindahan wristband dari A ke B ditolak ketika perangkat lain memegang A dan berhasil setelah kedua scope terotorisasi. ACK berikutnya kembali ditolak ketika lock A berpindah, meski wristband telah pindah ke B. ACK delete yang menyebut A menolak B. |
| Generasi retirement | Studio membekukan daftar v4 bersama bukti generasi dari server. Fixture mengambil bukti, mendaftarkan ulang kode sebelum request mutasi pertama mencapai Core, lalu mengirim bukti lama. Core membuka review. Kode tetap aktif dan root belum pernah memiliki klaim sukses. |
| Report produksi | Core menyimpan fingerprint utuh untuk report baru. Pada report historis, jumlah berbeda ditolak sebelum maupun sesudah return. Ketiga bentuk retry terhadap referensi terpotong ditolak ketika fingerprint asli tidak tersedia. Report lengkap yang diretur tetap dapat dipulihkan. |
| SSE fallback | Klien yang terus terhubung melihat dua event Studio setelah Owner menjalankan apply fakta dan retirement. Compatibility Worker tetap dijeda, dan apply tidak membuat job refresh baru. Setelah mode normal kembali, Worker menyelesaikan job yang ditahan sebelumnya. |

### Latihan cutover dan penutupan temuan `993856b`

Codex menguji basis `7346bf89c522d8b80e881e3e5e449cb65e65f875` pada Windows 11, Rust 1.100.0, Node 26.13.1 dan PostgreSQL portabel 17.12 pada 5 Desember 2026 WIB. Build Core dan Worker memakai `cargo build --locked --offline -j 1 -p kemxtri-core-api -p kemxtri-core-worker`. Tes paket memakai `cargo test --locked --offline -j 1 -p kemxtri-core-api -p kemxtri-core-worker`, termasuk empat tes PostgreSQL yang dijalankan terpisah melalui runner native.

| Executable | SHA-256 |
| --- | --- |
| Core API kandidat | `e64741bc6005b7c4a7c8590cc4d0af8f185442bcbe0e921f79cce39bf599457b` |
| Core Worker kandidat | `1f6e9fc03f7b00b56645e8b1cd81c7ef4ffc821fffc314575b86871ff6ff12b3` |
| Core API F01-05 pada `7346bf89` | `32f1bbc4024101877a3c575e81fa5417c89f18c8795541d61463b9d957835e44` |
| Pembanding integrasi F01-03 | `e24617a477a5930ecf76c8654b555ed22c31cd93e24a6b75f67f465ff7f493b6` |
| Tes pustaka Core, termasuk wipe | `568d9850d1c1fb8057c889e25b08294a0fb45aefb66d6663c9f113003325499c` |
| Tes pustaka Studio Windows | `d76d60cf5742e5ee7827db9a4d8ef3a4254351eb14dc626571d87837b7b89202` |

`node tests/contract/f01-08-runtime.mjs <pg-bin> <core-api> <worker>` selesai dengan exit 0. Hasilnya 35 checkpoint native PostgreSQL, pembanding F01-03 4/4 termasuk wipe dan dump/restore, serta kontrak F01-04 5/5 dengan Worker. Runner memakai `F01_08_HUB_TEST_BINARY` dan `F01_08_CORE_TEST_BINARY` untuk pembanding database terpisah. Oracle kebijakan lulus 8/8, fixture SQL PGlite lulus, dan konfigurasi Compose tervalidasi dengan nilai fixture. [Runner native](../../tests/contract/f01-08-runtime.mjs)

`cargo test --locked --offline -j 1 -p kemxtri-studio --lib sync::outbox::tests` lulus 2/2 dari paket Studio aktual pada Windows. Tes mengonfirmasi root antrean lama dan baru bertahan ketika sufiks retry berubah, dan payload retirement v4 yang telah dikirim tetap sama sesudah edit lokal. Pemasangan installer Windows dan uji UI desktop penuh tetap bagian dari rollout.

| Regresi | Hasil aktual |
| --- | --- |
| Kepemilikan export run | Apply wristband dengan ID run yang dimiliki wristband lain ditolak atomik. Run asal tetap memiliki owner dan batas baris semula. Fakta tujuan tidak terbuat. |
| Registrasi bersamaan dengan retirement | Registrasi kode pertama menunggu lock PostgreSQL saat retirement tanpa baris resource mencapai akhir transaksi. Setelah kedua commit, kode baru tetap aktif. Registrasi ulang setelah pindah proyek menyimpan scope baru dan membuat token generasi lama tidak berlaku. |
| Hasil produksi historis | Klaim NULL report dan return memerlukan resolusi Owner untuk payload utuh yang sama lintas sufiks. Memo jurnal asli membuktikan referensi penuh, termasuk referensi valid tepat 60 karakter serta varian yang lebih panjang. Saat hanya prefiks tersimpan, review menolak sufiks berbeda dan menyelesaikan ACK tanpa stock movement tambahan. |
| SSE fallback | Fixture memutus dua koneksi HTTP Owner sebelum transaksi berakhir dan melepas blokir PostgreSQL. Subscriber yang tetap tersambung melihat event untuk kedua commit. Worker fallback dijeda dan Worker aktif kemudian menyelesaikan job yang tersimpan. |

Core API F01-05 dibangun dari worktree bersih melalui `cargo rustc --locked --offline -j 1 -p kemxtri-core-api --features client-types --bin kemxtri-core-api -- -C metadata=f0105_cutover_7346bf89`. Dengan `F01_08_LEGACY_API`, runner memulai executable itu pada skema v2, mengirim dua operasi melalui RPC Studio dan menghapus satu baris SQLite setelah ACK. Baris kedua disimpan dengan v7 yang sama setelah ACK hilang. Operasi v4 tetap ada di SQLite saat server lama menjawab 404. Snapshot server berubah setelah commit lama dan bertahan persis melalui migrasi v3. Owner mencocokkan ACK historis dengan key dan resource asal. Retry bersufiks mengosongkan item lama tanpa insert kedua, lalu writer baru menyelesaikan v4. Kontrol dari binary lama yang masih membuat fakta dengan root v7 tak dikenal mendapat 409 dan tidak menambah fakta.

`bash tests/contract/f01-08-release.sh` lulus untuk fallback lengkap, rollback setelah deploy sukses atau gagal, dan cutover Studio. Perubahan inventaris atau transaksi membatalkan receipt, termasuk commit yang terdeteksi setelah writer berhenti. Penolakan itu terjadi sebelum migrasi. Gerbang mencatat rilis serta layout aktif, kandidat dan fallback, hash inventaris dan snapshot klaim PostgreSQL. Daftar writer dan backup antrean diverifikasi operator, dengan latihan lokal menggunakan fixture sintetis. Aktivasi kebijakan dan pemasangan Studio di host produksi tetap keputusan rollout. [Prosedur cutover](../runbooks/PRODUCTION-DEPLOYMENT.md#cut-over-the-studio-writers-to-system-v3) · [Fixture rilis](../../tests/contract/f01-08-release.sh)

### Regresi temuan `1eb5e0c`

Codex mengulang build Core/Worker dan tes paket Core, Worker, serta Studio pada basis `7346bf89`, Windows 11, Rust 1.100.0, Node 26.13.1 dan PostgreSQL 17.12 loopback pada 5 Desember 2026 WIB. Perintah memakai `--locked --offline -j 1`. Runner native memakai kembali Core API F01-05 `32f1bbc4` dan mengganti binary kandidat serta pembanding berikut.

| Executable | SHA-256 |
| --- | --- |
| Core API kandidat | `adee24c36ecd59c20159f8b595558a2de357d7fa9197bb598e4e51722085902e` |
| Core Worker kandidat | `c2b711d0f87f6b865d5f68ca17ea9b4241162f2e304721446fabcf0703b91eeb` |
| Pembanding integrasi F01-03 | `ce29542ad03a04778af5c6c94df4f1003cac31ad2d40d9ffadbf4919e599d4b6` |
| Tes pustaka Core, termasuk wipe | `fd41bff0aef636e41a60f5d79671d70b2f899c5a3a89b12c290b63af4b2e9100` |
| Tes pustaka Studio Windows | `8d262dd0c0c995f1d49b341afed321ef579c153864603dc7e7018bf901948684` |

Runner `node tests/contract/f01-08-runtime.mjs <pg-bin> <core-api> <worker>` lulus 37 checkpoint native PostgreSQL, pembanding F01-03 4/4 dan F01-04 5/5. `cargo test --locked --offline -j 1 -p kemxtri-studio --lib sync::outbox::tests` lulus 2/2. Oracle 8/8, fixture SQL PGlite, format Rust, syntax Node dan Bash serta pemeriksaan konfigurasi Compose lulus. [Runner native](../../tests/contract/f01-08-runtime.mjs)

| Regresi | Hasil aktual |
| --- | --- |
| Produksi v7 dan root yang kehilangan klaim | Setelah Core F01-05 menerima report dan klaim dihapus sesuai purge historis, retry kandidat dengan run lain membuka review tanpa membuat run baru. Fixture pengembalian yang kehilangan klaim menjaga run lain berstatus diambil. Pada klaim NULL yang masih ada, percobaan dengan run lain yang valid mendapat referensi yang sama dengan payload asli dan tidak mengunci fingerprint. Owner mengikat payload dari arsip antrean. Dua kontrol intent terverifikasi belum diterima diterapkan masing-masing sekali, dengan respons yang sama saat retry. |
| Referensi produksi | Memo jurnal membuktikan referensi penuh. Referensi dengan spasi tepi masuk review ketika jurnal hanya menyimpan bentuk yang sudah dipangkas. Owner mengirim objek asli lebih dari 1 KiB. Perubahan referensi ditolak pada klaim terikat. |
| Retirement dan registrasi | Pemindahan wristband lewat facts membatalkan proof lama walau `xmin` baris kode tetap persis sama. Replay register dan reserve range memakai dua proyek tercatat. Ketika pemegang lock proyek asal berubah, keduanya mengembalikan penolakan sementara dan kembali sukses setelah izin pulih. |
| Pemutusan HTTP pada writer fallback | Fixture memutus koneksi kedua resolusi Owner dan satu check-in bundle setelah request mencapai transaksi. Setelah PostgreSQL commit, subscriber yang tetap terhubung menerima ketiga event. Bundle versi 1 dapat diunduh dengan isi sesuai fixture. |
| Receipt cutover | Fixture Bash menolak jurnal deploy yang masih pending, writer hidup dengan hash layout berbeda, inventaris berubah, dan transaksi tambahan. Rollback memulihkan writer terverifikasi bila drift ditemukan sesudah stop. Komparasi Compose lokal juga menghasilkan hash web yang sama sebelum dan sesudah konfigurasi dibekukan. |

### Regresi temuan `df61a15`

Codex menguji basis `7346bf89` pada Windows 11, Rust 1.100.0, Node 26.13.1 dan PostgreSQL 17.12 loopback. Build dan tes Core/Worker memakai `--locked --offline -j 1`. Runner `node tests/contract/f01-08-runtime.mjs <pg-bin> <core-api> <worker>` selesai dengan exit 0. Lulus 38 checkpoint native, F01-03 4/4 termasuk wipe dan pemulihan dump, dan F01-04 5/5. `cargo test --locked --offline -j 1 -p kemxtri-studio --lib sync::outbox::tests` lulus 3/3. Oracle 8/8 dan fixture PostgreSQL PGlite lulus. Skrip Bash, Compose dan SQL receipt mempunyai blob yang sama dengan kandidat `df61a15` yang lulus empat jalur rilis. [Runner native](../../tests/contract/f01-08-runtime.mjs)

| Executable | SHA-256 |
| --- | --- |
| Core API kandidat | `d4f5054fd08bdae38c101b6d82f5c4a17398c055adb1f3bbdf5a01544955639b` |
| Core Worker kandidat | `a9b066c4683070f8af5f33b7157776aeba1c51bee9819d92e488f8cffce42c52` |
| Pembanding integrasi F01-03 | `8152dae6cf564551cbf2bf25deb38cbce1aeeaf739fae5b89d55592c3a9d48e3` |
| Tes pustaka Core, termasuk wipe | `ca135ac76211ab225446e953177c42a5cd236a5b760cfabf6a7b4d8a5699f720` |
| Tes pustaka Studio Windows | `07116dc7f2d636b4083c69c62b5699496ec3aab668b2dbafffa3a0b64d849a75` |

- **Retirement offline.** Setelah intent tersimpan tanpa proof, registrasi ulang mengganti generasi sebelum query proof pertama bisa dilakukan. Walau Core dapat memberi proof untuk keadaan yang lebih baru, antrean mengirim payload tersimpan dan menerima referensi review stabil pada retry bersufiks. Status dan generasi baru tetap aktif. Tes paket Studio mengonfirmasi bahwa proof saat enqueue bertahan utuh, antrean offline tidak menambahkan proof, dan proof pengiriman dari build prarilis tidak diteruskan. Pengambilan proof sinkron berhenti pada kegagalan pertama dan operasi lokal tetap mengantre.
- **Produksi dengan memo dipangkas.** Fixture mengirim referensi tanpa spasi lebih dahulu. Core membuka review, menyimpan klaim tanpa fingerprint, dan tidak menulis fingerprint global run. Payload arsip asli dengan spasi memperoleh referensi review yang sama. Owner mengonfirmasi objek tersebut. Retry asli mendapat hasil historis dan varian tanpa spasi menerima 409, termasuk melalui root baru. Uji stok membuktikan tidak ada mutasi kedua.

### Receipt produksi v4 dan impor ulang

`git log master -S frozenRetirement` dan `git log --branches --tags -S frozenRetirement` memberi nol hasil untuk implementasi outbox Studio. Pencarian di semua ref hanya menemukan checkpoint internal T3. Pencarian installer pada worktree Studio F01-08 dan direktori artefak F01-08 memberi nol hasil. Bukti distribusi yang tersedia mencakup executable fixture lokal. Klien yang diuji terhadap upgrade tetap F01-05 dengan operasi v7 dan Studio kandidat dengan v4. Payload v4 dikirim apa adanya. Proof enqueue memakai domain tanda tangan khusus untuk otorisasi mutasi baru.

| Executable | SHA-256 |
| --- | --- |
| Core API kandidat | `f6ce6e6e0c3a6796dad3cb5c2946ded0e8f41a5b20021837ce99f248036a29be` |
| Core Worker kandidat | `716650d1bb03e4b92b62817092fa00a22d4d249fefe3526702579175f8321ab4` |
| Pembanding integrasi F01-03 | `f529990be350b997dc27d3e8cf7f1c9433c3ef6458c8b6731f36f13423382b87` |
| Tes pustaka Core, termasuk wipe | `5f2e41f1ad809fde26bae8b523676d67e81da485d260e6e558f094bd9f5d3fff` |
| Tes pustaka Studio Windows | `b86dd603bf7f3893902615c8d8508554ad369cce0c3490fd0685eff51a3ec6bb` |

Codex mengulang build dan tes paket Core/Worker dengan `--locked --offline -j 1` pada Windows 11, Rust 1.100.0, Node 26.13.1 dan PostgreSQL 17.12 loopback. `cargo test --locked --offline -j 1 -p kemxtri-studio --lib` lulus 4/4. Pada uji impor ulang, SQLite mempertahankan kode yang masih ada beserta waktu registrasi 20. Kode yang hilang dan UID generasi lama dikeluarkan dari daftar aktif. Loopback menerima hanya kedua kode yang dipensiunkan dan proof disimpan bersama daftar itu di antrean SQLite. Jalur `note_entered` memakai enqueue yang sama ketika penghapusan online menghasilkan daftar kode aktual. Daftar tanpa bukti disimpan untuk review.

Di PostgreSQL, kasus memo mengukur `stock_movements` sebelum retry pertama dan setelah semua resolusi. Review v4 mempertahankan `runKey` yang sudah ditemukan. Acknowledge untuk run lain milik pelaku yang sama serta varian tanpa prefiks mentah ditolak. Apply memakai run baru ditolak dan run tersebut tetap tidak ada. Acknowledge asli mengikat hasil, kemudian replay membaca hasil yang sama dengan delta stok nol. [Fixture native](../../tests/contract/f01-08-runtime.mjs)

`node tests/contract/f01-08-runtime.mjs <pg-bin> <core-api> <worker>` selesai dengan exit 0. Lulus 38 checkpoint native termasuk upgrade dari executable F01-05, pembanding F01-03 4/4 dan F01-04 5/5. Oracle 8/8 dan fixture SQL PGlite lulus. Hasil Bash 4/4 serta validasi Compose diteruskan dari kandidat sebelumnya. Skrip rilis, Compose, query cutover dan fixture Bash memakai blob yang identik.

### Retirement, reaktivasi, dan pelepasan proyek

Codex mengulang build dan tes paket Core/Worker serta Studio pada basis `7346bf89` dengan `--locked --offline -j 1`, Windows 11, Rust 1.100.0, Node 26.13.1 dan PostgreSQL 17.12 loopback. `node tests/contract/f01-08-runtime.mjs <pg-bin> <core-api> <worker>` lulus 39 checkpoint, F01-03 4/4 dan F01-04 5/5. `cargo test --locked --offline -j 1 -p kemxtri-studio --lib` lulus 6/6. Oracle 8/8, PGlite, empat jalur Bash, validasi Compose dan pencocokan kunci pesan Indonesia/Inggris lulus.

| Executable | SHA-256 |
| --- | --- |
| Core API kandidat | `0db1a11cf6ffa61954f4cb64ae812576d98759968a8bd0149a5c9d703bb727b0` |
| Core Worker kandidat | `ccf52dde53aa7186f1e9782268f8ff2d3325e263b3b4f1b8c4add0d64581c496` |
| Pembanding integrasi F01-03 | `add8ed886221c8cd03426b679be3c492533777f055f3801aa20c52c8b2386111` |
| Tes pustaka Core, termasuk wipe | `6e2a25c937ea233a8c8eec18c2de1b1ac06e9db7c95dda77606afeba93e76b99` |
| Tes pustaka Studio Windows | `bc0144f216420c95f0e035a120069a0cef80a6efa1c5d5bf46c0a28f8bd24f18` |

- **Reaktivasi lokal.** Fixture SQLite mengaktifkan kembali sebagian kode sebelum pengiriman pertama. Studio menyimpan pilihan kode yang dipertahankan bersama intent asli. Reaktivasi seluruh daftar membatalkan item yang belum dikirim. Setelah pengiriman mungkin terjadi, pilihan target tetap terikat dan reaktivasi berikutnya membatasi retry pada replay atau review. Fixture PostgreSQL memastikan retry seperti itu bisa membaca ACK yang sudah commit dan membuka review jika belum ada ACK, dengan kode yang aktif tetap utuh.
- **Update facts dan migrasi.** `studio` v8 memberi wristband generasi scope yang berubah saat ID dibuat ulang atau proyek berubah. Fixture mengubah nama dan kuantitas melalui RPC facts setelah proof tercatat. Scope tetap sama dan retirement memensiunkan hanya kode yang dipilih. Kontrol perpindahan proyek membatalkan proof, termasuk saat baris kode belum berubah. Pembanding F01-03 tetap mencocokkan data wristband sebelumnya, dengan mengecualikan kolom generasi tambahan dari checksum.
- **Check-in dan release.** Studio mencoba mengirim pekerjaan proyek sebelum melepaskan lock, memeriksa kembali antrean di bawah lock SQLite, dan menahan pelepasan jika retirement masih pending atau gagal. Tes SQLite mencakup wristband yang sudah dihapus, receipt rollback dengan project ID sendiri, dan antrean proyek lain yang tidak menghalangi release.
- **Rollback lokal.** Core mengeluarkan receipt generasi dalam transaksi registrasi atau reservasi yang berhasil. Fixture PostgreSQL memakai receipt itu untuk memensiunkan kode tak terpakai. Tes Studio membatalkan transaksi SQLite, menjatuhkan registry, dan menemukan proof asli yang sama di antrean. Cleanup menggunakan receipt tersimpan.

### Konfirmasi transaksi Studio setelah koneksi putus

Codex membangun Core API dan Worker dengan `cargo build --locked --offline -j 1 -p kemxtri-core-api -p kemxtri-core-worker`. Tes kedua paket memakai opsi yang sama. Tes integrasi yang membutuhkan PostgreSQL dijalankan oleh runner native. `cargo test --locked --offline -j 1 -p kemxtri-studio --lib -p kemxtri-dataset` lulus 7/7 di Studio pada Windows 11. Paket dataset selesai tanpa tes terdaftar. Basis Git `7346bf89`, Rust 1.100.0, Node 26.13.1, dan PostgreSQL 17.12 pada loopback.

`node tests/contract/f01-08-runtime.mjs <pg-bin> <core-api> <worker>` selesai dengan exit 0. Lulus 41 checkpoint native, F01-03 4/4 termasuk wipe dan pemulihan dump, serta F01-04 5/5 termasuk Worker dan SSE. [Runner native](../../tests/contract/f01-08-runtime.mjs)

| Executable | SHA-256 |
| --- | --- |
| Core API kandidat | `a4577ed7b06e3d0aac07a346fff53e619fa3d17c88056cbe58a4670de863e990` |
| Core Worker kandidat | `9fb9fc6310d42cccc9967227e68115d60fbafe913e3aa2806d3c305fc2f544c3` |
| Pembanding integrasi F01-03 | `e8a575d915054c0ce1bdeb348d4f630b42e85c75987681589553437a1bb496ec` |
| Tes pustaka Core, termasuk wipe | `51c53c4e2c7d48eba3c8a26df6b63d95868aac7c2c5ce501e200c679c83ee2ed` |
| Tes pustaka Studio Windows | `1a53fbcf53f532ef4cab0ccf825d2b2a47780d9422b6c524b81b53fa2ad19e5f` |

- **Retirement.** Trigger PostgreSQL menahan perubahan sebelum commit. Klien HTTP putus, transaksi pertama tetap teramati aktif, dan retry bersufiks menunggu root yang sama. Setelah commit, retry membaca hasil yang tercatat dan kode sintetis berubah status satu kali. Tes SQLite membuktikan penanda hasil yang belum pasti bertahan setelah pengiriman berakhir dan kode baru boleh diaktifkan setelah hasil dipastikan. [Runner native](../../tests/contract/f01-08-runtime.mjs) · [Tes antrean Studio](../../apps/native/studio/src-tauri/src/sync/outbox.rs)
- **Registrasi.** Receipt bisa dibaca memakai key dan payload semula setelah koneksi putus. Replay mempertahankan versi baris kode yang sama. Lookup dengan key yang belum diterima mencatat pembatalan, dan pengiriman awal yang terlambat tidak membuat kode. Tes SQLite memastikan receipt lama melewati kode yang sudah dicakup receipt yang lebih baru. [Runner native](../../tests/contract/f01-08-runtime.mjs) · [Tes antrean Studio](../../apps/native/studio/src-tauri/src/sync/outbox.rs)
- **Subset dan scope.** Fixture mendaftarkan ulang kode yang dipertahankan sebelum retirement. Generasinya berubah, kode tersebut tetap aktif, dan kode yang memang dipilih tetap dipensiunkan. Perpindahan wristband A → B → A membuat snapshot review kedaluwarsa meski versi baris kode sama. [Runner native](../../tests/contract/f01-08-runtime.mjs)
- **Release.** Lookup SQLite mengenali facts, produksi, dan delete wristband tanpa riwayat kode. Antrean yang pending atau gagal menahan pelepasan proyek sampai diselesaikan. Entri delete memakai project ID yang dicatat sebelum wristband dihapus. [Tes antrean Studio](../../apps/native/studio/src-tauri/src/sync/outbox.rs)

Oracle 8/8, tes SQL PGlite, pemeriksaan format, dan pencocokan kunci pesan Indonesia/Inggris lulus. Hasil empat jalur Bash dan pemeriksaan Compose dari kandidat sebelumnya berlaku untuk blob yang sama pada skrip rilis, Compose, SQL cutover, dan fixture Bash. Pengujian ini memakai referensi sintetis dan tidak menyentuh host atau provider produksi.

### Restart proses Studio dan antrean selama restore

Codex menjalankan `cargo build --locked --offline -j 1 -p kemxtri-core-api -p kemxtri-core-worker`, tes kedua paket dengan opsi yang sama, dan `cargo test --locked --offline -j 1 -p kemxtri-studio --lib` pada basis `7346bf89`. Lingkungan Windows 11 dengan Rust 1.100.0, Node 26.13.1, SQLite paket Studio, dan PostgreSQL native 17.12 pada loopback. Tes paket Studio lulus 12/12. Oracle lulus 8/8. Fixture penyimpanan PGlite, pemeriksaan format Rust, syntax Node, serta `git diff --check` lulus. Blob skrip rilis, Compose, SQL cutover dan fixture Bash sama dengan `479823f0`, sehingga berlaku hasil versi tersebut untuk empat jalur Bash dan validasi Compose.

`node tests/contract/f01-08-runtime.mjs <pg-bin> <core-api> <worker>` selesai dengan exit 0. Runner memakai `F01_08_LEGACY_API`, `F01_08_HUB_TEST_BINARY`, `F01_08_CORE_TEST_BINARY`, dan `F01_08_STUDIO_TEST_BINARY`. Lulus 44 checkpoint PostgreSQL/Worker, pembanding F01-03 4/4 termasuk wipe dan restore, dan F01-04 5/5 dengan SSE. Provider dan data pada run ini sintetis. [Runner native](../../tests/contract/f01-08-runtime.mjs)

| Executable | SHA-256 |
| --- | --- |
| Core API kandidat | `8650ffb182798a2e0f3bdaf369ad4ddd2d27db9f74e9277f3a160015a60d4c38` |
| Core Worker kandidat | `907a25de57dce9fbfe447aee83fc8bfa3b9e05be9811de97538110e168a91104` |
| Pembanding integrasi F01-03 | `4edb821ad78c150610b96bf8b027bf50b32b9d1a934460dadafe5fe8aeced13b` |
| Tes pustaka Core, termasuk wipe | `e38149398855b96e440286a8720162f5d9bb9406f14b21bc859fbff7fcb3e557` |
| Tes pustaka Studio Windows | `86b2a3cbcd63e1806d8668bdb5378b76147e77ab7525f67a0635fbbd81cf154e` |

- **Proses Studio berhenti setelah Core commit.** Subprocess menjalankan registrasi Studio aktual, menerima receipt Core dan keluar dengan kode 73 saat transaksi SQLite masih terbuka. Saat proses berakhir, PostgreSQL menyimpan satu klaim dan kode sintetis aktif. SQLite membatalkan edit, outbox belum berisi item, dan jurnal masih menyimpan key dan payload. Proses berikutnya membaca receipt dengan key asli, memensiunkan kode, dan mengosongkan jurnal serta outbox. Restart kedua mempertahankan satu klaim registrasi. Subprocess SQLite terpisah membuktikan marker commit mempertahankan edit yang sudah selesai dan transfer berulang tidak membuat item ganda. [Fixture runtime](../../tests/contract/f01-08-runtime.mjs) · [Tes jurnal](../../apps/native/studio/src-tauri/src/sync/registrations.rs)
- **Receipt penolakan.** Putuskan HTTP ketika reservasi range sedang menuju rollback, lalu lookup memakai key yang sama. Hasil 200 menyatakan pembatalan tanpa receipt dan jumlah baris baru tetap nol. Route asli tetap memberi 409 `numberRangeTaken`. Setelah payload hasil dipurge, lookup masih mengonfirmasi tanpa efek dan menolak payload yang berubah. [Fixture runtime](../../tests/contract/f01-08-runtime.mjs)
- **Restore, impor dan release.** Tes guard SQLite membuktikan restore tertahan untuk kode aktif selama retirement belum pasti. Setelah hasil diketahui, data bisa dipulihkan. Retirement massal yang belum dikirim dibatalkan jika data baru sudah mengaktifkan kode kembali. Project ID dari laporan produksi tetap terikat ke `productionReturn`, termasuk ketika upaya kirim belum terkonfirmasi. Delete dan retirement v7 tanpa riwayat serta return lama tanpa petunjuk proyek menahan pelepasan sampai antrean ditangani. [Tes Studio](../../apps/native/studio/src-tauri/src/sync/outbox.rs) · [Pemanggil produksi](../../apps/native/studio/src-tauri/src/server_link.rs)
- **Gelang absen.** Kode didaftarkan sebelum facts. Saat gelang belum ada, Core mencatat proof dan review. Setelah facts dan delete berjalan, gelang kembali absen dan versi baris kode tetap sama. Token scope baru tetap tersimpan. Owner tidak dapat memakai review lama, proof lama tidak dapat memensiunkan kode, dan kode tetap aktif. [Fixture runtime](../../tests/contract/f01-08-runtime.mjs)

### Startup, checkout staf, dan reset direktori

Codex menjalankan `cargo build --locked --offline -j 1 -p kemxtri-core-api -p kemxtri-core-worker`, tes kedua paket dengan opsi yang sama, serta `cargo test --locked --offline -j 1 -p kemxtri-studio --lib` pada basis `7346bf89`. Lingkungan uji memakai Windows 11, Rust 1.100.0, Node 26.13.1, dan PostgreSQL 17.12 pada loopback. Tes paket Studio lulus 14/14. Oracle 8/8, fixture SQL PGlite, format Rust, sintaks Node serta `git diff --check` lulus. `bash tests/contract/f01-08-release.sh` lulus 4/4 dan `docker compose --env-file deploy/prod/.env.example -f deploy/prod/compose.yaml config --quiet` lulus dengan konfigurasi sintetis.

`node tests/contract/f01-08-runtime.mjs <pg-bin> <core-api> <worker>` selesai dengan exit 0 setelah 46 checkpoint PostgreSQL/Worker. Pembanding F01-03 lulus 4/4 termasuk wipe dan restore, serta F01-04 lulus 5/5 dengan SSE. Runner memakai `F01_08_LEGACY_API`, `F01_08_HUB_TEST_BINARY`, `F01_08_CORE_TEST_BINARY`, dan `F01_08_STUDIO_TEST_BINARY`. Kueri hard-purge dibatasi pada kelima klaim sintetis fase lama dan memverifikasi seluruhnya terhapus. [Runner native](../../tests/contract/f01-08-runtime.mjs)

| Executable | SHA-256 |
| --- | --- |
| Core API kandidat | `ff0028f9ebfdf8b204914dd34c60d9fdf44d033cd838a5cc9b817b38bd2579a1` |
| Core Worker kandidat | `030d86341d120b6d5edd4d9295bf1a60f1d5358101aadae888001cc31b2f6499` |
| Pembanding integrasi F01-03 | `2f3acb831d1b24868cca880771dcb10139d2fc0d29d02355e9c3a90fc6ea9810` |
| Tes pustaka Core, termasuk wipe | `54813864245c4648f04db97b3d318cbbd0dabbaa99337d0916e70fa509254fc9` |
| Tes pustaka Studio Windows | `7285e468528ea4b4a498fa8cb31bdb82843d467b8fa4cb5f1de07617beb4fd64` |

- **Startup dan receipt.** Proses Studio berhenti sesudah registrasi Core commit pada gelang yang facts-nya masih di SQLite. Startup menjalankan persiapan dan drain normal. Audit mencatat retirement sebelum publikasi gelang. Restart berikutnya mempertahankan satu klaim dan tidak membuka review tambahan. [Fixture runtime](../../tests/contract/f01-08-runtime.mjs) · [Fixture Studio](../../apps/native/studio/src-tauri/src/sync/registrations.rs)
- **Pekerjaan v7.** Tes SQLite menyimpan retirement massal dengan key v7 dan `attempts=0`, menahan reaktivasi lewat restore, dan memastikan pengiriman selanjutnya meminta replay atau review dengan key asli. Runner juga membawa laporan produksi v7 dengan attempts nol sementara Core sudah mencatat run. Startup mengembalikan run yang sama tanpa mengirim ulang laporan. [Fixture runtime](../../tests/contract/f01-08-runtime.mjs) · [Tes antrean](../../apps/native/studio/src-tauri/src/sync/outbox.rs)
- **Release.** Generate mencatat proyek asal sebelum mengambil stok. Queue menahan pelepasan saat pekerjaan itu terbuka. Delete v7 tanpa proyek asal tidak dipindahkan ke proyek baru hanya karena ID gelang dipakai kembali. [Tes antrean](../../apps/native/studio/src-tauri/src/sync/outbox.rs)
- **Resolusi Owner.** Staff memegang checkout saat Owner menolak tindakan pada proyek yang berbeda, kemudian menyelesaikan review untuk proyek yang benar. Staff tetap tidak dapat menyelesaikan review sendiri. Retry staff membaca hasil yang tercatat dan checkout tetap pada perangkat yang sama. [Fixture runtime](../../tests/contract/f01-08-runtime.mjs)
- **Wipe dan otoritas delete.** Uji F01-03 menjalankan reset Studio tanpa reset registry. Gelang kembali absen, kode tetap memiliki versi dan referensi asal, dan generasi audit mengubah scope yang dipakai proof, review, serta otoritas bulk `codes:null`. Fixture RPC mengonfirmasi bahwa otoritas bulk lama gugur ketika gelang diterbitkan lalu dihapus tanpa receipt delete baru. [Uji wipe](../../services/core/api/src/import/wipe.rs) · [Fixture runtime](../../tests/contract/f01-08-runtime.mjs)

### Receipt delete dan pemulihan publikasi Generate

Codex menjalankan `cargo build --locked --offline -j 1 -p kemxtri-core-api -p kemxtri-core-worker`, tes kedua paket dengan opsi yang sama, serta `cargo test --locked --offline -j 1 -p kemxtri-studio --lib` pada basis `7346bf89`. Lingkungan memakai Windows 11, Rust 1.100.0, Node 26.13.1, dan PostgreSQL 17.12 pada loopback. Studio lulus 19/19. Oracle lulus 8/8. Fixture SQL PGlite, format Rust, sintaks Node dan `git diff --check` lulus. Skrip rilis, SQL cutover, Compose, dan fixture Bash identik dengan `651a952e` yang lulus.

`node tests/contract/f01-08-runtime.mjs <pg-bin> <core-api> <worker>` selesai dengan exit 0. Lulus 48 checkpoint PostgreSQL/Worker, pembanding F01-03 4/4 termasuk wipe dan restore, serta F01-04 5/5 dengan SSE. Runner memakai `F01_08_LEGACY_API`, `F01_08_HUB_TEST_BINARY`, `F01_08_CORE_TEST_BINARY`, dan `F01_08_STUDIO_TEST_BINARY`. [Runner native](../../tests/contract/f01-08-runtime.mjs)

| Executable | SHA-256 |
| --- | --- |
| Core API kandidat | `7138a26d08679b71efb917e75769b8cd421c798d4f8c5e81d5daf026882f889c` |
| Core Worker kandidat | `b718cde47e404448befe757396b47bddad37e38ffa76670618a3f81781c2582e` |
| Pembanding integrasi F01-03 | `b06ee125481da6691f4e5e35c5fbb2c1219bec15b8e387d6370c89d0536ff513` |
| Tes pustaka Core, termasuk wipe | `73280817328dda957730047709a2950c4cbab5e610819f2f2a6a2058a7b8b142` |
| Tes pustaka Studio Windows | `6bf003af4bf171888838559648a661f8d88eeda9e69e69d5079f5e97b1acc297` |

- **Delete dan retirement.** Studio menyimpan proyek asal dan proof generasi sejak enqueue, serta membawa root delete yang sama pada retirement. Fixture mengubah generasi reset setelah proof diambil. Delete lama masuk review dan tidak membuat receipt, lalu kode tetap aktif setelah retirement yang terlambat. Jalur sukses memerlukan receipt asal. Root atau proyek pengganti tidak mengotorisasi retirement, termasuk permintaan tanpa key yang mencoba memakai receipt terikat. [Runner native](../../tests/contract/f01-08-runtime.mjs)
- **Generate dan release.** Tes SQLite memanggil awal Generate offline sebelum render, melihat run dalam pemeriksaan release, lalu membatalkannya tanpa mengantrekan return untuk stok yang belum diambil. Fixture subprocess menyela publikasi sebelum atau sesudah PDF terbit. Pada PostgreSQL, restart Studio setelah PDF tersedia mempertahankan state `taken` dan dua pergerakan stok semula, yaitu penerimaan dan pemakaian. SQLite mengosongkan penanda publikasi setelah hash PDF terverifikasi. [Tes antrean Studio](../../apps/native/studio/src-tauri/src/sync/outbox.rs) · [Tes publikasi](../../apps/native/studio/src-tauri/src/workflows/generate.rs)
- **Claim facts.** Tes mengambil snapshot antrean, mencatat jurnal registrasi yang baru muncul, lalu mencoba klaim facts dari snapshot lama. Klaim menunggu sampai cleanup selesai. Penanda facts yang mungkin sudah terkirim tetap bertahan setelah percobaan berakhir agar registrasi tidak menyusul request yang belum mendapat hasil. [Tes jurnal Studio](../../apps/native/studio/src-tauri/src/sync/registrations.rs)
- **Return yang gagal.** Return yang masih memiliki laporan terparkir mempertahankan pasangan saat Discard, dan Retry bisa menyelesaikan keduanya. Untuk ekspor lama yang mungkin sudah terbit, Studio menampilkan keputusan eksplisit di daftar gagal. Discard mempertahankan biaya stok dan laporan asal. Retry memarkir laporan sebelum meminta pengembalian. [Tes antrean Studio](../../apps/native/studio/src-tauri/src/sync/outbox.rs)

### Regresi delete proyek dan pemulihan Generate

Pada 5 Desember 2026 sekitar 18.51 WIB, Codex menjalankan kandidat dari `impl/f01-08` dengan basis `7346bf89c522d8b80e881e3e5e449cb65e65f875` di Windows, Rust 1.100.0, Node v26.13.1, dan PostgreSQL 17.12 pada loopback. Data, alamat, provider, dan jurnal Studio seluruhnya sintetis.

- `cargo build --locked --offline -j 1 -p kemxtri-core-api -p kemxtri-core-worker` dan `cargo test --locked --offline -j 1 -p kemxtri-core-api -p kemxtri-core-worker` selesai dengan exit 0. Keempat tes Core yang memerlukan PostgreSQL dijalankan oleh runner native. `cargo test --locked --offline -j 1 -p kemxtri-studio --lib` lulus 21/21.
- `node tests/contract/f01-08-runtime.mjs <pg-bin> <core-api> <worker>` lulus 49 checkpoint PostgreSQL/Worker, F01-03 4/4 termasuk wipe dan restore, dan F01-04 5/5 termasuk SSE. Runner memakai `F01_08_LEGACY_API`, `F01_08_HUB_TEST_BINARY`, `F01_08_CORE_TEST_BINARY`, dan `F01_08_STUDIO_TEST_BINARY`. [Runner native](../../tests/contract/f01-08-runtime.mjs)
- Fixture Bash `tests/contract/f01-08-release.sh` lulus 4/4. `docker compose ... config --quiet` lulus untuk mode Worker normal dan writer kompatibilitas. Perintah ini hanya memvalidasi konfigurasi. Oracle `node --test docs/fixtures/f01-08-policy.test.cjs` lulus 8/8. Fixture `f01-08-storage.mjs` lulus di PostgreSQL 17.5 lewat PGlite dengan izin baca terbatas. `cargo fmt --all --check`, `node --check tests/contract/f01-08-runtime.mjs`, dan `git diff --check` lulus.

| Executable | SHA-256 |
| --- | --- |
| Core API kandidat | `2d12b14494e0b917bf869c1a353026bdaa4e3a7c01b14828b7a4977541d36e69` |
| Core Worker kandidat | `870555588f0334a1d39f39037d463554f5bc775637cfe6b896411da10537f8d5` |
| Pembanding integrasi F01-03 | `4cf6a40b1aa25f52ff37876a86c5c6772814754ecd353e7da1b0ba9619a89b61` |
| Tes pustaka Core dan wipe | `f6010bf181f76692f706b9aaf588352d246c758583e5d6e2565fc7366dc1a5eb` |
| Tes pustaka Studio Windows | `e6d2f4294ebe198590cd99d272ef30ba3425655b60a6b161f841c3a01699d630` |
| Core API F01-05 | `32f1bbc4024101877a3c575e81fa5417c89f18c8795541d61463b9d957835e44` |

- **Delete proyek.** PostgreSQL menerima delete anak dan induk yang membawa proof serta receipt asal. Runner juga mencoba request induk terlalu dini serta delete tanpa binding. Sesudah fixture mengganti generasi reset dan memulihkan ID lama, keduanya masuk review. Satu gelang pemulihan tetap ada dan tidak muncul receipt lama. Tes SQLite menahan delete induk selama delete anak gagal atau bulk retirement masih mengantre. Restore dan impor memakai helper delete bergenerasi untuk gelang yang dihapus dari data lokal. [Runner native](../../tests/contract/f01-08-runtime.mjs) · [Tes SQLite](../../apps/native/studio/src-tauri/src/sync/outbox.rs)
- **Generate dan stok.** Tes SQLite menggunakan timestamp ekspor lebih awal daripada marker legacy. Studio menampilkan keputusan return tanpa pengembalian otomatis. Facts tertahan selama publikasi dan sampai laporan produksi mendapat ACK. Tes proses membuat kembali SQLite dan memulihkan output sesudah crash. Pemeriksaan restore menolak snapshot tanpa export asli atau lock. File tujuan yang muncul setelah staging tetap utuh, dan publikasi dapat dilanjutkan dari staging setelah konflik dihapus. PostgreSQL tetap memiliki state `taken` dan jumlah pergerakan stok yang sama setelah restart dari PDF yang sudah terbit. [Tes publikasi](../../apps/native/studio/src-tauri/src/workflows/generate.rs) · [Runner native](../../tests/contract/f01-08-runtime.mjs)
- **Return yang gagal.** Discard ditolak untuk laporan terparkir dan return pasangannya. Tes menghapus laporan terparkir secara sintetis dan menunjukkan proteksi tetap tersimpan pada return yang telah dikonfirmasi. Retry yang berhasil menyelesaikan kedua catatan dalam transaksi SQLite. [Tes antrean](../../apps/native/studio/src-tauri/src/sync/outbox.rs)

### Retensi intent delete dan laporan produksi Studio

Pada 5 Desember 2026, Codex menjalankan ulang Core/Worker dan Studio pada worktree `impl/f01-08` dengan basis `7346bf89c522d8b80e881e3e5e449cb65e65f875`. Lingkungan Windows, Rust 1.100.0, Node v26.13.1, SQLite Studio, dan PostgreSQL 17.12 native pada loopback. Provider dan seluruh data sintetis.

- `cargo build --locked --offline -j 1 -p kemxtri-core-api -p kemxtri-core-worker` dan `cargo test --locked --offline -j 1 -p kemxtri-core-api -p kemxtri-core-worker` selesai dengan exit 0. Tes yang memerlukan database dijalankan dalam runner native. `cargo test --locked --offline -j 1 -p kemxtri-studio --lib` lulus 24/24. Oracle lulus 8/8. Fixture penyimpanan PGlite, pemeriksaan format, sintaks runner dan `git diff --check` lulus.
- `node tests/contract/f01-08-runtime.mjs <pg-bin> <core-api> <worker>` selesai dengan exit 0 sekitar 19.10 WIB. PostgreSQL/Worker lulus 51/51, F01-03 4/4 termasuk wipe dan restore, serta F01-04 5/5 termasuk SSE. Runner memakai `F01_08_LEGACY_API`, `F01_08_HUB_TEST_BINARY`, `F01_08_CORE_TEST_BINARY`, dan `F01_08_STUDIO_TEST_BINARY`. Koordinator mengulang Bash 4/4 dan validasi Compose untuk konfigurasi rollout yang tetap identik dengan `b266166b`. Tidak ada deployment atau panggilan provider nyata. [Runner native](../../tests/contract/f01-08-runtime.mjs)
- SQLite membawa antrean lama ke database staging restore. Restore membatalkan delete induk, anak dan bulk retirement yang belum terkirim ketika ID dipulihkan, lalu membuat facts. Intent v7 dan delete dengan penanda pengiriman tetap tertahan. Klaim antrean memeriksa key dan sufiks sehingga snapshot lama tidak bisa mengirim delete ketika row ID dipakai ulang. [Tes restore dan antrean](../../apps/native/studio/src-tauri/src/server_link.rs) · [Tes SQLite](../../apps/native/studio/src-tauri/src/sync/outbox.rs)
- Laporan produksi yang gagal setelah publikasi tetap menyimpan run dan key asal. Discard tidak menghilangkan laporan, facts tetap menunggu, dan Retry mempertahankan root. Reprint memvalidasi lock sewaktu membaca data, saat commit, dan saat pemulihan publikasi. Tes membedakan unlock dan lock pengganti dengan timestamp sama lewat ID riwayat lock. [Tes antrean](../../apps/native/studio/src-tauri/src/sync/outbox.rs) · [Tes Reprint](../../apps/native/studio/src-tauri/src/workflows/generate.rs)
- Runner native menyimpan dua receipt root bagi gelang yang sama. No-op kedua mempertahankan receipt pertama dan delete induk sukses. Request project delete RPC biasa dengan atau tanpa key ditolak ketika target masih ada, dan tetap sukses tanpa efek untuk proyek yang belum pernah diterbitkan. Kode generasi baru yang didaftarkan sesudah delete anak, sebelum facts dikirim, membuat induk masuk review. Satu proyek dan satu kode aktif tetap utuh. [Runner native](../../tests/contract/f01-08-runtime.mjs)

| Executable | SHA-256 |
| --- | --- |
| Core API kandidat | `1e305732b176980dc474251445986da299043c143f0e8cbe27d8e66e6d93a815` |
| Core Worker kandidat | `38b9fbc6bb34bd74c6095361c33af7ef0fbc9ff03aaa58b2240cd150eff50781` |
| Pembanding integrasi F01-03 | `2ea67ff2baf81fa7e9fb2ccf8751e8cde4b5a14adc50b52038460f5f84999877` |
| Tes pustaka Core dan wipe | `aa90a7fbf57d58b30a4ae402f44b92ae03d2df096aaeea3956990243f9361012` |
| Tes pustaka Studio Windows | `23573a6274c06b50548f5e0ac9231d712f90f67e05d93adb4f63f273eacd0a6a` |
| Core API F01-05 | `32f1bbc4024101877a3c575e81fa5417c89f18c8795541d61463b9d957835e44` |

### Restore parsial, Apply checkout asal, dan ACK produksi

Pada 5 Desember 2026, Codex menjalankan revisi di `impl/f01-08` terhadap basis `7346bf89c522d8b80e881e3e5e449cb65e65f875` pada Windows, Rust 1.100.0, Node v26.13.1, SQLite Studio, dan PostgreSQL 17.12 loopback. Provider dan data uji sintetis.

- `cargo build --locked --offline -j 1 -p kemxtri-core-api -p kemxtri-core-worker` dan `cargo test --locked --offline -j 1 -p kemxtri-core-api -p kemxtri-core-worker` lulus. Tes Core yang memerlukan database dijalankan oleh runner native. `cargo test --locked --offline -j 1 -p kemxtri-studio --lib -- --test-threads=1` lulus 25/25. Oracle lulus 8/8. PGlite, sintaks runner, format Rust dan `git diff --check` lulus. Hasil Bash 4/4 dan validasi Compose sebelumnya berlaku karena blob rollout identik.
- `node tests/contract/f01-08-runtime.mjs <pg-bin> <core-api> <worker>` selesai dengan exit 0 sekitar 19.26 WIB. PostgreSQL dan Worker lulus 53/53, F01-03 4/4 termasuk wipe dan restore, serta F01-04 5/5 termasuk SSE. Runner memakai `F01_08_LEGACY_API`, `F01_08_HUB_TEST_BINARY`, `F01_08_CORE_TEST_BINARY`, dan `F01_08_STUDIO_TEST_BINARY`. [Runner native](../../tests/contract/f01-08-runtime.mjs)
- **Restore parsial.** Antrean sintetis mula-mula berisi delete induk, dua delete gelang, dan dua bulk retirement. Memulihkan hanya satu gelang membatalkan induk serta operasi gelang yang dipulihkan. Delete dan retirement gelang yang tetap absen masih mengantre. Klaim antrean lama tetap ditolak bila row ID dipakai ulang. [Fixture SQLite](../../apps/native/studio/src-tauri/src/sync/outbox.rs)
- **ACK produksi.** Trigger SQLite memaksa rollback saat debit kuota, sesudah perintah menghapus laporan berjalan. Laporan dengan request key asal dan saldo 10 bertahan. Retry menghapus laporan dan menyisakan 6 lembar. ACK ulang mempertahankan saldo 6. [Fixture Studio](../../apps/native/studio/src-tauri/src/server_link.rs)
- **Generasi Apply.** Runner membuka review saat proyek dan gelang masing-masing absen, lalu membuat dan menghapus keduanya memakai RPC. Tombstone baru tetap ada dan Apply review lama mendapat 409 tanpa menerbitkan salah satu ID kembali. [Fixture PostgreSQL](../../tests/contract/f01-08-runtime.mjs)
- **Checkout asal.** Project delete v7 yang berasal dari perangkat lain ditolak saat Apply. Akun Staff asal yang dinonaktifkan juga tidak bisa dipakai untuk Apply. Sesudah akun aktif kembali, Owner memakai review asli sementara checkout masih dipegang Staff. Delete menghapus proyek, bundle dan checkout. Audit mencatat Owner dan retry Staff menerima ACK yang sama. [Fixture PostgreSQL](../../tests/contract/f01-08-runtime.mjs)

| Executable | SHA-256 |
| --- | --- |
| Core API kandidat | `33f1ac25c8786cd788eb498f42e0f3430091e2c705776b1bd1ae6bc393b7fd87` |
| Core Worker kandidat | `26984d52aa9037129cbf8d828450a1044857a8958ec616a0e5f662d82eb4f9e6` |
| Pembanding integrasi F01-03 | `9c3030ca5b19b56f0b8bb4e39189b554bd923849da99115926306fb406855669` |
| Tes pustaka Core dan wipe | `112d8e49a94ce932a560b10bdb2e4e1f4f644c4a13118cb69df4bbe4a4b77507` |
| Tes pustaka Studio Windows | `ed950ec0f79f4309513f7f208d75a495aa041fc4a525b34ad11586a74de49e0a` |
| Core API F01-05 | `32f1bbc4024101877a3c575e81fa5417c89f18c8795541d61463b9d957835e44` |

### Checkout delete gelang dan refresh kuota offline

Pada 5 Desember 2026, Codex menjalankan kandidat `impl/f01-08` terhadap basis `7346bf89c522d8b80e881e3e5e449cb65e65f875`. Lingkungan Windows, Rust 1.100.0, Node v26.13.1, SQLite Studio, dan PostgreSQL 17.12 native pada loopback. Data, sesi, dan provider fixture sintetis.

- `cargo build --locked --offline -j 1 -p kemxtri-core-api -p kemxtri-core-worker` dan `cargo test --locked --offline -j 1 -p kemxtri-core-api -p kemxtri-core-worker` lulus. Runner native menjalankan tes Core yang memerlukan PostgreSQL. `cargo test --locked --offline -j 1 -p kemxtri-studio --lib -- --test-threads=1` lulus 26/26. Oracle lulus 8/8. PGlite, format Rust, sintaks Node, dan `git diff --check` lulus. Blob rollout identik dengan kandidat sebelumnya, termasuk fixture Bash 4/4 dan validasi Compose normal serta fallback.
- `node tests/contract/f01-08-runtime.mjs <pg-bin> <core-api> <worker>` selesai dengan exit 0 sekitar 19.44 WIB. PostgreSQL/Worker lulus 55/55, F01-03 4/4 termasuk wipe dan restore, dan F01-04 5/5 termasuk SSE. Runner memakai `F01_08_LEGACY_API`, `F01_08_HUB_TEST_BINARY`, `F01_08_CORE_TEST_BINARY`, dan `F01_08_STUDIO_TEST_BINARY`. [Runner native](../../tests/contract/f01-08-runtime.mjs)
- **Refresh kuota saat produksi belum selesai.** Dari cache 10 lembar, ACK pertama mendebit 4 lembar dan laporan kedua memegang 1 lembar sambil menunggu review. Snapshot lama sebesar 10 tetap menyisakan 5 lembar yang boleh digunakan. Sesudah laporan kedua selesai, ACK facts lama datang setelah debit baru. Kuota tetap 3 lembar dan marker ikut disimpan saat restore. Setelah Core mengonfirmasi facts terkini, cache dapat menerima kuota baru sebesar 7. [Fixture Studio](../../apps/native/studio/src-tauri/src/server_link.rs)
- **Checkout dan receipt delete.** Runner membuka review delete gelang v7 saat Staff masih memegang checkout. Staff melepas checkout via RPC. Owner Apply mendapat 409 dan gelang tetap ada. Pada percobaan v4 terpisah, delete tanpa proof masuk review. Apply mencatat receipt root asal dengan proyek, perangkat, dan generasi kode. Retry lintas sufiks membaca ACK yang sama, bulk retirement memensiunkan kode, dan delete induk sukses dengan receipt itu. [Fixture PostgreSQL](../../tests/contract/f01-08-runtime.mjs)

| Executable | SHA-256 |
| --- | --- |
| Core API kandidat | `6ab5f11de21b06e939431502d21c6eafe260db4723f097c0dd6063c7e804086b` |
| Core Worker kandidat | `3387fc6ac788d2a2da895a2357266e64defb2cfa2daeda395e9c4c99c69f57c6` |
| Pembanding integrasi F01-03 | `6c3feb15c2f28b31804fcaf43899918f6f5bec69fd9529cc39b542c772c451c8` |
| Tes pustaka Core dan wipe | `ae641dc923e406aaab11256c0792c866111313a0f1d20625b8cef30880ca9d3a` |
| Tes pustaka Studio Windows | `8ffca040ac81c9f2d2194db8e495ba895f76eeac66c2c16a2d454e4a4fec6133` |
| Core API F01-05 | `32f1bbc4024101877a3c575e81fa5417c89f18c8795541d61463b9d957835e44` |

### Checkout aktif dan bukti ekspor untuk debit offline

Pada 5 Desember 2026, Codex menjalankan kandidat `impl/f01-08` terhadap basis `7346bf89c522d8b80e881e3e5e449cb65e65f875`. Lingkungan Windows, Rust 1.100.0, Node v26.13.1, SQLite Studio, dan PostgreSQL 17.12 native pada loopback. Data, sesi, dan provider fixture sintetis.

- `cargo build --locked --offline -j 1 -p kemxtri-core-api -p kemxtri-core-worker` dan `cargo test --locked --offline -j 1 -p kemxtri-core-api -p kemxtri-core-worker` lulus. Runner native menjalankan tes Core yang memerlukan PostgreSQL. `cargo test --locked --offline -j 1 -p kemxtri-studio --lib -- --test-threads=1` lulus 27/27. Oracle lulus 8/8. PGlite, format Rust, sintaks Node, dan `git diff --check` lulus. Bukti Bash 4/4 dan Compose normal serta fallback berlaku untuk blob rollout yang sama. Runner PostgreSQL/Worker lulus 55/55, F01-03 4/4, dan F01-04 5/5 termasuk SSE.
- **Checkout gelang.** Delete gelang v7 dan v4 yang tiba sebelum atau sesudah checkout dilepas ditolak tanpa efek, termasuk setelah checkout diambil kembali. Replay ACK historis tetap mengembalikan hasil asal. [Regresi checkout](../../tests/contract/f01-08-runtime.mjs#L1478)
- **Debit dan restore.** Fixture menyimpan backup sebelum cetak, membuat dua ekspor, dan menyelesaikan dua ACK dengan total debit 5 dari 10 lembar. Restore ditolak selama backup tidak mencakup kedua ekspor. Fixture kemudian mensimulasikan SQLite lama yang tetap membawa kedua debit. Payload yang persis cocok dengan facts SQLite lama tidak menghasilkan checkpoint, dan refresh bernilai 10 meninggalkan kuota 5. Setelah debit ketiga, ACK facts sebelumnya juga tidak membuka kuota. Ekspor terkini mencakup setiap debit dan mengizinkan penyegaran kuota. [Fixture Studio](../../apps/native/studio/src-tauri/src/server_link.rs)
- **Kompatibilitas debit v7.** Studio memakai bukti ekspor dari facts v7 asli yang sudah mengantre setelah report. Fixture menguji bahwa konfirmasi return membersihkan run yang dibatalkan tanpa menghapus bukti debit lain. Report dengan run yang sama dan request key lain juga tidak mendebit kuota dua kali. [Fixture Studio](../../apps/native/studio/src-tauri/src/server_link.rs)

| Executable | SHA-256 |
| --- | --- |
| Core API kandidat | `7d4e142749190ef305e7ded4ba5fa0210bcb72d9f4553793a8dee28ddde94aa0` |
| Core Worker kandidat | `69e4b3190d0952c2ac7500b3297436d4ff7d6a99e6a2ac8a0cb1f944001aac1c` |
| Pembanding integrasi F01-03 | `854ed09281db558b280718438197916a512e38f493af1d898b06f54f86cf09e3` |
| Tes pustaka Core dan wipe | `4ed43767f8f7bf0959430a554118caa1ef8f10b47149d69185f81f359c61eee6` |
| Tes pustaka Studio Windows | `27eaa7820ff5df5d2c8aa103d99a5936ece976ca39272240f0b7d3c722c8f54e` |
| Core API F01-05 | `32f1bbc4024101877a3c575e81fa5417c89f18c8795541d61463b9d957835e44` |

### Penerimaan akhir

Claude Opus 5.5 (effort high), reviewer pengganti selama kredit Codex habis, mereview seluruh diff secara read-only pada tree `8ef21ae737d4a3e4ec5e233b5ad7ff355fb17ffc` dengan basis `7346bf89c522d8b80e881e3e5e449cb65e65f875`. Hasilnya APPROVED tanpa temuan P0 atau P1. Reviewer mencocokkan SHA-256 kelima executable tabel terakhir dan 60 baris PASS di log runtime. Setelah review, perubahan hanya ada pada dokumen ini dan `docs/TASKS.md`.

Claude Sonnet 5.5 menjalankan pemeriksaan ulang pada tree tersebut, Windows, 5 Desember 2026, WIB. Executable `studio-test.exe --test-threads=1` dengan SHA-256 pada tabel di atas lulus 27/27. `node --test docs/fixtures/f01-08-policy.test.cjs` lulus 8/8 dan `bash tests/contract/f01-08-release.sh` lulus 4/4. `docker compose -f deploy/prod/compose.yaml config --quiet` dengan nilai env sintetis lulus untuk `KEMXTRI_COMPATIBILITY_WRITER` `false` dan `true`. `cargo fmt --all --check`, `node --check tests/contract/f01-08-runtime.mjs`, dan `git diff --check` lulus. Log tersimpan di `%TEMP%\kemxtri-f0108-export-bound-quota\post-review-checks.log`.

Batas bukti: executable tidak dibangun ulang pada pemeriksaan ulang karena kompilasi lain sedang berjalan dan memori terbatas, sehingga keterikatannya ke tree bersandar pada urutan waktu sumber dan executable. Fixture PGlite tidak diulang setelah review. Staging, host produksi, aplikasi desktop lama dengan antrean SQLite nyata, dan provider nyata belum diuji.

Temuan P2 yang diterima sebagai tindak lanjut. Ketiga temuan kode gagal ke arah aman tanpa efek ganda atau kehilangan data.

- Check-in tanpa release memperbarui baris lock sehingga proof delete yang tertunda menjadi basi dan menambah review. Review v7 yang dibuat sebelum check-in tidak dapat di-apply. Pengguna perlu mengulang delete dengan key baru. [Lock](../../services/core/modules/studio-directory/src/lib.rs) · [Proof](../../services/core/api/src/rpc/studio.rs)
- Debit report v7 tanpa facts v7 yang mengantre tidak punya bukti ekspor sehingga hanya terlepas lewat return. Belum ada jalur operator. [Studio](../../apps/native/studio/src-tauri/src/server_link.rs)
- Restore memanggil jaringan sambil memegang mutex database. Server yang tidak menjawab dapat membekukan UI sekitar 34 detik per gelang yang hilang. [Restore](../../apps/native/studio/src-tauri/src/workflows/backup.rs)

### Skenario lanjutan lintas tugas

Matriks berikut mencatat cakupan lengkap fixture persiapan. Bukti aktual yang sudah diperoleh tercatat pada bagian hasil regresi. Pengujian aplikasi desktop lama dengan antrean SQLite, rollout host, adapter Resend F01-09, serta pemenuhan, refund, dan lookup refund F03-05 tetap membutuhkan lingkungan dan adapter masing-masing.

| Kriteria | Skenario fixture |
| --- | --- |
| Restart setelah commit sebelum pengiriman | Hentikan Worker, commit operasi dan konfirmasi order + outcome + outbox dalam PostgreSQL. Sambungkan kembali pelanggan SSE dengan Worker masih mati. Pertahankan pelanggan lain tersambung selama dispatch dan cocokkan event `changed`, topik dan refresh yang dipicunya. Cocokkan ID event dan efek konsumen. Uji rollback dan crash di kedua sisi panggilan provider. Selama callback lama `invite_user` masih aktif, paksa rollback savepoint 4xx setelah registrasi callback dalam percobaan tersendiri dan amati sink sampai seluruh pekerjaan yang dipicu commit luar berakhir. |
| Retry lintas versi satu efek | Ambil respons RPC dan API dari permintaan dengan key sama dalam kedua urutan, termasuk balapan dua koneksi. Hitung perubahan bisnis dan outbox. Uji pencabutan sesi dan pencabutan izin resource dalam tenant yang sama untuk klaim baru, termasuk via fallback. Uji retry `codes_retire` dari binary Studio lama, peralihan dari Hub lama dan purge di kedua sisi batas retensi. |
| Parameter berbeda ditolak | Rekam konflik melalui RPC dan API dengan key asli. Cocokkan status/format tiap transport, jumlah efek serta fingerprint berversi. Uji ambiguitas baris lama secara terpisah. |
| Kegagalan dapat ditelusuri | Paksa lease kedaluwarsa dan uji completion lama sebelum dan sesudah reclaim, termasuk Worker lama yang masih bisa mencapai I/O. Uji timeout, backoff dan replay untuk pekerjaan yang masih layak serta dibatalkan. Cari catatan dengan referensi operasional sebagai petugas berizin dan petugas tanpa akses. Bandingkan log, respons operasi dan SSE dengan canary. Jika jalur undangan lama masih aktif, cakup log kegagalan pengiriman, fallback lokal dan origin nonlokal tanpa konfigurasi mail. [Jalur lama](../../services/core/api/src/services/users.rs) |
| Inbox dan rekonsiliasi | Rekam webhook sintetis terverifikasi yang diulang, callback yang ditolak, serta transaksi kedua. Buktikan inbox dan job ter-commit sebelum ACK. Cocokkan jumlah receipt dan efek di tiap langkah, termasuk delivery ID baru bagi transaksi lama. Konflik isi menghasilkan kasus review durable. Cocokkan lookup dengan referensi refund semula. |

Untuk penerimaan, rekam SHA build API dan Worker, versi PostgreSQL, lingkungan, waktu, penguji, perintah, ID skenario dan hasil aktual. Lampirkan jumlah record relevan dan acuan korelasi tersamar. [Rencana bukti](../architecture/TEST-AND-UAT-PLAN.md#persiapan-dan-bukti-pelaksanaan)
