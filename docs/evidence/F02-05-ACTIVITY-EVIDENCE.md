# F02-05 · Bukti pengujian Activity

## Cakupan persiapan

Paket `kemxtri-activities` menyediakan keputusan akses Activity untuk Core. Adapter Core perlu mengambil membership aktif pengguna pada organizer yang dipilih, izin efektif dan penugasan yang berlaku, serta keputusan verifikasi terkini. Konteks dibentuk ulang pada setiap permintaan. Penulisan publikasi dan pembuatan instruksi pembayaran perlu memakai keputusan terkini dalam transaksi yang sama dengan perubahan state. Daftar publik dan URL detail memakai syarat penjualan yang sama dari Activity dan ketersediaan tiket yang cocok.

Visibilitas publik efektif setelah status terbit. Publikasi mengandalkan izin dan persetujuan organizer, sedangkan penjualan juga memerlukan jadwal dengan zona bernama dan tiket tersedia dalam periode jual. Uji memakai periode yang mencakup waktu buka dan berakhir tepat pada waktu tutup. Jadwal menyimpan instan absolut dan zona IANA Activity. Jam lokal yang hilang atau berulang saat peralihan DST memerlukan input dengan instan pasti.

## Hasil uji paket · 5 Desember 2026 sekitar 06.03 WIB

| Catatan | Nilai |
| --- | --- |
| Build | `kemxtri-activities 0.1.0`, profil `test`, perubahan lokal `impl/f02-05` pada basis `a4ed0c184d5f4029ad818efce51571356db0e7a8` |
| Lingkungan dan penguji | Windows lokal `10.0.26300`, Rust `1.100.0`, Codex |
| Perintah | `cargo test --locked --offline -p kemxtri-activities --jobs 1` |
| Hasil aktual | Lulus. `8 passed; 0 failed; 0 ignored`, exit `0`. |
| Bukti | `activity_policy-3cb0c6300cd19ce4.exe`, [fixture dan asersi](../../services/core/modules/activities/tests/activity_policy.rs). Semua pengenal dan nilai berupa fixture sintetis. |

| Kasus | Hasil aktual |
| --- | --- |
| UAT-001 pada domain | Pemilik Personal `…0001` bisa memublikasikan draf dan memulai pembayaran gelang. Setelah memilih Organization `…0002` dalam peninjauan, pemilik bisa membuat, membaca dan mengedit draf privatnya. Akses lintas tenant, grant lama, publikasi dan pembayaran ditolak. |
| Izin dan penugasan | Grant baca, buat, edit, publikasi dan pembayaran diperiksa sesuai tindakan. Grant pada Activity lain dan persetujuan tanpa izin tindakan ditolak. |
| Gerbang publik | Activity terbit dan publik dengan jadwal, persetujuan tenant yang cocok dan tiket tersedia lulus. Draf, status terminal, visibilitas privat, data hilang dan data tenant atau Activity lain ditolak. Waktu buka disertakan dan waktu tutup dikecualikan. |
| Jadwal | `2027-01-02 00:30` di `Asia/Jakarta` tersimpan sebagai `2027-01-01T17:30:00Z` dan dipulihkan ke waktu lokal semula. Zona tidak dikenal, waktu selesai sebelum mulai, serta jam ambigu atau hilang saat DST ditolak. |

## Penyimpanan draf dan proyeksi route

Perluasan skema Activity memakai tabel dan FK dari `202612050001_hub_data.sql`. Identitas Activity yang sudah ada tetap tersimpan. Pembuatan dan pembacaan draf memakai status `DRAFT` dan visibilitas `PRIVATE`. SQL perubahan draf memakai pasangan organizer–Activity dan revisi yang dibaca editor. Core perlu mengambil organizer dari konteks membership aktif yang sudah diperiksa serta memeriksa izin tindakan dan kepemilikan aset media dalam transaksi yang sama.

Route detail publik akan memakai lookup kandidat `PUBLISHED` dan `PUBLIC` dengan jadwal. Core memetakan kandidat ke `ActivityRecord` dan memanggil `public_projection` dengan keputusan verifikasi dan fakta penjualan yang diambil dari data otoritatif. Respons publik memuat nama, deskripsi, lokasi, venue dan jadwal. Referensi aset privat dan revisi tetap menjadi data internal. Migrasi tambahan dan query siap dipakai oleh adapter Core saat integrasi.

Fixture memakai PostgreSQL lokal yang baru diinisialisasi dengan role `f0205_fixture`, port loopback tersendiri dan database `postgres`. Uji memuat skema Auth, DDL dasar F01-03, lalu perluasan Activity dalam satu transaksi yang diakhiri `ROLLBACK`. Untuk mengulang, arahkan `KEMXTRI_F02_05_PSQL` ke executable `psql` dan `KEMXTRI_F02_05_PG_PORT` ke port cluster fixture. Jalankan `cargo test --locked --offline -p kemxtri-activities --jobs 1 -- --include-ignored`.

| Catatan | Nilai |
| --- | --- |
| Build | `kemxtri-activities 0.1.0`, profil `test`, perubahan lokal `impl/f02-05` pada `7346bf89c522d8b80e881e3e5e449cb65e65f875` |
| Lingkungan dan penguji | Windows lokal, PostgreSQL 17.12 native, Rust 1.100.0, Codex, 5 Desember 2026 pukul 14.21 WIB |
| Hasil aktual | Lulus. Sembilan uji domain dan satu uji PostgreSQL, exit `0`. |
| Bukti | `postgres_activity-01bf7966af58c004.exe`, [uji PostgreSQL](../../services/core/modules/activities/tests/postgres_activity.rs) dan [SQL fixture sintetis](../../services/core/modules/activities/tests/fixtures/postgres_activity.sql). |

Identitas Activity `…0003` dari sebelum migrasi tetap ada. Draf organizer `…0002` tersimpan privat bersama jadwal dan referensi media. Lookup dan perubahan melalui organizer `…0001` tidak mendapat baris. Revisi berubah dari 1 ke 2 dan perubahan dengan revisi lama tidak berlaku. Lookup publik mengecualikan draf, Activity privat, tanpa jadwal, dan dibatalkan. Kandidat publik `…0004` hanya menghasilkan proyeksi setelah verifikasi yang cocok dan ketersediaan tiket diberikan dari fixture. Pada waktu penutupan penjualan, proyeksi kembali kosong.

## Penerimaan aplikasi

UAT-001 di Organizer, Core dan URL publik Main masih menunggu F02-01 (membership) dan F02-03 (keputusan verifikasi). Penerimaan mencakup penyimpanan metadata Activity, media, venue dan jadwal, penyimpanan draf jenis/harga tiket serta desain gelang, pemeriksaan tenant di route privat, keputusan publikasi dan pembayaran, serta visibilitas URL publik. Bukti penerimaan perlu mencatat versi build, waktu, perangkat, hasil UI dan Core dari fixture dua tenant, serta referensi bukti yang disamarkan sesuai [rencana pengujian](../architecture/TEST-AND-UAT-PLAN.md#persiapan-dan-bukti-pelaksanaan).
