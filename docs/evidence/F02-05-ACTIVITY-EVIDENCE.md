# F02-05 · Bukti pengujian Activity privat dan publikasi

Cakupan kode: modul Core `kemxtri-activities` (domain, skema, penyimpanan), rute HTTP Core, halaman kelola di Organizer dan halaman publik di Main. Semua pengenal, akun, gambar, dan nilai pada bukti ini sintetis. Bukti perangkat keras, penyedia nyata, dan VPS tidak diklaim lulus. Sisanya ada di bagian [Sisa untuk G-VPS dan G-UJI](#sisa-untuk-g-vps-dan-g-uji).

## Yang dibangun

| Lapisan | Isi | Berkas |
| --- | --- | --- |
| Core · domain | Status (`DRAFT`, `PUBLISHED`, …), visibilitas privat/publik, aturan sunting hanya pada draf, `check_publish` (nama, jadwal, persetujuan organizer), gerbang penjualan publik (terbit, publik, jadwal, organizer disetujui, tiket dibuka pada `now`; mulai termasuk, selesai tidak termasuk), jadwal berzona IANA yang menolak jam ambigu atau hilang saat DST | [lib.rs](../../services/core/modules/activities/src/lib.rs) · [schedule.rs](../../services/core/modules/activities/src/schedule.rs) |
| Core · skema | Migrasi `activities` v1: kolom status, visibilitas, nama, deskripsi, lokasi, venue, jadwal, zona, revisi; CHECK (draf selalu privat, terbit harus lengkap); tabel `activities.media`, `ticketing.ticket_types`, `activities.create_operations` (kunci idempotensi); izin `activities.publish` dipasang dan dicabut oleh trigger mengikuti keputusan persetujuan organizer | [schema.sql](../../services/core/modules/activities/src/schema.sql) |
| Core · penyimpanan | Buat draf idempoten, simpan draf dengan revisi (konflik 409), terbitkan, ubah visibilitas, media (PNG/JPEG/WebP, dicek isi byte, maks 2 MiB), kueri publik dengan batas 100, kunci advisory per Activity | [store.rs](../../services/core/modules/activities/src/store.rs) |
| Core · HTTP | `/api/v1/organizers/{o}/activities…` (sesi + origin sama, izin dari membership organizer terpilih lewat `require_tenant_permission`) dan `/api/v1/activities…` publik tanpa sesi. Respons publik tidak memuat `organizerId`, revisi, atau kuantitas. Media dikirim dengan `nosniff` dan CSP `default-src 'none'; sandbox` | [activities.rs](../../services/core/api/src/activities.rs) · [authorization.rs](../../services/core/api/src/authorization.rs) |
| Core · izin pemilik | Pemilik mendapat `activities.read/create/edit` dan `wristbands.orders.create`. Pemilik tidak mendapat izin publikasi atau pembayaran dari sini, izin `activities.publish` baru ada setelah aplikasi organizer disetujui | [onboarding.rs](../../services/core/modules/organizer/src/onboarding.rs) |
| Organizer | Daftar dan buat Activity (kunci idempotensi dipakai ulang sampai berhasil), editor rincian, jadwal berzona, tiket, unggah media, tautan desain gelang, tombol terbitkan dan visibilitas dengan alasan penghalang, pesan galat EN/ID | [activities.ts](../../apps/web/organizer/src/lib/activities.ts) · [activity-editor.tsx](../../apps/web/organizer/src/components/activity-editor.tsx) · [activities-page.tsx](../../apps/web/organizer/src/components/activities-page.tsx) |
| Main | `/activities` (daftar) dan `/activities/{id}` (detail) membaca API publik dan memformat waktu pada zona Activity dan harga dalam rupiah. Activity yang tidak memenuhi syarat penjualan menghasilkan 404 | [activities-api.ts](../../apps/web/main/src/activities-api.ts) · [activities.tsx](../../apps/web/main/src/activities.tsx) |

Zona waktu IANA dibundel ke dalam biner (`jiff` dengan `tzdb-bundle-always`), sehingga image Core di Linux tidak bergantung pada paket tzdata sistem.

## Lingkungan dan penguji

| Catatan | Nilai |
| --- | --- |
| Basis dan cabang | `impl/f02-05` pada master `3528081f`, perubahan lokal sampai commit akhir |
| Sistem | Windows 11 Pro `10.0.26300`, Rust `1.100.0`, Node `26.13.1`, pnpm `11.25.0` |
| Database | PostgreSQL `17.12` di Docker (`postgres:17`), kontainer baru dengan volume unik, role aplikasi non-superuser `kemxtri_app`, tanpa data lama atau arsip |
| Penguji | Claude Sonnet 5.5 (High), 7 Desember 2026 |
| Kerja cargo | `CARGO_BUILD_JOBS=1`, `CARGO_TARGET_DIR=D:/Projects/kemxtri/target` |

## Hasil pengujian

Hasil rinci tiap gerbang pada commit akhir dicatat di bagian [Gerbang akhir](#gerbang-akhir).

### Uji penerimaan HTTP (UAT-001)

Perintah: `cargo test --offline -j 1 -p kemxtri-api --test f02_05_activities -- --ignored --test-threads=1` dengan `KEMXTRI_F02_05_DATABASE_URL`, `DATABASE_URL`, `DATA_DIR`, `ORGANIZER_DOCUMENT_MAX_BYTES=2097152`. Uji menjalankan router sungguhan di dalam proses terhadap PostgreSQL baru dengan akun sintetis: pemilik Alpha (Personal, disetujui) dan Beta (Organization, dalam peninjauan), pemilik Gamma, pembeli, dan staf.

| Kasus | Hasil yang diperiksa |
| --- | --- |
| Izin dan konteks | Tanpa sesi, pembeli, staf, dan pemilik organizer lain ditolak. Penulisan tanpa origin sama ditolak. ID organizer atau Activity asing, tidak dikenal, atau cacat semuanya 403 tanpa membocorkan keberadaan |
| Draf privat | Organizer dalam peninjauan boleh membuat, membaca, dan menyunting draf serta tiket. Draf tidak muncul di daftar publik dan URL publiknya 404 |
| Jadwal | `2030-01-02T00:30` `Asia/Jakarta` terbaca kembali sebagai `2030-01-01T17:30:00Z`. Zona buruk dan jam ambigu saat DST ditolak. Instan dengan offset menyelesaikan jam yang dilewati |
| Media | SVG, tipe berlabel salah, dan berkas melebihi batas ditolak. Berkas yang diterima disajikan dengan `nosniff` dan CSP |
| Publikasi | Tanpa grant `activities.publish` ditolak. Dengan grant yang diberikan manual saat organizer belum disetujui tetap ditolak (`approvalRequired`). Setelah persetujuan, terbit. Dua permintaan terbit bersamaan menghasilkan satu 200 dan satu 409 |
| Setelah terbit | Sunting ditolak (`notDraft`). URL publik, daftar, dan media tampil tanpa `organizerId`, revisi, atau kuantitas. Visibilitas privat menyembunyikannya seketika |
| Gerbang penjualan | Batas jendela tiket pada presisi mikrodetik: buka termasuk, tutup tidak termasuk |
| Pencabutan | Penolakan aplikasi mencabut grant publikasi dan menyembunyikan Activity pada permintaan berikutnya. Persetujuan ulang memulihkan keduanya. Pencabutan membership atau grant menghentikan akses |
| Idempotensi dan revisi | Buat dengan `Idempotency-Key` sama menghasilkan satu Activity (201 lalu 200). Revisi kedaluwarsa menghasilkan 409 |
| Audit | Baris audit `activity_publish` tercatat |

### Regresi pada modul yang disentuh

Tiap uji memakai database baru: `f01_07_tenant_authorization`, `f01_07_access`, `f02_01_onboarding`, `f02_02_verification`, `f02_03_queue`, `f03_03_uid_capacity`, `f01_03_hub_data` (`prepare_legacy_copy` lalu `upgrade_legacy_copy` pada database yang sama, `empty_tenants_and_rollback` pada database kosong lain), dan kontrak `tests/contract/f03-02-design.mjs` (menyisipkan Activity lewat SQL dan menjalankan `f03_02_design_store`). Daftar versi migrasi pada `f01_03_hub_data` kini berakhir dengan `("activities", 1)` dan sidik jari data lama mengecualikan modul `activities`.

### Front end

`node --test apps/web/organizer/tests apps/web/main/tests`: 36 lulus, 0 gagal, termasuk parser ketat respons Core, pengiriman ulang instan tiket yang tidak diubah, validasi formulir, pemakaian ulang kunci idempotensi saat buat ulang, pemetaan kunci galat ke pesan EN dan ID, serta pemformatan waktu dan rupiah di Main. Pengujian ini menemukan satu cacat yang sudah diperbaiki: `Intl.DateTimeFormat` menolak `dateStyle` dikombinasikan dengan `timeZoneName`, sehingga `formatMoment` di Main kini memakai opsi bidang eksplisit. `tsc --noEmit`, ESLint, Prettier, dan `vite build` lulus untuk Organizer dan Main.

## Gerbang akhir

Dijalankan pada kode final, 7 Desember 2026, dengan `CARGO_BUILD_JOBS=1`. Setiap uji PostgreSQL memakai database baru pada kontainer `postgres:17` (17.12) dengan role non-superuser.

| Gerbang | Hasil |
| --- | --- |
| `cargo fmt --all --check` | Lulus |
| `cargo clippy --offline -j 1 -p kemxtri-activities -p kemxtri-api -p kemxtri-organizer --all-targets -- -D warnings` | Lulus, nol peringatan |
| `cargo test` untuk `kemxtri-activities` (14 uji kebijakan), `kemxtri-organizer` (29), `kemxtri-api --lib` (40) | Lulus, 0 gagal |
| Penerimaan HTTP `f02_05_activities` | Lulus (1 uji, sekitar 2 detik) |
| Regresi: `f01_07_tenant_authorization`, `f01_07_access` (6), `f02_01_onboarding`, `f02_02_verification`, `f02_03_queue`, `f03_03_uid_capacity` | Lulus |
| `f01_03_hub_data`: `prepare_legacy_copy` lalu `upgrade_legacy_copy` (database sama), `empty_tenants_and_rollback` (database kosong lain) | Lulus |
| Kontrak `tests/contract/f03-02-design.mjs` dengan biner Core sungguhan | Lulus, 9 langkah PASS |
| `kemxtri-api migrate` dua kali lalu `verify-schema` pada database kosong | Exit 0, `activities v1` tercatat setelah `organizer_onboarding v4`, migrasi kedua tanpa perubahan |
| Organizer dan Main: `tsc --noEmit`, ESLint, `vite build`, Prettier `--check` | Lulus |
| `node --test apps/web/organizer/tests apps/web/main/tests` | 39 lulus, 0 gagal |

Pemeriksaan mutasi: gerbang penjualan (organizer disetujui dan tiket dibuka) dihapus sementara dari klausa `WHERE` kueri publik. Uji penerimaan gagal pada asersi daftar publik (0 hasil, seharusnya 1) karena 105 Activity lampau memenuhi batas 100. Kode dikembalikan dan uji lulus lagi.

## Review independen

Dua putaran review Sonnet 5.5 High, hanya-baca, masing-masing sebagai thread review tersendiri.

Putaran 1: CHANGES REQUIRED. Satu P1: daftar publik dipotong batas 100 sebelum gerbang penjualan diterapkan, sehingga 100 Activity lampau yang masih berstatus terbit dapat menutup Activity yang sedang dijual. Delapan P2. Perbaikan:

| Temuan | Perbaikan |
| --- | --- |
| P1 batas daftar publik | Syarat disetujui dan tiket dibuka kini ada di `WHERE` sebelum `LIMIT`. Pemeriksaan domain di Rust tetap ada. Uji dengan 105 Activity lampau ditambahkan |
| P2 deadlock peningkatan kunci dan urutan kunci terhadap keputusan persetujuan | `store::serialize` mengambil kunci per Activity (dan baris aplikasi untuk publikasi) sebelum penjaga izin. `publish` dan `set_visibility` membaca persetujuan sebelum mengunci baris Activity |
| P2 organizer yang dicabut tidak bisa menarik tayangan | Trigger pencabutan persetujuan menjadikan Activity publik miliknya privat. Persetujuan ulang tidak menayangkannya lagi, organizer melakukannya dengan sengaja |
| P2 jam DST yang sudah diselesaikan hilang saat simpan ulang, dan tiket tanpa jadwal | Jadwal mengirim kembali instan semula selama nilai dan zona tidak diubah. Tiket tanpa jadwal ditolak dengan pesan EN dan ID tersendiri |
| P2 publikasi tanpa revisi | `/publish` memuat `revision`. Revisi lain menghasilkan 409 `stale` |
| P2 tiga salinan grant pemilik | Uji penerimaan membandingkan fungsi SQL, konstanta domain, dan `OWNER_PERMISSIONS` |
| P2 fokus kontrol unggah | Cincin fokus pada label lewat `peer-focus-visible` |
| P2 media publik tanpa cache, metadata EXIF | Tidak diubah, dicatat sebagai sisa untuk tahap object storage |

Putaran 2: APPROVED, tanpa P0 atau P1, semua perbaikan terverifikasi. Dua P2 baru diperbaiki sebelum gerbang akhir: pembacaan detail tidak lagi mengunci baris aplikasi (`verification_snapshot`), sehingga tidak bisa saling tunggu dengan keputusan persetujuan, dan mengganti zona waktu tanpa mengubah jam yang tampil tidak lagi menggeser jadwal atau jendela tiket.

## Sisa untuk G-VPS dan G-UJI

Tidak ada yang berikut ini diklaim lulus.

| Sisa | Kriteria lulus | Cara membuktikan nanti |
| --- | --- | --- |
| UAT-001 dengan akun nyata di browser | Pemilik Personal terbit dan terlihat di Main, Organization dalam peninjauan hanya menyimpan draf, berpindah organizer tidak membawa izin, URL publik menampilkan Activity yang memenuhi syarat jual | G-UJI: jalankan alur di Edge dan Chrome pada lingkungan staging dengan dua akun nyata, catat versi build, waktu, perangkat, tangkapan layar tersamar |
| Penyimpanan media di object storage, pemindaian malware, header cache dan pembuangan EXIF | Media tidak lagi tersimpan sebagai `bytea` di PostgreSQL, lolos pemindaian sebelum disajikan, disajikan dengan ETag dan cache publik singkat, dan metadata lokasi EXIF dibuang saat unggah | G-VPS: pasang object storage dan pemindai di VPS, unggah berkas uji EICAR sintetis dan gambar valid, catat penolakan dan penyajian |
| Stok tiket nyata untuk `has_available_tickets` | Daftar dan detail publik hanya memuat tiket yang masih tersedia | F05: kuantitas dan reservasi dari modul ticketing, uji habis stok pada database baru |
| Sunting Activity yang sudah terbit | Perubahan setelah terbit memakai alur perubahan terkontrol | F02-06 dan lanjutannya |
| Marketplace dan checkout Main | Halaman Main mengarahkan ke checkout | F05-01 |
| Audit aksesibilitas otomatis (axe) di Edge | Tanpa pelanggaran serius pada halaman daftar, editor, dan publik Main | G-UJI: jalankan harness axe pada build staging |
| Pembayaran gelang dibatasi persetujuan | `can_pay_wristbands` dipakai oleh alur pembayaran saat F03-04 membuat instruksi bayar | F03-04: uji tolak bayar saat organizer belum disetujui |
