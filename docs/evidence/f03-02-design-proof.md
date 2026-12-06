# F03-02 · Editor Organizer, pratinjau Studio dan persetujuan per item

Branch `impl/f03-02` di atas master `3980fa8`. Satu desain per item gelang disimpan sebagai revisi append-only di Core. Organizer membuat pratinjau dan menyetujui revisi yang persis ia lihat. Studio meninjau PDF sampel dari revisi yang sama. Checkout (F03-04) dan Studio membuka revisi yang disetujui walau katalog berubah. Tahap ini hanya pengembangan: tanpa deploy, VPS, push, atau pembelian. [F03-02](../business/TASKS.md#f03-02) · [FR-04](../business/PRD.md#fr-04) · [UAT-023](../architecture/TEST-AND-UAT-PLAN.md#uat-023)

## Pemetaan kriteria penerimaan

| Kriteria | Bukti pada kode | Uji |
| --- | --- | --- |
| Model canvas, artwork dan merge Studio menjadi satu revisi desain bersama | `kemxtri_merge::design` (`DesignRevision`, `TemplateRevision`, `ProofBinding`) dipakai Core dan mesin Studio. Posisi dari sudut kiri atas dalam mm, ukuran huruf dalam pt, warna tinta. | `f03_02_design` (9 uji), harness langkah 3 |
| Desain yang sama dari pratinjau Organizer sampai PDF Studio | PNG Organizer dan PDF Studio berasal dari satu proses render. Raster PNG 1.200 × 107 px diturunkan dari PDF yang sama. | Harness langkah 3 dan 5: hash PDF Studio sama dengan PDF yang disetujui Organizer |
| Unggah artwork privat, posisi nomor/QR, ukuran dan warna | `PUT …/artwork` memeriksa magic bytes dan mem-parse dengan renderer (PNG, JPEG, PDF satu halaman, maksimal 5 MiB). Objek tersimpan per desain dengan SHA-256 dan tidak dapat dibaca silang organizer. | Harness langkah 1, 2 dan 4 |
| Simpan revisi template/desain, hash aset, hasil persetujuan per item | Tabel `wristbands.designs`, `design_objects`, `design_revisions`, `design_decisions`. Dokumen JSON desain dan template disimpan persis seperti yang di-hash. Keputusan Organizer dan Studio unik per revisi dan tercatat di `audit.audit_logs`. | Harness langkah 8 |
| Checkout dan Studio membuka revisi yang disetujui walau katalog berubah | `approved_for_checkout` mengembalikan ikatan revisi terbaru yang disetujui. Revisi menyimpan template beserta revisinya sendiri. | Harness langkah 6 dan uji Rust `checkout_freezes_the_latest_approved_revision` |
| Perubahan terlihat di cetak butuh revisi, pratinjau dan persetujuan baru | Setiap `POST …/revisions` membuat revisi baru. Persetujuan harus menyebut hash pratinjau yang dilihat, jika tidak ditolak `stale`. Studio menolak PDF sampai kedua keputusan ada pada revisi itu. | Harness langkah 4, 5 dan 7. UI menghapus status disetujui saat input berubah |

## Titik akhir

Organizer (cookie sesi, mutasi wajib `Origin` sama dengan situs Organizer, izin `wristbands.orders.create` pada Activity desain):

| Metode dan jalur | Fungsi |
| --- | --- |
| `POST /api/organizer/designs` | Membuat desain untuk organizer, Activity dan varian katalog |
| `PUT /api/organizer/designs/{design}/artwork` | Unggah artwork privat, kembalian struk dengan SHA-256 |
| `GET` dan `POST /api/organizer/designs/{design}/revisions` | Riwayat revisi dan pembuatan revisi baru (render) |
| `GET …/revisions/{revision}/preview.png` | PNG persis yang diikat persetujuan |
| `POST …/revisions/{revision}/approval` | Persetujuan atas hash yang dilihat, idempoten |

Studio (token bearer sesi aplikasi Studio, `Access::Internal`): `PUT …/artwork`, `GET`/`POST …/revisions`, `GET …/preview.png`, `GET …/review-sample.pdf`, `POST …/review`, `GET …/sample.pdf` (hanya setelah kedua keputusan) dan `GET …/ready` di bawah `/api/v1/studio/designs/{design}`. Satu kode galat JSON `{"code": …}` dipakai untuk semua penolakan. Desain yang tidak ada dan milik organizer lain sama-sama dijawab `forbidden`.

Kode berada di `services/core/api/src/design/` (`design.sql`, `store.rs`, `routes.rs`), migrasi modul `design_revisions` pada skema `wristbands`. Aplikasi Organizer: `apps/web/organizer/src/routes/_site/_account/designs.new.tsx`, `designs.$designId.tsx`, `src/components/design-editor.tsx`, `src/lib/design-revisions.ts`. Rute `/design-preview` tetap sebagai fixture mode pengembangan yang memakai editor yang sama.

## Integritas data

- Keempat tabel menolak `UPDATE` dan `DELETE` lewat pemicu (`wristbands design records are append-only`).
- `design_objects.sha256` wajib sama dengan `sha256(bytes)` (CHECK bawaan PostgreSQL). Kunci asing mengikat revisi ke objek artwork, pratinjau dan PDF milik desain yang sama, serta ke `catalog.print_template_revisions`.
- Revisi mengunci baris desain (`FOR UPDATE`) sehingga nomor revisi berurutan tanpa balapan.
- Parameter katalog masih berstatus `assumed`. Revisi mencatat status kalibrasi itu dan UI menampilkan peringatan.

## Hasil pengujian (7 Desember 2026)

Lingkungan: Windows 11 10.0.26300, Rust/Cargo 1.100.0, Node 26.13.1, pnpm 11.25.0, Vite 8.3.8, Docker 29.9.3, PostgreSQL 17.12 (`postgres:17`). Satu pekerjaan cargo dengan `-j 1` dan `CARGO_TARGET_DIR=D:/Projects/kemxtri/target`. Semua data sintetis, kontainer PostgreSQL baru dengan nama unik per jalan.

| Gerbang | Perintah | Hasil |
| --- | --- | --- |
| Build | `cargo check --locked --offline -j 1 -p kemxtri-merge -p kemxtri-api --all-targets` dan build biner `kemxtri-api` | Lulus. `Cargo.lock` hanya menambah satu dependensi (`kemxtri-merge` pada `kemxtri-api`) |
| Format | `cargo fmt --all --check` | Lulus |
| Clippy | `cargo clippy --locked --offline -j 1 -p kemxtri-merge -p kemxtri-api --all-targets -- -D warnings` | Lulus |
| Uji kode | `cargo test --locked --offline -j 1 -p kemxtri-merge` | 9 uji lulus |
| Kontrak HTTP + DB | `node tests/contract/f03-02-design.mjs D:/Projects/kemxtri/target/debug/kemxtri-api.exe` | 9 PASS (di bawah) |
| Regresi F03-01 | `./tests/contract/f03-01-catalog.ps1 D:/Projects/kemxtri/target/debug/kemxtri-api.exe` | Lulus. Satu baris `DROP … CASCADE` kini memakai `client_min_messages = warning` karena kunci asing tabel desain ke tabel katalog menghasilkan NOTICE |
| Web Organizer | typecheck, ESLint dan prettier pada `apps/web/organizer` | Lulus setelah perubahan terakhir pada rute live |

Harness menjalankan biner Core asli terhadap PostgreSQL baru, menanam pengguna, organizer, Activity, izin dan sesi sintetis, lalu mengeksekusi:

1. Batas akses: Origin asing 403 `origin`, tanpa sesi 401 `signedOut`, organizer lain, Activity lain, dan varian tak dikenal ditolak.
2. Unggah artwork: struk berhash `a8e5e3ecba23e5b5ec024809536294b4e83d5defe42f6b833625beb110f36bb1` sama dengan byte yang dikirim. Berkas di atas 5 MiB ditolak.
3. Revisi 1 dengan template `paper-art/r1` (assumed). PNG 1.200 × 107 px berhash sama dengan pratinjau tersimpan. Tata letak tak valid ditolak (`qrZone`, `capacity` dan kolom tak dikenal). Kode `prefix`, `numberZone` dan `artwork` dicakup uji pustaka `f03_02_design`, bukan harness HTTP.
4. Persetujuan butuh hash pratinjau yang tepat dan izin organizer. Pengulangan mengembalikan keputusan pertama.
5. PDF Studio ditolak (409 `approvalRequired`, `reviewRequired`) sampai persetujuan Organizer dan tinjauan Studio ada. Setelah itu hash PDF sama dengan PDF yang disetujui.
6. Katalog memasang template r2 (modul QR ≥ 0,6 mm): r1 tetap terbuka byte per byte, sedangkan tata letak yang sama kini gagal `qrZone`.
7. QR digeser (x 186 mm, y 3,6 mm, 12,7 mm) menjadi revisi 2 dengan hash baru dan tanpa keputusan. Studio membukanya hanya setelah persetujuan dan tinjauan baru, r1 tetap dapat dibuka.
8. `UPDATE`/`DELETE` pada keempat tabel ditolak. Empat objek tersimpan berhash sama dengan catatannya. Empat baris audit `wristbands.designs.*`.
9. Uji Rust `checkout_freezes_the_latest_approved_revision` pada basis data itu: `approved_for_checkout` membekukan revisi r2 dengan template `paper-art/r2`, organizer lain dan Studio ditolak, r1 tetap terbuka dengan id.

### Penerimaan di browser (rute live)

Core asli, PostgreSQL baru, dan Vite dev (proksi `/api`, `F03_02_HOLD` pada harness menahan lingkungan). Cookie sesi sintetis disuntik lewat proksi dev sementara karena panel pratinjau memblokir cookie. Perubahan proksi itu tidak dikomit. Hasil:

- Halaman `/designs/{id}` menampilkan riwayat revisi dari Core (Revisi 1 dan 2 berstatus disetujui dan sudah dicek Studio).
- Unggah PNG sintetis lalu pratinjau dengan QR bawaan menampilkan pesan validasi QR karena template r2 menolaknya.
- Setelah QR digeser ke x 186, y 3,6 dan 12,7 mm, Revisi 3 terbentuk (PNG 1.200 × 107 px, hash diverifikasi klien terhadap `previewSha256`) dan peringatan "nilai template masih asumsi" tampil.
- Tombol setujui mengubah status menjadi Disetujui, riwayat menampilkan "Pengecekan Studio menunggu".
- Mengubah posisi QR sesudahnya menghapus pratinjau dan status disetujui. Pada lebar 390 px tidak ada scroll horizontal.

## Sisa untuk G-VPS dan G-UJI

Butir berikut **tidak diklaim lulus**. Pengguna menunda semua uji fisik, penyedia, VPS dan printer ke gerbang. Tidak ada pembelian atau deploy.

| Gerbang | Butir | Kriteria lulus yang tepat | Cara membuktikan nanti |
| --- | --- | --- | --- |
| G-UJI | Cetak fisik dan O-06 | PDF sampel yang disetujui tercetak 225 × 20 mm pada material Art Paper. QR terbaca pemindai pada kondisi cahaya nyata dan nomor terbaca. Dimensi terukur dalam toleransi template | Cetak PDF dari `GET …/sample.pdf`, ukur dengan penggaris/kaliper, pindai QR, simpan foto dan hasil dalam dokumen bukti |
| G-UJI | Kalibrasi parameter template | Margin, modul QR minimum, kontras dan bleed per varian bukan lagi `assumed` dan memiliki catatan pengukuran | Produksi mengukur pada printer, lalu mempublikasikan revisi template terkalibrasi. Revisi desain lama tetap memakai templatenya sendiri |
| G-UJI | Penawaran varian pada produksi | Hanya varian terkalibrasi yang ditawarkan di katalog. Checkout (F03-04) menolak kombinasi fitur di luar penawaran | Lewat F03-04 setelah kalibrasi |
| G-VPS | Penyimpanan objek privat nyata | Artwork, PNG dan PDF berada di object storage privat dengan enkripsi, retensi dan pencadangan. Hash dibaca ulang sama setelah pemulihan | Ganti penyimpanan `bytea` pengembangan dengan adaptor object storage, ulangi harness pada VPS, lalu uji pemulihan cadangan |
| G-VPS | Cookie sesi dan Origin pada domain nyata | Mutasi Organizer hanya lolos dari origin situs resmi di balik proxy TLS | Jalankan langkah 1 harness terhadap domain staging |
| G-UJI | Integrasi UI Studio native | Aplikasi Studio membuka revisi lewat `ready` dan `sample.pdf` dan menolak revisi tanpa dua keputusan | F04-02 (manifest Core pada jalur cetak Studio). Di sini hanya API dan kontrak HTTP yang diuji |
| G-UJI | Pemetaan izin produksi | Izin Studio untuk tinjauan teknis dipetakan ke `platform.production.manage` atau grant khusus yang disepakati | Keputusan produk, lalu uji akses dengan akun Studio nyata |
| G-UJI | Checkout memakai ikatan beku | Item pesanan menyimpan `ProofBinding` dan `approved_for_checkout` dipakai dalam transaksi checkout | F03-04. Fungsi dan uji Rust sudah ada di sini |

## Tindak lanjut dari review independen

Review Sonnet 5.5 High menyatakan APPROVED tanpa P0/P1. Perbaikan yang sudah masuk: artwork yang dikosongkan di editor tidak lagi terbawa ke revisi berikutnya, dan klaim harness diluruskan. Catatan terbuka (bukan syarat merge) dan pemiliknya:

| Catatan | Pemilik |
| --- | --- |
| Checkout membekukan revisi disetujui terbaru, sedangkan `ready` Studio mengikuti revisi yang sudah disetujui dan ditinjau. Checkout dan Studio harus memakai id revisi beku eksplisit, dan checkout menolak bila ada revisi lebih baru yang belum disetujui | F03-04, F04-02 |
| Margin 1 mm dan kontras QR 4,5 adalah konstanta kode. Setelah kalibrasi katalog perlu kolom parameter sendiri agar status `calibrated` tidak menyembunyikan peringatan asumsi | G-UJI |
| Kuota dan batas laju unggah/render, batas badan khusus rute JSON, pemisahan peran pemilik dan runtime, serta pemicu `BEFORE TRUNCATE` | G-VPS |
| Jumlah halaman dan rasio PDF baru diperiksa saat revisi dibuat, bukan saat unggah | F03-04 |
| Uji kontrak untuk sesi `SessionApp::Studio` dengan `ACCESS_ENFORCEMENT=true`, konkurensi nomor revisi, dan artwork lintas desain | F04-02 |
| UI: pesan galat 401 dan 500, penyegaran riwayat setelah render, membuka atau menyetujui revisi lama | F03-04 |

## Reproduksi

```powershell
$env:CARGO_BUILD_JOBS = '1'
$env:CARGO_TARGET_DIR = 'D:/Projects/kemxtri/target'
cargo build --locked --offline -j 1 -p kemxtri-api --bin kemxtri-api
node tests/contract/f03-02-design.mjs D:/Projects/kemxtri/target/debug/kemxtri-api.exe
```

Untuk uji browser: jalankan harness dengan `F03_02_SITE_ORIGIN=http://localhost:3002` dan `F03_02_HOLD=<berkas>`, lalu jalankan `KEMXTRI_DEV_SERVER=<core dari berkas> pnpm --filter @kemxtri/web-organizer dev`. Hapus berkas hold untuk mengakhiri dan membersihkan kontainer.

Rute fixture `/design-preview` dan renderer contoh `examples/f03_02_preview.rs` dengan `tests/contract/f03-02-preview.mjs` dipertahankan untuk pemeriksaan editor tanpa Core.
