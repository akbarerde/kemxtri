# F02-06 · Bukti persiapan waktu aktual Activity

Tahap domain terisolasi pada branch `impl/f02-06`, basis `a4ed0c184d5f4029ad818efce51571356db0e7a8`. Modul [keputusan waktu aktual](../../services/core/modules/organizer/src/domain/activity_actual.rs) dan [fixture sintetis](../../services/core/modules/organizer/src/domain/activity_actual_tests.rs) dipakai oleh harness Rust mandiri. Integrasi Organizer, Console dan Core menunggu Activity F02-05 tersedia di `master`. [Backlog](../business/TASKS.md#f02-06) · [FR-03](../business/PRD.md#fr-03) · [Siklus Activity](../../KEMXTRI.md#11-activity-management)

## Hasil uji domain

| Pemeriksaan | Hasil yang diamati pada fixture `activity-001` |
| --- | --- |
| [UAT-113](../architecture/TEST-AND-UAT-PLAN.md#uat-113) | Gate 17.00 WIB dan jadwal 18.00 WIB mendahului konfirmasi 18.30 WIB. Snapshot semula memiliki waktu aktual kosong. Konfirmasi mengembalikan 18.30 WIB / 11.30 UTC dan `officer-001`. Pengulangan oleh `officer-002` mengembalikan catatan pertama. |
| [UAT-110](../architecture/TEST-AND-UAT-PLAN.md#uat-110) | Scope Activity lain dan organizer lain ditolak pada percobaan awal maupun pengulangan. Petugas pada Activity yang tepat dengan izin start saja juga ditolak saat mengulang konfirmasi selesai. Konfirmasi sah menghasilkan 21.20 WIB / 14.20 UTC dan pengulangan mengembalikan waktu serta pelaku semula. |
| [UAT-109](../architecture/TEST-AND-UAT-PLAN.md#uat-109) | Fixture masih `PUBLISHED` dengan waktu selesai aktual kosong setelah jadwal akhir 21.00 WIB. Keputusan selesai pertama membawa catatan 21.20 WIB. Snapshot hasil `COMPLETED` gagal pada pemeriksaan status untuk penjualan tiket. |
| [UAT-115](../architecture/TEST-AND-UAT-PLAN.md#uat-115) | Pemeriksa dalam scope membaca waktu dan petugas awal, lalu mencatat temuan pukul 21.30 WIB / 14.30 UTC dengan ID pemeriksa dan referensi waktu mulai. Scope lain ditolak. Catatan mulai pertama tetap sama. |
| Sinyal bagi tugas refund | Fixture `CANCELLED` pukul 18.10 WIB / 11.10 UTC memiliki waktu mulai dan selesai aktual kosong, menolak konfirmasi baru, dan tertutup untuk penjualan. Skenario refund dijalankan oleh tugas terkait. |
| Transisi dan masukan | Start pertama hanya diterima dari `PUBLISHED` dengan izin start. Selesai memerlukan start pertama dan waktu yang sama atau sesudah start. Temuan pemeriksaan memerlukan rujukan start, waktu yang sah dan teks berisi 1–2.048 byte setelah trim. |

Tanggal fixture 5 Desember 2026 memakai `Asia/Jakarta` (UTC+07:00). Modul merepresentasikan waktu aktual sebagai milidetik Unix UTC. Kontrak PostgreSQL menggunakan `TIMESTAMPTZ`. Jadwal, pembukaan gate, start aktual, dan selesai aktual adalah fakta berbeda. Tinjauan sengketa menambah temuan yang merujuk pada start pertama. Catatan pertama tetap menjadi rujukan yang dikembalikan oleh pengulangan. [Kontrak waktu](../../KEMXTRI.md#142-conventions)

## Build dan pelaksanaan

- Penguji Codex. Lingkungan Windows x86_64 MSVC, Rust 1.100.0 (`0ef1bc386`). Data, pelaku dan Activity di tabel adalah sintetis.
- Hasil aktual `8 passed; 0 failed` untuk binary uji domain di bawah. Pemeriksaan format dan whitespace Git lulus. Build hanya mengompilasi modul dan fixture dengan pustaka standar.

```powershell
New-Item -ItemType Directory -Force target/f02-06
rustc --edition 2024 -D warnings --test crates/modules/organizer/src/domain/activity_actual.rs -o target/f02-06/activity-actual-tests.exe
& ./target/f02-06/activity-actual-tests.exe
rustfmt --edition 2024 --check crates/modules/organizer/src/domain/activity_actual.rs
git diff --check
if ($LASTEXITCODE -ne 0) { throw 'Pemeriksaan whitespace gagal.' }
git ls-files --others --exclude-standard -- crates/modules/organizer/src/domain/activity_actual.rs crates/modules/organizer/src/domain/activity_actual_tests.rs docs/F02-06-ACTUAL-TIMING-EVIDENCE.md |
    ForEach-Object {
        git diff --no-index --check -- /dev/null $_
        if ($LASTEXITCODE -gt 1) { throw "Pemeriksaan whitespace gagal untuk $_." }
    }
```

## Bukti integrasi yang diperlukan

- Gunakan identitas sesi, izin per tindakan, dan penugasan aktif pada organizer serta Activity yang diminta. Uji pengulangan setelah izin dicabut. Console memerlukan izin pemeriksaan platform dalam scope Activity. Ambil waktu dari jam Core dan tampilkan waktu setempat beserta zona waktu.
- Kunci Activity dan periksa ulang izin serta rekaman sebelum menulis. Simpan awal atau selesai pertama sekali, lalu simpan catatan selesai dan status `COMPLETED` bersama. Checkout perlu mengevaluasi status tersebut saat memutuskan reservasi. Rekam tinjauan terpisah dengan referensi start awal serta pelaku, waktu, dan hasil.
- Buktikan perjalanan Organizer untuk start dan selesai (termasuk dua permintaan serentak), kronologi Console dan temuan sengketa, serta penolakan lintas scope. Uji checkout saat penutupan dan setelah selesai. Uji penggunaan waktu aktual pada tugas refund dan pencairan, termasuk pembatalan sebelum start dan penghentian setelah start. Gunakan fixture sintetis di database. Periksa pembacaan Activity lama dengan kolom aktual kosong dan cara menyelesaikan Activity yang sudah berjalan saat migrasi jika kasus itu ada.
