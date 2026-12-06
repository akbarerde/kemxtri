# Pemetaan profil dan fixture F02-01

## Sumber dan pemetaan

| Sumber Hub | Pemetaan untuk implementasi |
| --- | --- |
| `accounts.users.id` | Pertahankan ID akun pembeli. F01-03 menghubungkannya satu-ke-satu dengan `identity.user_refs.id`, yang menjadi FK membership. Hubungkan sesi melalui hasil penautan F01-06. Cocokkan profil berdasarkan ID akun, termasuk ketika nama profil sama. |
| `organizer.profiles.user_id` | PK profil sekaligus FK ke akun. Rute lama mengambil ID dari sesi saat membaca atau menyimpan profil, sehingga baris ini menunjukkan kepemilikan profil pribadi. Kandidat pemilik tenant berasal dari profil akun organizer aktif dan terverifikasi dengan peran lama kosong atau owner. Validasi hasil terhadap pemetaan identitas dan izin F01-06/F01-07. Profil staf, akun belum terverifikasi, dan akun nonaktif tetap terlacak dengan ID asal. Pemberian membership memerlukan bukti kepemilikan atau penugasan yang sesuai. |
| Isian dan metadata profil | Salin nama, kontak, telepon, alamat, kota, kode pos, NPWP, bahasa, versi, waktu dan pelaku perubahan, beserta referensi unik ke ID profil lama. Simpan nilai lama termasuk string kosong. Pertahankan bentuk JSON dan aturan versi saat menyimpan. |
| Jenis dan status organizer | Hub menyimpan verifikasi akun, dan baca profil pertama dapat membuat baris kosong. Sumber tersebut tidak mencatat jenis Personal/Organization maupun keputusan organizer. Minta jenis yang belum diketahui kepada pemilik. Mulai draf baru dan membership pemilik bersama dalam satu transaksi. Data usaha, rekening dan pajak diminta saat pengajuan, dengan pengisian lengkap dikerjakan F02-02. |
| Keputusan lama dari sumber berwenang, jika tersedia | Cocokkan sumber keputusan dengan ID profil asal. Simpan referensi keputusan, putaran, hasil, petugas, waktu dan alasan. Pertahankan status draf bila keputusan tidak tersedia, dan tandai bukti bertentangan untuk pemeriksaan tanpa memberi status disetujui. Dua hasil bertentangan dalam putaran yang sama tetap konflik meski waktu salah satunya lebih baru. |

