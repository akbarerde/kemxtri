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

Guard F01-07 yang diusulkan memakai izin eksplisit `organizers.profiles.read`, `organizers.profiles.write`, `organizers.applications.read`, dan `organizers.applications.write`. Core memperoleh ID akun dari sesi dan mencocokkan kedua ID resource dengan membership aktif dalam transaksi. Endpoint dan guard kini terpasang (lihat Implementasi); SDK F02-02 memakai kontrak itu.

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

## Implementasi dan bukti akhir

Basis `2c07cc1` (master) ditambah diff F02-01 setelah review putaran 1 (CHANGES REQUESTED: akun pembeli tidak dapat membuka Organizer; sudah diperbaiki). Penguji Claude Sonnet 5.5, 6–7 Desember 2026 WIB. Windows 11 (10.0.26300), Rust/Cargo 1.100.0 `--locked --offline -j 1`, PostgreSQL 17.12 pada container Docker baru (`postgres:17`, project/volume unik, port 55437 loopback, role fixture non-superuser, seluruh data sintetis). Container dan volume dihapus setelah uji. Node 26.13.1, pnpm 11.25.0.

### Yang dibangun

| Bagian | Isi |
| --- | --- |
| [Migrasi `organizer_onboarding` v2](../../services/core/migrations/202612050003_organizer_applications.sql) | Kolom `kind` pada organizer, `role` pada membership (bawaan `staff`), `organizers.applications` (satu per organizer, referensi opsional ke profil Hub), `application_decisions` (bukti keputusan, hanya tambah), `draft_operations` (idempotensi). Trigger menolak status `approved`, `rejected` atau `revision_required` tanpa keputusan putaran terakhir yang cocok dan tidak bertentangan. Migrasi tidak membuat membership, grant atau status. |
| [Repository onboarding](../../services/core/modules/organizer/src/onboarding.rs) | `contexts`, `start_draft` (organizer, membership pemilik, empat grant `organizers.profiles/applications.read/write`, draf dan kunci operasi dalam satu transaksi) dan `application` (organizer diambil dari draf tersimpan, dicocokkan dengan organizer terpilih lewat `TenantScope::Organizer`, kunci baris saat tulis). |
| [Endpoint](../../services/core/api/src/organizer/onboarding.rs) | `GET` dan `POST` `/api/v1/organizers` (juga `/v1/organizers`) dengan sesi cookie Organizer. `POST` memerlukan `Origin` yang sama, `Idempotency-Key` dan `{"kind":"personal"|"organization"}`. Respons `201` (baru) atau `200` (ulang) berisi `organizerId`, `applicationId`, `kind`, `status`. Akun internal ditolak `403`. Satu akun memegang paling banyak 10 draf terbuka (`409` sesudahnya). |
| `next` pada callback | Setelah kegagalan callback, `/sign-in` Organizer menerima kembali `next` yang sama. Migrasi `accounts` v3 menambah `oidc_flows.next_path`. `GET /api/auth/oidc/start?next=` dan `POST /api/auth/oidc/activate?next=` menyimpan path situs yang lolos `safe_next`, callback mengalihkan ke sana (bawaan `/account`). Nilai lain dibuang. |
| Banner `oidcError` | `WebAccount` tidak lagi menampilkan kegagalan bagi pengguna yang sudah masuk dan menghapus parameternya dari URL. Rute `/sign-in` Organizer mengalihkan sesi aktif ke `next`. |
| UI Organizer | Daftar organizer pada `/account` (jenis, peran, status), pemilihan lewat `?organizer=` (id tak dikenal tidak pernah beralih ke tenant lain), tombol mulai pengajuan Personal/Organisasi dengan kunci operasi yang dipakai ulang saat percobaan ulang. Teks pengajuan tidak menjanjikan formulir: pengisian data usaha, rekening dan pajak adalah F02-02. |
| Satu akun, dua peran | Akun `attendee` dapat masuk ke Organizer (sesi dan kata sandi) dan akun `organizer` ke Main. Profil kontak pribadi (`/api/organizer/profile`) kini juga tersedia bagi pembeli untuk prefill. Staf internal tetap ditolak di keduanya. Jenis akun tidak berubah saat memiliki organizer. |

Rute profil lama (`/api/organizer/profile`, `language`) tetap memetakan profil pribadi dari ID akun sesi dan tidak menyentuh data tenant. Pada uji HTTP profil lama tetap `200` setelah akun memiliki organizer, dan jumlah membership tidak bertambah.

### Hasil uji

| Perintah (ringkas) | Hasil |
| --- | --- |
| `cargo fmt --all --check`; `cargo clippy --locked --offline -j 1 -p kemxtri-api -p kemxtri-organizer --all-targets -- -D warnings` | Lulus tanpa temuan. |
| `cargo test -p kemxtri-api -p kemxtri-organizer` | 34 unit api (termasuk `safe_next`, `app_accepts`, `site_accepts`), 24 unit organizer (termasuk grant pemilik dan jenis), seluruh uji non-ignored lulus. |
| `f02_01_onboarding` (`--ignored`, DB kosong; fixture Hub 8 akun, 5 profil) | Lulus. Upgrade lewat migrator normal, ulang menerapkan 0 versi dan jumlah akun/profil/organizer/membership/draf identik. Profil saja memberi 0 membership, 0 grant, 0 keputusan. Dua draf Alpha (Personal dan Organisasi) membuat dua organizer terpisah, satu membership pemilik dan empat grant masing-masing. Ulang kunci sama mengembalikan draf yang sama (juga saat dua permintaan serentak), kunci sama dengan jenis lain `Conflict`, kunci tidak valid ditolak. Akun belum terverifikasi, nonaktif, internal dan tidak dikenal ditolak. Akun tanpa profil mendapat `profile_ref` kosong. Draf organizer lain, id tak dikenal atau salah format, organizer terpilih tidak cocok, membership dicabut dan grant tulis dihapus memberi penolakan yang sama. Status approved/rejected tanpa keputusan ditolak, dua keputusan bertentangan pada putaran yang sama tetap menolak keduanya, putaran 1 `revision_required` lalu putaran 2 `approved` menyetujui hanya organizer itu, riwayat tidak dapat diubah atau dihapus. Persetujuan satu organizer tidak mengubah organizer lain milik akun yang sama. Batas 10 draf terbuka per akun, juga saat tiga permintaan berkunci berbeda berebut satu slot terakhir (tepat satu berhasil). Dua permintaan serentak dengan kunci sama: satu membuat, satu mengulang. Kegagalan di tengah transaksi membatalkan semua tulis dan percobaan ulang berhasil. Sidik jari `accounts.users` tidak berubah. |
| `f01_03_hub_data` (3), `f01_06_oidc` (1), `f01_07_access` (6), `f01_07_tenant_authorization` (1) | Lulus. Daftar versi pada dua uji disesuaikan (`organizer_onboarding` v2, `accounts` v3). |
| Biner `kemxtri-api migrate` pada salinan Hub lama, ulang, `verify-schema` | `organizer_onboarding` v1 dan v2 diterapkan, ulang menerapkan 0, `verify-schema` lulus. SHA-256 biner putaran 2 `aba5c629bd35d6174b33596b79a6939a596dce72226c291d9a07230273995914`. |
| HTTP pada biner itu (sesi cookie sintetis) | `GET` kosong → `{"organizers":[]}`. `POST` → `201`, ulang → `200` dengan id sama, kunci sama jenis lain → `409`, jenis salah dan kunci hilang → `422`, tanpa `Origin` → `403`, tanpa sesi → `401`, akun internal → `403`. `GET` setelahnya memuat satu konteks `owner`, `draft` dengan empat izin. Tabel: 1 organizer, 1 membership pemilik, 1 draf, 1 operasi. Akun `attendee` dengan sesi Organizer: `GET` `200`, `POST` `201`, profil `200`, jenis akun tetap `attendee`, dan sesi Main pada situs Organizer `403`. |
| `node --test` untuk landing SDK dan Organizer (22 uji), `pnpm --filter @kemxtri/web-organizer typecheck`/`build`, typecheck SDK, ESLint dan Prettier pada file berubah | Lulus. |

### Batas tahap ini

- Pemilihan organizer kini membawa konteks eksplisit (`?organizer=`) dan daftar peran, status dan izin dari Core. Halaman yang bertindak atas organizer terpilih (pengajuan F02-02, Activity F02-05) memanfaatkannya; `/account` sendiri tetap menampilkan profil pribadi.
- Data usaha, rekening dan pajak diminta oleh formulir F02-02 pada draf yang dibuat di sini.
- Penerusan `next` pada aktivasi Google (`/api/auth/google?activate=true`) belum ada; jalur OIDC dan aktivasi kata sandi/pemulihan sudah.
- `applications.kind` terikat ke `organizers.kind` lewat FK. Tabel keputusan hanya tambah, tetapi siapa yang boleh menulis dan sumber yang sah ditentukan oleh F02-03/F02-04.

### Sisa untuk G-UJI dan G-VPS (tidak diklaim lulus)

- Alur `next` penuh melalui penyedia identitas nyata dan browser (masuk di Organizer dengan `next`, mendarat di path itu). Cara bukti: login nyata di staging IdP, buka `/sign-in?next=/account%3Forganizer=<id>`, lulus bila URL akhir sama dan tidak ada banner kegagalan. Pada tahap development hanya `safe_next`, kolom DB dan rute web yang teruji.
- UAT-001 dengan dua akun nyata di Main dan Organizer (beli sebagai akun sendiri, ganti organizer, aksi khusus pemilik). Persetujuan dan keputusan datang dari F02-03/F02-04. Lulus bila status per organizer terbukti terpisah pada satu akun.
- Pemetaan keputusan lama: Hub tidak memiliki sumber keputusan, sehingga tidak ada yang diimpor. Jika sumber berwenang ditemukan, masukkan ke `organizers.application_decisions` dengan `source_ref` dan jalankan ulang uji konflik.