[Skema akun Hub](../../services/core/api/src/auth/schema.sql) · [Migrasi profil](../../services/core/modules/organizer/src/infrastructure/migrations.rs) · [Rute profil](../../services/core/api/src/organizer/web.rs) · [Migrasi F01-03](../database/HUB-DATA-MIGRATION.md) · [FR-01](../business/PRD.md#fr-01) · [BR-01](../business/BRD.md#br-01) · [Alur pengajuan](../../KEMXTRI.md#101-pendaftaran-pembeli-dan-pengajuan-organizer)

## Backfill pada Core

Core menjalankan `organizer_onboarding` versi 1 setelah `hub_data`. Backfill menyalin seluruh baris `organizer.profiles` ke `organizers.legacy_profiles` dengan ID profil lama sebagai kunci dan FK ke referensi akun F01-03. Referensi hilang menggagalkan transaksi. Pengulangan backfill mempertahankan snapshot pertama dan auditnya. Penghapusan akun menghapus snapshot melalui FK.

Hub masih menjadi penulis profil pribadi versi aktif. Gunakan snapshot untuk pembanding dan rekonsiliasi sebelum pemindahan jalur tulis. Daftar `system.legacy_tenant_reviews` tetap menunjukkan profil yang memerlukan bukti hubungan ke tenant. Akun terverifikasi, peran lama dan konflik keputusan sintetis sendiri tidak dapat menambah membership, grant atau persetujuan. Status keputusan baru mulai dipindah saat ada sumber keputusan berwenang dan jalur verifikasi yang dapat membuktikan keterkaitannya.

[Registrasi migrasi Core](../../services/core/api/src/services/mod.rs) · [Skema salinan](../../services/core/migrations/202612050002_organizer_legacy_profiles.sql) · [Backfill](../../services/core/migrations/202612050002_organizer_legacy_profiles_backfill.sql)

## Kontrak koordinasi F02-02

F02-01 memegang daftar konteks `GET /v1/organizers` dan pembukaan draf `POST /v1/organizers` dengan `Idempotency-Key` serta `kind` bernilai `personal` atau `organization`. Hasil pembukaan draf membawa `organizerId` dan `applicationId` UUID, `kind`, dan `status` awal `draft`. Organizer terpilih diteruskan secara eksplisit pada URL. Pemilihan konteks selalu diikuti otorisasi Core.

F02-02 memegang pengisian draf di `GET/PATCH /v1/organizers/{id}/verification` dan `POST /v1/organizers/{id}/submit-verification`. Sepakati ID pengajuan yang stabil untuk koreksi serta status `draft`, `submitted`, `under_review`, `revision_required`, `approved`, `rejected`, dan `appeal_under_review`. Kontak prefill berasal dari profil yang berhak dibaca pemohon, berisi `name`, `contactPerson`, `phone`, `address`, `city`, `postalCode`, `language` dan `profileVersion` jika tersedia. Isian draf tersimpan didahulukan. Referensi profil lama tetap di Core.

Guard F01-07 yang diusulkan memakai izin eksplisit `organizers.profiles.read`, `organizers.profiles.write`, `organizers.applications.read`, dan `organizers.applications.write`. Core memperoleh ID akun dari sesi dan mencocokkan kedua ID resource dengan membership aktif dalam transaksi. Endpoint, SDK dan akses melalui sesi menunggu integrasi guard.

## Kompatibilitas klien

Rute lama memilih profil yang dipetakan dari ID akun sesi, terlepas dari organizer aktif pada klien baru. Core harus memeriksa membership aktif dan izin untuk setiap baca dan tulis data tenant, termasuk bahasa. Pertahankan pemetaan setelah membership dicabut agar permintaan berikutnya tetap memeriksa izin pada target yang sama dan dilarang membuat profil pengganti melalui rute lama.

Akun organizer lama yang memenuhi syarat dan belum pernah terhubung ke profil tenant tetap dapat membuat profil pribadi per akun. GET pertama mengisi nama akun dan bahasa bawaan. POST pertama menerima isian valid sesuai aturan versi Hub. Permintaan serentak tetap menghasilkan satu profil pribadi. Membership pemilik baru lahir saat pengguna memulai draf secara eksplisit. Staf lama yang hanya mempunyai profil pribadi tetap mengakses profil tersebut sesuai izin F01-07.

[Pembuatan profil dan aturan versi Hub](../../services/core/modules/organizer/src/application/facade.rs)

## Pemeriksaan penerimaan

- Jalankan migrator baru pada database kosong dan pada versi Hub yang memuat [fixture SQL](../../services/core/modules/organizer/tests/fixtures/f02-01-legacy.sql). Bandingkan jumlah akun, ID lama, isi dan versi profil. Simpan ID organizer, membership dan referensi keputusan hasil pertama, lalu jalankan ulang. Targetnya perubahan nol pada jumlah, ID, status, riwayat, dan suntingan setelah peralihan. Suntikkan kegagalan di antara penulisan profil dan membership untuk membuktikan rollback dan retry, termasuk saat proses bersaing untuk referensi lama yang sama.
- Jalankan fixture tanpa bukti keputusan. Kedua profil kandidat tetap belum disetujui. Bila sumber keputusan terverifikasi tersedia, fixture putaran berurutan Alpha harus mempertahankan riwayat koreksi dan persetujuan. Dua keputusan putaran pertama Beta harus masuk tinjauan dan tetap tertutup untuk tindakan yang memerlukan persetujuan. Baris keputusan sintetis hanya berada di sesi SQL yang memuat fixture.
- Masuk ke Main dan Organizer melalui Auth dengan akun Alpha yang sama. Alpha dapat membeli sebagai akun sendiri dan memilih salah satu dari dua organizer. Untuk uji status, beri Alpha peran pemilik pada kedua tenant. Siapkan Alpha Personal disetujui dan Beta Organization dalam peninjauan melalui fixture otoritatif terpisah dari konflik impor. Pemilik dapat menyimpan draf Activity privat pada Beta. Publikasi, penjualan dan pembayaran gelang hanya diizinkan pada Alpha ketika prasyarat operasi terpenuhi. [UAT-001](../architecture/TEST-AND-UAT-PLAN.md#uat-001)
- Untuk uji peran, siapkan kedua tenant dengan status persetujuan yang sama. Beri Alpha peran pemilik pada Alpha dan staf pada Beta. Pastikan aksi khusus pemilik hanya berhasil di Alpha dan akun pembeli terpisah ditolak pada kedua tenant. Periksa pemilihan, pembacaan riwayat dan penulisan melalui API untuk setiap tenant.
- Mulai draf Personal dan Organization dari akun terverifikasi, cek satu membership pemilik per draf dan tidak ada akun baru. Ulangi operasi mulai draf dengan referensi operasi yang sama. Periksa permintaan data pengajuan serta bahwa akses pembeli tetap tersedia saat mengganti organizer.
- Uji ulang GET/POST profil dan bahasa dengan klien lama, termasuk versi simpan usang, bahasa bawaan bagi pengunjung, serta quote publik. Mulai dari `legacy-first-visit` pada dua salinan fixture untuk menguji GET pertama dan POST pertama, lalu ulangi secara serentak. Pastikan satu profil pribadi dan nol membership baru. Setelah membership pemilik yang dimigrasikan dicabut, pastikan rute lama menolak akses ke isian dan bahasa organizer, mempertahankan data tenant, dan tidak membuat profil atau membership pengganti.

## Bukti persiapan

Penguji Codex, 5 Desember 2026 WIB. Windows build 10.0.26300, PostgreSQL 17.12 pada container dev yang sudah berjalan, checkout `a4ed0c184d5f4029ad818efce51571356db0e7a8`.

Database kosong sementara dibuat dengan `docker exec kemxtri-dev-postgres-1 createdb -w -U kemxtri $dbName`. Dari commit basis, ambil `auth/schema.sql` dan SQL migrasi organizer 1–2 dengan `git show`. Rangkai `BEGIN`, pembuatan schema, SQL dari commit itu, fixture, dan `ROLLBACK` dalam `$sql`. Jalankan dalam satu sesi agar bukti keputusan sintetis tersedia bagi asersi fixture.

```powershell
$sql | docker exec -i kemxtri-dev-postgres-1 psql -X -w -U kemxtri -d $dbName -v ON_ERROR_STOP=1
docker exec kemxtri-dev-postgres-1 psql -X -w -U kemxtri -d $dbName -Atc "SELECT 'rollback_ok=' || (to_regclass('accounts.users') IS NULL AND to_regclass('organizer.profiles') IS NULL)"
```

Hasil lulus. Bukti ringkas tersamar dari keluaran SQL.

```text
f02-01 fixture OK (accounts=8, profiles=5, owner candidates=2, eligible first visits=1, decision rows=4)
rollback_ok=true
```

Database sementara dihapus dengan `docker exec kemxtri-dev-postgres-1 dropdb -w -U kemxtri $dbName`. Hasil di atas memvalidasi pemuatan dan asersi fixture serta rollback sesi.

## Uji SQL Core

Uji terfokus memakai skema Hub untuk akun dan profil, DDL dasar F01-03, dan dua berkas migrasi baru. Jalankan pada Windows dengan container PostgreSQL dev yang sudah berjalan. Skrip membuat dan menghapus satu database sintetis sementara.

```powershell
powershell -NoProfile -File services/core/api/tests/fixtures/f02_01_rehearse.ps1
```

Skenario memeriksa database tanpa profil, kesamaan seluruh kolom snapshot, preservasi UUID kanonis dan referensi akun teks, serta fingerprint data asal, membership aktif dan dicabut, dan grant. Kegagalan FK sengaja menguji rollback DDL, data, dan audit sebelum retry. Replay juga diuji ketika versi sumber sudah berubah. Penghapusan akun diuji dalam transaksi tersendiri dan menghapus snapshotnya. Kasus keputusan lama dimuat sebagai input sintetis di sesi yang sama dan tidak menjadi sumber otorisasi migrasi.

Codex menjalankan uji pada 5 Desember 2026 WIB di Windows build 10.0.26300 dan PostgreSQL 17.12, dengan basis `7346bf89c522d8b80e881e3e5e449cb65e65f875` dan diff lokal F02-01. Bukti sintetis tersamar.

```text
backfill=5/5 accounts=8/8 memberships=2/2 grants=1/1 rollback=23503 retry=0 audit=5 cascade=true
```

## Uji migrator executable Core

Codex menjalankan uji pada 5 Desember 2026 WIB di Windows build 10.0.26300, Rust/Cargo 1.100.0 dan PostgreSQL 17.12. Basis `7346bf89c522d8b80e881e3e5e449cb65e65f875` ditambah diff lokal F02-01. Build memakai cache proyek dan satu job, lalu executable disalin ke direktori sementara. Slot compiler dilepas sebelum uji database.

```powershell
cargo build --locked --offline -j 1 -p kemxtri-core-api --bin kemxtri-core-api --target-dir D:/Projects/kemxtri/target
```

Siapkan dua database sementara pada PostgreSQL dev, keduanya milik role fixture non-superuser melalui loopback. Pada database kedua, arahkan `KEMXTRI_F01_03_DATABASE_URL` ke database tersebut dan jalankan `f01_03_hub_data.exe --ignored --exact prepare_legacy_copy --test-threads=1` dari biner fixture yang sudah ada. Ini menghasilkan data Hub sintetis dengan dua akun dan dua profil serta histori sebelum `hub_data`. Untuk tiap database, arahkan `DATABASE_URL` ke database fixture dan `DATA_DIR` ke direktori sementara, lalu jalankan kandidat.

```powershell
& $core migrate
& $core migrate
& $core verify-schema
```

Catat versi baru dari keluaran `migrate` dan `public.schema_migrations`. Cocokkan salinan dengan profil asal berdasarkan ID lama dan seluruh kolom lain. Cocokkan checksum akun, sesi dan profil asal sebelum dan sesudah upgrade. Periksa jumlah membership dan entri audit snapshot, kemudian hapus database serta role fixture.

```text
empty_apply=19 onboarding_v1=1 profiles=0 repeat=0 verify_schema=true
upgrade_apply=4 accounts=2 profiles=2/2 canonical_ids=1 memberships=0 onboarding_v1=1 audit=2 repeat=0 unchanged_source=true verify_schema=true
role_superuser=f
```

SHA-256 executable Core `a3b439ff585db15135d2b299f0d957caed263d0b422c27e2c7c72ebfa052d34a`. SHA-256 executable fixture legacy `bc4c92e34dac6192c5f8bb9a365e67d5bd8083c18e67012b67793bbc4cdbdc15`.

Run ini memakai executable Core kandidat dan biner persiapan fixture yang sudah tersedia. Perubahan sumber uji Rust `f01_03_hub_data` pada branch ini masih perlu dijalankan. Alur Main/Auth/Organizer, preservasi riwayat keputusan berwenang dan isolasi tenant menyusul setelah integrasi sesi dan guard F01-06/F01-07.
