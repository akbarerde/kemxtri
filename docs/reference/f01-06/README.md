# F01-06 · Persiapan OIDC dan migrasi sesi

Pada 5 Desember 2026 pengguna memilih IdP self-hosted di Hostinger VPS dengan data di Indonesia. Keputusan dan rancangan yang berlaku ada di [SELF-HOSTED-IDP.md](SELF-HOSTED-IDP.md). Bagian "Pilihan O-05" dan penyebutan tenant terkelola di bawah ialah catatan sebelum keputusan tersebut.

Persiapan dimulai di `a4ed0c184d5f4029ad818efce51571356db0e7a8`. Basis komponen lokal di `impl/f01-06` adalah `fca0e9ec6474bc8b8b208ef81e91c35de9c5b9fc`, setelah Core dan empat web masuk melalui F01-02. F01-03 dan F01-04 menentukan repositori akun, kontrak API dan jalur RPC yang dipakai untuk integrasi. Cakupan mengikuti [F01-06](../../business/TASKS.md#f01-06), [FR-01](../../business/PRD.md#fr-01), [ADR 0006](../../adr/0006-identity-sso.md) dan [O-05](../../business/ROADMAP-AND-DECISIONS.md#tindak-lanjut-yang-masih-terbuka).

## Pilihan O-05

Usulkan **Zitadel Cloud Free untuk sandbox dan Pro untuk pilot dengan domain IdP yang stabil**, dengan syarat uji sandbox lulus. Hosted Login V2 mendukung email/password, Google dan passkey. API menyediakan inventaris serta penghapusan passkey dan sesi pengguna. ID token mendokumentasikan `auth_time`, `amr` dan `acr`. Buktikan nilai klaim untuk verifikasi pengguna lewat PIN atau biometrik, termasuk sesi hasil login Google atau password biasa, sebelum F01-07 memakainya. Untuk Google, matikan penautan otomatis berdasarkan email atau username dan buktikan pemetaan melalui `sub` Google yang sudah diverifikasi. [Hosted Login](https://zitadel.com/docs/guides/integrate/login/hosted-login) · [Klaim OIDC](https://zitadel.com/docs/apis/openidoauth/claims) · [Penautan akun](https://zitadel.com/docs/concepts/features/account-linking) · [Inventaris passkey](https://zitadel.com/docs/reference/api/user/zitadel.user.v2.UserService.ListPasskeys) · [Hapus passkey](https://zitadel.com/docs/reference/api/user/zitadel.user.v2.UserService.RemovePasskey) · [Cabut sesi](https://help.zitadel.com/how-to-force-a-users-logout)

| Paket | Biaya publik yang diperiksa 5 Desember 2026 | Implikasi untuk pilot |
| --- | --- | --- |
| Zitadel Cloud | Free US$0/bulan, 100 DAU, satu instance, satu admin portal. Pro mulai US$100/bulan, satu domain kustom, tiga IdP eksternal dan 25.000 unit DAU per periode tagihan sesuai kalkulator dan aturan billing. | Native PKCE dan callback terdaftar, verifikasi email, reset password, API daftar/hapus passkey dan sesi. Pilih issuer dan RP ID sebelum pendaftaran faktor pilot. Uji reautentikasi setelah reset, pencabutan sesi serta cakupan izin operator. [Harga](https://zitadel.com/pricing/detail) · [Satuan tagihan](https://help.zitadel.com/pricing-and-billing-of-zitadel-services) · [Klien dan callback](https://zitadel.com/docs/guides/manage/console/applications-overview) · [Reset password](https://zitadel.com/docs/reference/api/user/zitadel.user.v2.UserService.PasswordReset) |
| Auth0 B2C | Free US$0 untuk hingga 25.000 MAU. Harga awal yang ditampilkan untuk 500 MAU adalah Essentials US$35/bulan dan Professional US$240/bulan. Enterprise berdasarkan penawaran. | Ada passkey, bukti metode login melalui Post-Login Action, dan alur penautan dengan autentikasi kedua akun. API manajemen sesi lintas perangkat berada di Enterprise, sehingga biaya untuk skenario pencabutan yang dibutuhkan belum dapat ditentukan dari harga paket dasar. [Harga](https://auth0.com/pricing) · [Penautan](https://auth0.com/docs/manage-users/user-accounts/user-account-linking/link-user-accounts) · [Metode passkey](https://support.auth0.com/center/s/article/detecting-passkey-usage-in-auth0-post-login-actions) · [Manajemen sesi](https://support.auth0.com/center/s/article/maintaining-a-single-session-per-user) |
| Amazon Cognito Essentials | Untuk login langsung atau social IdP, 10.000 MAU pertama gratis, lalu US$0,015/MAU pada contoh harga AWS. Pada 12.000 MAU, US$30/bulan untuk komponen MAU. Email, SMS dan integrasi tambahan dihitung terpisah. | Managed login memiliki verifikasi dan pemulihan, passkey dengan pengaturan verifikasi pengguna, PKCE dan manajemen sesi. API daftar/hapus passkey yang terdokumentasi memakai token pengguna. Pemulihan saat seluruh faktor hilang memerlukan pembuktian jalur penghapusan faktor oleh petugas tanpa akses ke autentikator pengguna. [Harga](https://aws.amazon.com/cognito/pricing/) · [Fitur Essentials](https://docs.aws.amazon.com/cognito/latest/developerguide/feature-plans-features-essentials.html) · [Otorisasi API passkey](https://docs.aws.amazon.com/cognito/latest/developerguide/authentication-flows-public-server-side.html) |

Angka paket menggunakan USD, belum termasuk pajak, kurs atau layanan berkirim pesan. Daftar region Zitadel mencakup Australia, EU, Swiss dan AS. Sandbox harus memakai region yang disetujui pemilik data. Keputusan pengeluaran mengikuti O-15. [Region dan harga](https://zitadel.com/pricing) · [Register bukti proyek](../../business/TASKS.md)

Ketiganya mendokumentasikan Authorization Code + PKCE. Zitadel mendokumentasikan callback native terdaftar dan mensyaratkan Development Mode untuk HTTP lokal. Cognito mendokumentasikan penerimaan port loopback dinamis untuk pengujian dan dukungan URI aplikasi. Pilih callback Windows berdasarkan perilaku pada paket rilis, lalu uji dengan browser sistem. Pada ketiga opsi, Core tetap menerbitkan cookie aplikasi per host serta menerapkan masa berlaku dan pencabutan sesi aplikasinya sendiri. [Zitadel native](https://zitadel.com/docs/guides/manage/console/applications-overview) · [Auth0 PKCE](https://auth0.com/docs/get-started/authentication-and-authorization-flow/authorization-code-flow-with-pkce) · [Cognito authorize](https://docs.aws.amazon.com/cognito/latest/developerguide/authorization-endpoint.html) · [ADR identitas](../../adr/0006-identity-sso.md)

## Inventaris sumber lama

| Permukaan | Perilaku di basis |
| --- | --- |
| `accounts.users` | `id` teks merupakan kunci internal. Email dan `google_subject` masing-masing unik. Password opsional tersimpan sebagai salt dan hash scrypt dengan normalisasi NFKC. Baris menyimpan `verified`, `disabled`, `kind` dan `role`. `organizer.profiles.user_id` mereferensikan ID tersebut. Studio menyimpan ID aktor di antara lain `studio.bundles.created_by` dan `studio.issued_codes.changed_by`. [Akun](../../../services/core/api/src/auth/schema.sql) · [Password](../../../services/core/api/src/auth.rs) · [Profil](../../../services/core/modules/organizer/src/infrastructure/migrations.rs) · [Studio](../../../services/core/modules/studio-directory/src/lib.rs) |
| Web Hub | `kemxtri-<site>` dikirim sebagai cookie host-only dengan `Path=/`, `HttpOnly` dan `SameSite=Lax`. Origin HTTPS memakai prefiks `__Host-` dan atribut `Secure`. `kemxtri-oauth-<site>` sementara dipakai pada callback Google. Sesi menyimpan hash SHA-256 token dan `expires_at` 7 hari. Baris sesi lama hanya membawa pengenal pengguna, hash dan waktu kedaluwarsa. [Rute](../../../services/core/api/src/auth/routes.rs) · [Cookie situs](../../../services/core/api/src/config.rs) · [Autentikasi](../../../services/core/api/src/auth.rs) |
| Console dan Studio | `packages/session` mengirim email/password ke Hub lalu menggunakan bearer untuk sesi/RPC. `crates/desktop-session` menyimpan token di kredensial OS terpisah per aplikasi dan mengikatnya ke URL server. Respons 401 memicu pelepasan sesi pada klien. Backup Console dan koneksi server Studio juga mengirim bearer. Catat perlindungan RPC, SSE, Organizer dan transfer Studio saat mengganti validator. [Provider klien](../../../packages/sdk/auth-client/src/session/session.tsx) · [Kredensial OS](../../../apps/native/shared/desktop-session/src/lib.rs) · [Backup Console](../../../apps/native/console/src-tauri/src/backups.rs) · [Koneksi Studio](../../../apps/native/studio/src-tauri/src/server_link.rs) |
| Kedaluwarsa dan pencabutan | Hub memeriksa kedaluwarsa, status verifikasi dan status nonaktif. Logout menghapus satu hash. Reset password dan penonaktifan membuang sesi pengguna. Job Hub membersihkan sesi kedaluwarsa. `accounts.links` menyimpan hash tautan verifikasi/reset yang masih berlaku. [Rute](../../../services/core/api/src/auth/routes.rs) · [Penonaktifan](../../../services/core/api/src/services/users.rs) · [Pembersihan](../../../services/core/api/src/main.rs) |
| Google lama | Callback lebih dulu mencoba mengisi `google_subject` pada baris dengan email sama yang belum memiliki subject. Setelah cutover, pemanggil lama harus melewati pembuktian subject yang sudah tercatat atau serah-terima aktivasi yang dibuktikan. Riwayat penautan lama yang kepemilikannya meragukan masuk peninjauan. [Callback lama](../../../services/core/api/src/auth/routes/google.rs) |

## Titik integrasi Core dan klien

| Permukaan | Titik masuk dan pekerjaan integrasi |
| --- | --- |
| Core API | `auth::router` menangani callback identitas dan hanya mengeluarkan sesi Core. `accounts` v2 menambah pemetaan `(iss, sub)` pada baris akun yang sama dan atribut masa berlaku sesi. Transaksi penautan mengunci identitas dan baris akun, menyimpan pemetaan, serta menghapus sesi dan tautan lama. `identity.user_refs.id` dari F01-03 dan FK Organizer tetap terhubung via ID akun lama. [Entry Core](../../../services/core/api/src/main.rs) · [Migrasi akun](../../../services/core/api/src/auth/oidc.sql) · [Transaksi akun](../../../services/core/api/src/auth/store.rs) |
| Auth, Main, Organizer dan Team | Auth menyediakan pintu masuk ke masing-masing aplikasi. Main, Organizer dan Team memulai OIDC dari origin aplikasi dan mendapat cookie host-only pada callback. SDK mengirim aktivitas pengguna dari aplikasi kerja. Saat OIDC dikonfigurasi, pendaftaran baru dimulai pada login terkelola. Selama mode transisi (`OIDC_ALLOW_LEGACY_SESSIONS=true`), Core masih menerima login lama untuk akun yang belum tertaut, tetapi web dan desktop rilis ini hanya menawarkan login provider ([checkpoint rollback](STAGING.md#checkpoint-rollback-yang-kompatibel)). [Auth](../../../apps/web/auth/src/routes/index.tsx) · [Team](../../../apps/web/team/src/routes/index.tsx) · [Proxy lokal](../../../services/core/api/README.md) · [SDK](../../../packages/sdk/auth-client/src/index.ts) |
| SDK dan Windows | Console dan Studio mempertahankan `SessionProvider`, IPC dan Credential Manager. Saat opsi OIDC tersedia, `session_browser` membuka browser sistem. Native mengikat `state` serta S256 pada listener loopback sementara. Core memakai S256 tersendiri saat bertukar code provider dan mengeluarkan code handoff sekali pakai untuk pertukaran desktop. Token Core baru memakai format bearer RPC yang sama. [Command Console](../../../apps/native/console/src-tauri/src/commands/session.rs) · [Command Studio](../../../apps/native/studio/src-tauri/src/commands/session.rs) · [PKCE loopback](../../../apps/native/shared/desktop-session/src/browser.rs) · [Penyimpanan OS](../../../apps/native/shared/desktop-session/src/lib.rs) |

### Konfigurasi uji integrasi

- Set `OIDC_ISSUER`, `OIDC_WEB_CLIENT_ID`, dan `OIDC_WEB_CLIENT_SECRET` pada Core. Daftarkan callback `<origin-aplikasi>/api/auth/oidc/callback` untuk Main, Organizer dan Team. `TEAM_ORIGIN` menetapkan origin Team. Auth membaca daftar origin lewat `/api/sites`. Provider harus memberi email terverifikasi melalui ID token atau UserInfo, bersama `auth_time` segar saat `prompt=login` dan `max_age=0`. Bila ID token memiliki lebih dari satu audience, isi `OIDC_TRUSTED_AUDIENCES` hanya dengan audience tambahan yang sudah disetujui, dan buktikan `azp` sesuai klien.
- Gunakan `OIDC_CONSOLE_CLIENT_ID` dan `OIDC_STUDIO_CLIENT_ID` untuk dua klien publik. Daftarkan callback Core yang sama pada origin API yang dipakai aplikasi Windows. Windows menerima hanya callback `http://127.0.0.1:<port>/oauth/callback` di port sementara miliknya. Pastikan provider mengembalikan subject akun yang konsisten di ketiga klien. Uji endpoint logout terkelola dengan `OIDC_END_SESSION_URL` bila disediakan, bersama redirect pulang ke root origin aplikasi. Core mencabut sesi sendiri sebelum redirect. Token provider tidak dipakai sebagai token RPC.
- Untuk akun password lama, pengguna membuktikan kata sandi yang tercatat sebelum pemulihan transisi atau memakai kode pemulihan hasil verifikasi petugas. Setelah pemilik terverifikasi, operator DB yang ditunjuk dapat menjalankan `kemxtri-core-api issue-oidc-recovery <user-id> <reviewer-id> <case-ref>` di terminal privat. Batasi referensi kasus pada pengenal tanpa PII. Kode berlaku 30 menit dan dikonsumsi bersama penautan. Pilihan Google hanya berlaku untuk subject yang asal penautannya sudah terbukti, dibandingkan secara persis. Subject bawaan v1 belum terbukti, sehingga pemiliknya memakai password atau kode pemulihan. Pengguna lama yang terlanjur masuk dengan email baru dipulihkan dengan `release-oidc-identity <user-id> <reviewer-id> <case-ref>`, lalu mengaktifkan akun lama. [Catatan kompatibilitas](../../../services/core/api/README.md#upgrading-to-accounts-v2-oidc)
- Jalankan PostgreSQL pada database sekali pakai. `KEMXTRI_F01_06_DATABASE_URL` menunjuk database loopback. `cargo test --locked -p kemxtri-core-api --test f01_06_oidc -- --ignored` menguji upgrade dan transaksi pada database kosong. `node tests/contract/f01-06-oidc.mjs <core-executable>` menjalankan fixture OIDC bertanda tangan pada loopback dan memerlukan database sekali pakai terpisah. `OIDC_ALLOW_LOOPBACK_HTTP=true` hanya untuk fixture OIDC lokal. Bukti Windows penuh tetap membutuhkan paket rilis dan autentikator uji.

## Kontrak migrasi untuk dibuktikan

- Jaga `accounts.users.id`, profil dan riwayat. Pemetaan unik `(iss, sub)` merujuk ke ID itu. Putuskan pemetaan Google dari `sub` upstream yang sudah tercatat dan bukti baru yang bisa diverifikasi. Subject Zitadel adalah subject issuer Zitadel. Jika memakai API penautan upstream, buktikan identitas Google yang ditautkan ke principal Zitadel yang tepat. Satu email yang cocok, termasuk `email_verified`, menghasilkan peninjauan saat bertabrakan dengan akun lama. [API penautan IdP](https://zitadel.com/docs/reference/api/user/zitadel.user.v2.UserService.AddIDPLink)
- Akun password membuktikan kata sandi lama melalui reautentikasi Hub atau menjalani pemulihan dengan verifikasi kepemilikan yang ditinjau, kemudian membuktikan kontrol identitas OIDC. Ikat kedua bukti ke aktivasi berumur pendek dan sekali pakai. Tautan reset lama dan sesi lama sendiri tidak cukup untuk menautkan identitas. Tahan akun nonaktif, riwayat Google ambigu dan benturan antar-subject untuk peninjauan. Verifikasi email serta reset rutin akun OIDC dilakukan melalui jalur provider yang sama.
- Dalam satu transaksi Core, simpan tautan dan cabut semua sesi lama milik pengguna. Tutup penerbitan sesi dari password atau Google lama untuk akun yang telah ditautkan, termasuk permintaan yang berimpit dengan cutover. Coba ulang dan uji rollback tanpa membuat akun, tautan, atau riwayat ganda. Pertahankan format RPC lama dan penanganan 401, serta buktikan jalur kompatibilitas yang menghormati pencabutan.
- Terbitkan sesi Core yang terikat aplikasi. Web memakai cookie per host dengan `Secure`, `HttpOnly`, path dan proteksi CSRF, serta tanpa atribut `Domain`. Windows menggunakan browser sistem, klien publik terpisah per aplikasi, Authorization Code dengan PKCE `S256`, state/nonce, callback terdaftar, dan simpan kredensial di penyimpanan OS. Uji redirect loopback untuk Windows di sandbox. Jika konfigurasi native menuntut release dalam mode produksi dengan URI aplikasi, uji pendaftaran URI terpisah untuk Console dan Studio serta callback pada paket Windows rilis. Validasi `iss`, tanda tangan/JWKS, `aud`, `azp` saat relevan, waktu dan nonce. [RFC 8252](https://www.rfc-editor.org/info/rfc8252/) · [Endpoint OIDC](https://zitadel.com/docs/apis/openidoauth/endpoints) · [Konfigurasi aplikasi](https://zitadel.com/docs/guides/manage/console/applications-overview)
- Terapkan timeout di server untuk setiap akses terlindungi. Timer idle mengikuti aktivitas pengguna, sehingga polling, SSE, refresh token dan sinkronisasi latar tidak memperpanjangnya. Logout membatalkan sesi Core dan membersihkan cookie atau kredensial Windows, serta menangani sesi dan refresh provider sesuai cakupan logout yang diuji. Ketika batas tercapai, login baru mensyaratkan autentikasi baru meski SSO provider masih aktif. Buktikan pergantian `auth_time`, perilaku back/refresh dan penolakan credential lama. [Batas sesi](../../architecture/TEST-AND-UAT-PLAN.md#batas-sesi-pilot) · [Endpoint revoke dan logout](https://zitadel.com/docs/apis/openidoauth/endpoints)

## Fixture dan bukti sandbox

Gunakan [identity-fixture.json](identity-fixture.json) pada database Hub/Core yang dapat dibuang. Buat akun, password, sesi lama dan referensi melalui jalur fixture implementasi. Label sesi merupakan pengenal pemeriksaan. Biarkan test runner membuat credential sementara. Jalankan setiap skenario dari data awal. Untuk uji serentak, pakai dua percobaan dengan bukti yang mengarah ke pemetaan yang sama, lalu ulangi dengan dua principal berbeda untuk satu ID lama. Bandingkan kunci, jumlah dan isi referensi sebelum/sesudah, serta daftar sesi aktif setiap pengguna. Uji pasangan `iss/sub` dengan issuer berbeda dan URL callback yang berada di luar allowlist.

| Lingkungan atau akses | Bukti penerimaan yang perlu disimpan |
| --- | --- |
| Stack terisolasi dengan snapshot Hub sintetis, clock terkendali, IdP lokal untuk uji deterministik, dan build klien lama serta baru | Pair hasil antara RPC lama dan SDK, jumlah serta referensi sebelum/sesudah, status akses setelah pencabutan pada browser dan Windows, penolakan benturan, kegagalan transaksi dan retry. Jalankan sebelum dan tepat di batas waktu setiap aplikasi, termasuk polling selama idle dan aktivitas di aplikasi lain. |
| Tenant Zitadel sandbox yang disediakan pemilik, dengan Hosted Login V2, issuer terdokumentasi, email uji yang bisa diterima, Google test IdP dan callback yang terdaftar | Login baru dan lama, verifikasi email, alur reset, persamaan subject yang diperlukan antar-klien, bukti penautan Google tanpa pencocokan email, logout, revocation dan autentikasi baru saat sesi berakhir. Simpan klaim yang relevan secara tersamar dan atribut cookie tanpa nilainya. |
| Windows interaktif dengan paket Console dan Studio serta browser sistem | Uji callback dan PKCE kedua aplikasi, penolakan callback atau state yang salah dalam fixture, pembatasan credential per aplikasi dan server, pembersihan credential setelah logout/401, dan akses RPC/sinkronisasi yang masih didukung. |
| Akses operator sandbox dengan cakupan daftar/hapus faktor, daftar/cabut sesi, serta dua authenticator terpisah | Untuk F01-07, tunjukkan pendaftaran dan login dengan perangkat utama maupun cadangan, dan bukti `amr`/`acr` yang bisa dipakai Core. Saat semua faktor hilang, verifikasi operator gagal lalu berhasil, seluruh sesi serta passkey lama ditolak, dan akses sensitif baru pulih setelah dua faktor pengganti terdaftar. [Uji MFA](../../architecture/TEST-AND-UAT-PLAN.md#mfa-dan-pemulihan-akun-pilot) |

Catat per percobaan SHA build Hub/Core dan klien, edisi Windows atau versi browser, konfigurasi sandbox yang memengaruhi hasil, tanggal UTC, penguji, perintah atau tindakan, hasil aktual, dan referensi artefak tersamar. Hapus token, authorization code, cookie, URL reset, konfigurasi rahasia dan identifier provider asli dari artefak. Simpan status penerimaan berdasarkan bukti yang direkam.

### Hasil persiapan 4 Desember 2026 UTC

Penguji Codex pada worktree Windows, basis sumber `a4ed0c184d5f4029ad818efce51571356db0e7a8`. `Get-Content -Raw -Encoding UTF8 docs/reference/f01-06/identity-fixture.json` dibaca ke pemeriksaan V8 terisolasi. `JSON.parse` dan assertion referensi memeriksa 5 akun, 5 sesi, 3 referensi riwayat, 8 skenario penautan, 7 skenario siklus akun, dan 18 ekspektasi waktu per aplikasi. Seluruh pemeriksaan fixture lulus. Bukti yang disimpan hanya data sintetis dan hitungan ini. Build aplikasi, migrasi PostgreSQL, alur browser/provider, klien Windows, dan uji penerimaan masih menunggu F01-03/F01-04 dan akses sandbox yang sesuai.

### Hasil komponen lokal 5 Desember 2026 UTC

Penguji Codex di Windows 11 Pro, Rust 1.100.0, basis `fca0e9ec6474bc8b8b208ef81e91c35de9c5b9fc`. `rustc --edition 2024 --test -D warnings -F unsafe_code services/core/api/src/auth/policy.rs -o <scratch>/policy-tests.exe`, lalu `policy-tests.exe`. Lima uji sintetis lulus meliputi batas waktu tiap aplikasi, sesi lintas aplikasi, inkonsistensi waktu, pembuktian dua akun melalui password atau recovery, dan kecocokan subject Google. `rustfmt --check --edition 2024 services/core/api/src/auth/policy.rs` juga lulus. Pengujian hanya mengompilasi modul kebijakan tanpa dependensi workspace. Rute, transaksi basis data dan alur login belum menjalankan kebijakan ini.

### Hasil integrasi terfokus 5 Desember 2026 UTC

Penguji Codex pada Windows 11 Pro, Rust 1.100.0, Node 26.13.1, pnpm 11.25.0, basis `df00aae1285568eadda2324f340a0699bb027966` dengan perubahan F01-06 di worktree. Belum ada SHA commit F01-06.

| Pemeriksaan | Hasil aktual |
| --- | --- |
| `cargo check --locked --offline -j 1 -p kemxtri-core-api --tests` dengan cache build host | Lulus untuk Core dan target test. |
| `cargo check --locked --offline -j 1 -p kemxtri-desktop-session --tests` | Lulus untuk library desktop dan target test. |
| `pnpm --workspace-concurrency=2 --filter @workspace/auth-client --filter @workspace/session --filter auth --filter main --filter organizer --filter team --filter console --filter studio typecheck` | Delapan paket lulus. |
| `psql -U postgres -v ON_ERROR_STOP=1` pada `postgres:17` lokal disposable dengan `--network none` | `schema.sql` menerima baris akun dan sesi sintetis lama, migrasi `oidc.sql` mempertahankan keduanya, dan constraint menolak pasangan OIDC serta profil sesi yang tidak lengkap. |
| Uji policy `rustc --test` | Lima uji sintetis lulus setelah penambahan nama aplikasi untuk penyimpanan. |
| `cargo test --locked --offline -j 1 -p kemxtri-core-api --test f01_06_oidc -- --ignored --no-capture` | Satu uji PostgreSQL lulus dalam 0,41 detik. Fixture v1 naik ke v2, rollback mempertahankan sesi lama, cutover mempertahankan ID dan profil, sesi serta tautan lama tercabut, satu dari dua penautan serentak berhasil, dan kode pemulihan dikonsumsi dengan catatan audit. |
| `node tests/contract/f01-06-oidc.mjs target/debug/kemxtri-core-api.exe` | Smoke bertanda tangan lulus. Klaim email yang belum terverifikasi ditolak. Cookie Main, Organizer dan Team terikat host. Aktivasi password mencabut token RPC lama. Pertukaran PKCE sintetis Console dan Studio mempertahankan ID, menolak verifier yang salah dan replay, serta mencabut sesi saat logout. |

Uji runtime memakai dua database terpisah pada `postgres:17` sekali pakai yang hanya dipublikasikan ke loopback. Smoke HTTP meniru header `Host` dari proxy HTTPS dan memakai issuer sintetis loopback. SHA-256 executable Core yang diuji `827d1c0d11c5a35e102aacb3c7310dc99dc9cf4ca73dc030eaba1f0698b51cd9`. Build paket Tauri, browser Windows interaktif, dan alur Google, pengiriman verifikasi, reset serta logout pada tenant OIDC terkelola masih menunggu bukti penerimaan. Uji perangkat passkey cadangan dan pencabutan faktor tetap mengikuti O-05/F01-07.

### Tindak lanjut review dan staging

Build dengan SHA-256 di atas mendahului perubahan review berikut. Ulangi fixture PostgreSQL dan smoke HTTP pada kandidat terbaru. Smoke mode pilot menerbitkan bearer legacy di mode transisi terlebih dahulu, lalu me-restart Core dalam mode pilot dengan database yang sama dan memeriksa penolakan bearer tersebut. Jalankan smoke kedua pada database terpisah dengan `KEMXTRI_F01_06_LEGACY_MODE=true` untuk menelusuri pencabutan sesi lama saat akun ditautkan.

Smoke yang diperluas mencakup undangan staf sintetis melalui log proses localhost, penolakan issuer/audience/nonce yang salah, callback desktop paralel, akses RPC Console dan Studio, serta pencabutan cookie, bearer aktif dan handoff yang belum ditukar. Callback yang dimulai sebelum pencabutan diuji dengan jam IdP yang mendahului Core. Fixture PostgreSQL memeriksa akses melalui validator sesi di sekitar batas absolut dan idle kelima aplikasi. Jalankan lagi kedua fixture sebelum mencatat hasil runtime terbaru. [Smoke HTTP](../../../tests/contract/f01-06-oidc.mjs) · [Fixture PostgreSQL](../../../services/core/api/tests/f01_06_oidc.rs)

Aktivasi Google langsung memerlukan subject yang tercatat dengan asal penautan yang dapat dibuktikan. Subject dari v1 memiliki asal yang belum terverifikasi dan memakai jalur peninjauan kepemilikan. Pengguna lama dapat mengaktifkan akun dengan bukti password yang memenuhi syarat atau kode pemulihan dari operator. Undangan staf baru dapat digunakan untuk menyiapkan kata sandi pertama. Owner Console menerbitkan ulang undangan v1 bagi staf yang belum menyiapkan kata sandi. Migrasi membatalkan tautan reset lama pada akun internal tanpa kata sandi karena v1 memakai tipe yang sama untuk undangan dan reset.

Jika OS gagal membuka browser untuk logout, aplikasi menghapus sesi lokal dan menampilkan tombol untuk mencoba lagi selama proses desktop masih berjalan. Uji paket Windows perlu memastikan percobaan ulang membuka kembali URL yang dikeluarkan Core serta memastikan provider mengakhiri sesi kedua klien.

| Konfigurasi staging | Sumber dan tujuan |
| --- | --- |
| `TEAM_ORIGIN` | Origin HTTPS Team. Compose memakai `https://${TEAM_DOMAIN}` sebagai nilai bawaan. Set port HTTPS secara eksplisit bila staging loopback memakai port nonstandar. Core memilih host callback dan cookie sesi Team dari origin ini. Caddy meneruskan `/api/sites` dari Auth melalui matcher `/api/*` yang sudah dipakai keempat host. |
| `OIDC_ISSUER`, `OIDC_WEB_CLIENT_ID`, `OIDC_CONSOLE_CLIENT_ID`, `OIDC_STUDIO_CLIENT_ID` | Metadata issuer dan tiga pengenal klien berbeda yang wajib tersedia. Daftarkan callback HTTPS eksplisit dan cocokkan subject lintas klien. |
| `OIDC_WEB_CLIENT_SECRET` | Rahasia klien web dari penyimpanan rahasia staging. Hanya Core yang menerima nilai ini. Kedua klien Windows publik memakai PKCE. |
| `OIDC_REVOCATION_SECRET` | Wajib saat OIDC dikonfigurasi. Rahasia acak terpisah untuk Core dan adapter event identitas. Adapter memverifikasi event provider sebelum memanggil `POST /api/auth/oidc/revoke` dengan bearer rahasia dan JSON `issuer`, `subject`, `eventId`. ID event stabil pada retry. Core mengunci identitas, mencabut sesi dan handoff secara atomik, lalu menolak autentikasi yang mendahului pencabutan. |
| `OIDC_END_SESSION_URL` dan `OIDC_TRUSTED_AUDIENCES` | Endpoint end-session dan audience tambahan yang telah diizinkan pada konfigurasi O-05. Native logout memakai ID klien dari sesi yang dicabut. |
| `OIDC_ALLOW_LEGACY_SESSIONS` dan `OIDC_ALLOW_LOOPBACK_HTTP` | Mode transisi eksplisit dan fixture issuer loopback. Biarkan kosong pada kandidat pilot terkelola. |

Setelah F01-05 terintegrasi, gunakan project Compose sekali pakai dan data sintetis. Periksa penolakan startup saat rahasia web atau salah satu ID klien native kosong, origin berbenturan, atau salah satu origin pilot nonlokal memakai HTTP. Periksa log tanpa mencatat nilai secret. Pada konfigurasi utuh, periksa `/api/sites` dari Auth, callback yang terdaftar pada tiap host web dan kedua klien Windows, atribut cookie tersamar, permintaan dengan callback atau state yang salah, dan penolakan penggunaan sesi legacy dalam mode pilot. Buktikan bahwa provider yang dipilih menerbitkan event reset atau pencabutan yang diverifikasi adapter, lalu cocokkan pencabutan seluruh sesi dan handoff Core serta retry. Simpan SHA image, tanggal UTC, penguji, perintah, dan hasil tersamar.

Jika Zitadel dipilih, evaluasi pemetaan event reset ke adapter melalui Actions V2. Dokumentasi provider menjelaskan tanda tangan HMAC atas body dan timestamp. Validasi jenis event, subject, verifikasi tanda tangan, dan karakteristik retry dari tenant yang disetujui sebelum menutup acceptance. [Actions V2](https://zitadel.com/docs/guides/integrate/actions/usage)

### Hasil setelah sinkronisasi F01-05

Penguji Codex pada 5 Desember 2026 UTC, Windows 11 Pro 10.0.26300, Rust 1.100.0, Node 26.13.1, Docker Engine 29.9.3 dan Compose 5.7.0. Kandidat berasal dari `7346bf89c522d8b80e881e3e5e449cb65e65f875` dengan perubahan F01-06 di worktree. SHA-256 executable Core `2f8a64f2f2418f49c86b154121b87a71c0c219f873af334cac1418ec8d124ee3`.

| Pemeriksaan | Hasil aktual |
| --- | --- |
| `cargo check --locked --offline -j 1 -p kemxtri-core-api -p kemxtri-desktop-session --tests`, `cargo build --locked --offline -j 1 -p kemxtri-core-api`, serta `cargo test --locked --offline -j 1 -p kemxtri-core-api --test f01_06_oidc --no-run` | Ketiganya lulus dalam satu slot compiler. API berasal dari build debug Windows. Paket Tauri dan image rilis kandidat tidak dibangun dalam slot ini. |
| Executable `f01_06_oidc` dengan `--ignored --no-capture` | Satu fixture lulus dalam 0,54 detik pada PostgreSQL 17.12 disposable loopback. Hasil mencakup migrasi v1 ke v2, penolakan bukti email saja, rollback transaksi, preservasi ID dan profil, pemulihan, pencabutan sesi lama dan batas waktu kelima profil. |
| `node tests/contract/f01-06-oidc.mjs target/debug/kemxtri-core-api.exe` dengan database terpisah untuk pilot dan `KEMXTRI_F01_06_LEGACY_MODE=true` | Kedua mode lulus. Kandidat menerima konfigurasi lengkap dan menolak konfigurasi parsial. `migrate` serta `verify-schema` lulus dalam mode migrasi terkelola. Auth menerima daftar origin melalui `/api/sites`. Smoke mencakup startup, undangan sintetis, verifikasi klaim, cookie per host, bearer sebelum cutover, paralel PKCE, logout, dan pencabutan cookie, bearer, handoff serta callback yang sedang berjalan. |
| `docker compose -p <fixture> --env-file <fixture.env> -f deploy/prod/compose.yaml config --format json` | Render mode legacy dan pilot lulus. Nilai bawaan serta override `TEAM_ORIGIN` benar. Sepuluh pengaturan OIDC diteruskan hanya ke Core. Bukti menyimpan hasil assertion tanpa nilai konfigurasi. |
| `caddy validate --config /etc/caddy/Caddyfile --adapter caddyfile` dan probe HTTPS Node memakai CA lokal pada Caddy 2.11.9 | Caddyfile produksi lulus validasi dan kedua probe TLS. `/api/sites` pada Auth dan `/api/auth/oidc/callback` pada Team mencapai upstream sintetis melalui ingress. Core Windows dan Caddy diuji sebagai pemeriksaan terpisah tanpa image rilis kandidat baru. |
| Rollback mode transisi pada executable yang sama dan `web verify-schema` pada image API F01-05 cache `18cf11302c69d1e20dd7fc6a96b835e9efe5d157` | Restart dari pilot ke mode transisi tetap menerima sesi OIDC dengan ID lama dan menolak bearer legacy yang sudah tercabut. Image F01-05 menolak database accounts v2 dengan `error.newerData`. Untuk kembali ke executable pramigrasi, ikuti pemulihan lintas versi dengan cadangan pramigrasi. Jalur transisi pada build yang membaca accounts v2 mempertahankan data pascamigrasi. [Runbook pemulihan](../../runbooks/PRODUCTION-DEPLOYMENT.md) |

Database, upstream dan jaringan fixture dibersihkan. Bukti memakai data sintetis tanpa credential. Bukti O-05, perilaku logout dan reset dari provider terkelola, serta penerimaan browser pada paket Windows tetap terbuka.

### Uji browser dan Windows dengan IdP sintetis

Jalankan PostgreSQL 17 pada container disposable dengan publikasi hanya ke `127.0.0.1`. Gunakan database kosong dengan awalan `f0106_`. Atur `KEMXTRI_F01_06_DATABASE_URL` ke database tersebut dan jalankan `node tests/contract/f01-06-oidc.mjs target/debug/kemxtri-core-api.exe --serve`. Fixture mencetak origin loopback untuk Main, Organizer, Auth dan Team serta lokasi direktori sementara. Endpoint provider, Core dan proxy mendengarkan loopback. Proses Core menerima konfigurasi sintetis yang ditetapkan fixture. Akun staf diaktifkan dari password sementara melalui Core dan email/Google eksternal tidak dikonfigurasi. Ketik `stop` disusul Enter untuk menghentikan fixture dan membersihkan direktori sementara.

Untuk build web aktual, jalankan `pnpm --workspace-concurrency=1 --filter auth --filter main --filter organizer --filter team build`. Pakai argumen `--serve-apps` menggantikan `--serve` pada database kosong terpisah. Satu proses fixture menyajikan halaman dan aset dari empat direktori `dist/client` yang tetap dan meneruskan seluruh permintaan `/api/*` ke Core fixture. Gunakan profil browser sementara. Uji login ketiga web, Auth `/api/sites`, isolasi sesi, logout dan reload. Probe HTTP sebelumnya tetap menjadi bukti atribut cookie HTTPS produksi.

Untuk probe library desktop di Windows, salin origin Organizer dari log ke `KEMXTRI_F01_06_NATIVE_ORIGIN` tanpa garis miring akhir. Dari profil Windows yang disiapkan untuk pengujian, jalankan `cargo test --locked --offline -j 1 -p kemxtri-desktop-session --test f01_06_browser -- --ignored --no-capture`. Probe membuka browser sistem dengan implementasi PKCE native, memeriksa scope Console/Studio dan keychain dengan nama unik, membatasi kredensial ke origin penerbit dan menghapusnya saat selesai. Periksa dua baris end-session pada log yang menyebut klien Console dan Studio. Scope instance aktual tetap diuji terpisah.

Untuk executable aplikasi, pakai cache Cargo sebelumnya dengan `CARGO_BUILD_JOBS=1`, `CARGO_NET_OFFLINE=true` dan `CARGO_BUILD_BUILD_DIR=D:/Projects/kemxtri/target`, dengan `CARGO_TARGET_DIR` mengarah ke `target` worktree. Bangun berurutan dengan `pnpm --filter console tauri build --no-bundle --ci` dan `pnpm --filter studio tauri build --no-bundle --ci`. Jalankan `./tests/contract/f01-06-windows.ps1 -App Console -Origin http://127.0.0.1:<port>` lalu gunakan `-App Studio` pada build Studio. Peluncur memeriksa marker fixture, menyiapkan `settings.json` UTF-8 dan memberi setiap proses direktori data sementara yang memisahkan instance Tauri serta entri Windows Credential Manager. `-PrepareOnly` memeriksa pembuatan profil tanpa membuka aplikasi. Uji sign-in, reload, akses Console/Studio, keluar, dan masuk ulang. Catat SHA-256 yang dikeluarkan peluncur dan hasil tanpa token atau URL callback.

Pada Chromium 152 Incognito, penguji Codex pada 5 Desember 2026 UTC membuka halaman fixture menggunakan Core SHA-256 `2f8a64f2f2418f49c86b154121b87a71c0c219f873af334cac1418ec8d124ee3` dan PostgreSQL 17.12 disposable. Browser login Organizer, Team dan Main. Sesi host lain kosong sebelum login, cookie sesi tidak terbaca JavaScript, dan Auth menerima tiga origin dari `/api/sites`. Pembaruan jam aktivitas sintetis menjadi 31 menit pada Team hanya memutus sesi Team. Logout Organizer mencapai endpoint end-session sintetis dan sesi Main tetap berlaku. Ini bukti browser dengan halaman fixture HTTP loopback.

Kemudian pada lingkungan yang sama, penguji menjalankan build Vite 8.3.8 keempat web secara serial dengan `NODE_OPTIONS=--max-old-space-size=768`. Keempat build lulus. SHA-256 `dist/client/index.html` masing-masing adalah:

| Aplikasi | SHA-256 |
| --- | --- |
| Auth | `b700ad309f163a8694be01fee4dc915e7f986ed8456a06deaf8396aa734d5800` |
| Main | `21ca97004e7b7f71d88f23a929b2635d315acf9d78ec3191d94a5039c22d5ed5` |
| Organizer | `2680ff76111ca574c3f39bdcb12b1afa35576fcbee1eee38f8e365d7207c0a7d` |
| Team | `642733d534e78cebc93369b90b79336acbe3e852dbcc0f5b70ac1429f5716079` |

Chromium Incognito membuka artefak tersebut melalui `--serve-apps`. Auth `/login` menampilkan tiga tujuan dari `/api/sites`. Login Organizer berakhir di `/account`. Team dan Main meminta login sendiri. Logout melalui akun Organizer mencapai end-session sintetis dan Team serta Main tetap masuk. Setelah waktu idle Team digeser ke 31 menit pada baris sintetis, reload Team menampilkan pilihan login dan Main tetap masuk. Cookie sesi ketiganya tidak terbaca oleh JavaScript. Proxy menolak Host asing dengan 421 dan Core menolak logout lintas origin dengan 403. Listener proxy dan database dipastikan hanya pada loopback. Fixture PostgreSQL memakai sekitar 84 MiB dari batas 192 MiB selama pemeriksaan isolasi.

Probe Windows dibangun dengan `cargo test --locked --offline -j 1 -p kemxtri-desktop-session --test f01_06_browser --no-run` menggunakan cache sebelumnya. Build probe selesai dalam 4 menit 57 detik. SHA-256 executable probe `8348982ad93d571ce4262408d934fb0992f8c73ba8fb766e715a7428fccea93b`. Executable dijalankan dengan `--ignored --no-capture` dan `KEMXTRI_F01_06_NATIVE_ORIGIN` menunjuk fixture loopback. Satu uji lulus dalam 1,68 detik. Browser sistem menyelesaikan PKCE kedua klien, Credential Manager memisahkan aplikasi dan origin, RPC mencocokkan scope, sesi menghasilkan 401 setelah logout, dan log provider sintetis mencatat end-session Console serta Studio.

Tab Incognito dan fixture Core/PostgreSQL ditutup. Pemeriksaan RAM awal setelahnya menunjukkan 1,21, 1,06 dan 0,99 GiB bebas. Probe library selesai otomatis melalui browser bawaan. Paket, image staging terintegrasi dan UAT tenant O-05 belum diuji pada putaran ini.

`f01-06-windows.ps1 -PrepareOnly` lulus untuk Console dan Studio. Keduanya mendapat direktori berbeda serta pengaturan UTF-8 tanpa BOM. Origin eksternal ditolak. Relay yang membaca artefak web lulus probe marker `x-kemxtri-fixture` untuk prapemeriksaan peluncur. Log fixture menyimpan metode, path dan status pada permintaan startup, PKCE native dan logout, tanpa query maupun header.

Setelah slot satu job disetujui, build `pnpm --filter console tauri build --no-bundle --ci` lulus. Rust release selesai dalam 5 menit 45 detik. SHA-256 `target/release/kemxtri-console.exe` adalah `4c8a33589faa0e39a39ca328b099cb8e7382698fffa1253ad0f7be9d97a9aeac`. Executable dibuka melalui peluncur dengan profil baru pada fixture PostgreSQL yang terpisah. Relay mencatat `POST /api/v1/rpc/app_info 200` dan `GET /api/auth/options 200` dari proses Console. Proses, profil, Core serta PostgreSQL sintetis dibersihkan sesudah smoke startup. Helper UI Windows melaporkan `os error 2` ketika membuka native pipe pada percobaan startup itu. Build Studio belum dimulai karena slot dikembalikan ke F01-08.

### Hasil Console melalui WebView2

Penguji Codex pada 5 Desember 2026 UTC memakai executable Console dan Core dengan SHA-256 di atas, Windows 11 Pro 10.0.26300, Playwright Core 1.65.2 dari cache, serta PostgreSQL 17.12 disposable. Dari fixture `--serve` yang sudah siap, jalankan `node tests/contract/f01-06-desktop.cjs target/release/kemxtri-console.exe <playwright-core-dir> <origin-organizer>`. Harness menyiapkan profil Console dan WebView2 baru, membuka satu endpoint DevTools loopback, serta memakai browser sistem untuk redirect dari IdP sintetis. Tidak ada build tambahan.

Kedua run lulus pada UI Console aktual. Tombol masuk menyelesaikan IPC native, PKCE dan callback browser. Relay mencatat status 200 untuk `/api/auth/oidc/native/start` dan `/api/auth/oidc/native/exchange`. Credential Manager mengembalikan bearer pada origin yang benar sebelum dan sesudah reload. Mengubah origin pada profil fixture membuat kredensial itu tidak tersedia sampai origin penerbit dipulihkan. Endpoint aktivitas menerima bearer untuk Console dengan 204 dan menolak penggunaan bearer yang sama untuk Studio dengan 401. Logout dari menu Console mendapat 200, mencapai end-session IdP sintetis dengan klien Console, menghapus kredensial Windows, dan membuat bearer lama mendapat 401 pada `whoami`. Bukti hanya menyimpan status, SHA-256, versi dan hasil assertion. Profil, Core dan PostgreSQL disposable sudah dibersihkan.

### Hasil Studio melalui WebView2

Penguji Codex pada 5 Desember 2026 UTC, basis `7346bf89c522d8b80e881e3e5e449cb65e65f875`, Windows 11 Pro 10.0.26300, Rust 1.100.0, Playwright Core 1.65.2 dan PostgreSQL 17.12. `pnpm --filter studio tauri build --no-bundle --ci` lulus dengan satu job dan cache Cargo F01-05. Rust release selesai dalam 4 menit 44 detik. SHA-256 `target/release/kemxtri-studio.exe` adalah `a54e1aad45516b06ae444eef82bcda9c9331b9d3daf8b7bc7e2733e9bdd71a1d`. Hash Console tetap `4c8a33589faa0e39a39ca328b099cb8e7382698fffa1253ad0f7be9d97a9aeac` dan hash Core tetap `2f8a64f2f2418f49c86b154121b87a71c0c219f873af334cac1418ec8d124ee3`.

Gunakan `node tests/contract/f01-06-oidc.mjs target/debug/kemxtri-core-api.exe --serve --prelinked-staff` dengan database `f0106_studio_cdp` baru. Mode ini mencetak issuer lokal dan tidak menjalankan aktivasi akun. Masukkan satu akun staf sintetis yang sudah tertaut pada database disposable, dengan parameter `issuer` diambil dari log fixture.

```sql
INSERT INTO accounts.users (id, email, name, verified, kind, role, oidc_issuer, oidc_subject)
VALUES ('f0106-prelinked-staff', 'staff@example.test', 'Synthetic Staff', true,
        'internal', 'owner', :'issuer', 'synthetic-interactive-staff');
```

`node tests/contract/f01-06-desktop.cjs target/release/kemxtri-studio.exe <playwright-core-dir> <origin-organizer>` lulus pada executable Studio aktual. Relay mencatat native start, exchange dan logout masing-masing 200. IdP sintetis menerima end-session untuk klien Studio. Credential Manager mempertahankan sesi saat reload dan menolak pemakaian dari origin lain. Aktivitas Studio mendapat 204 dan Console mendapat 401. `list_users` mendapat 403 meski fixture memakai role Owner. Logout dari menu Studio menghapus kredensial lokal dan `whoami` dengan bearer lama mendapat 401.

Smoke regresi Console dengan harness dan database yang sama lalu lulus pada profil sementara yang berbeda. Aktivitas Console mendapat 204 dan Studio 401, `list_users` mendapat 200, serta logout menghapus kredensial dan mencabut bearer. Proses, profil WebView2, PostgreSQL dan jaringan fixture dibersihkan. Build Windows dan web yang telah lulus dipertahankan. [Prosedur image staging kandidat](STAGING.md)

### Perbaikan sumber pascareview kandidat

Review defensif pada fingerprint `7b7e21260f9dc0e059ac99d91eaf2283c87ee225975d99a3c5338cf6789ccee5` menemukan dua blocker tinggi serta celah undangan, logout, host cookie, cutover dan SSE. SHA-256 build dan image di bagian sebelumnya tetap menjadi bukti bagi snapshot yang diuji saat itu. Hasil Core dan library desktop pascareview dicatat terpisah di bawah.

- Penautan Google v1 memerlukan bukti pemulihan yang sudah ditinjau. Core menyimpan provenance hanya saat membuat akun Google langsung tanpa memilih akun yang sudah ada berdasarkan email. Guard Owner menghitung akun yang dapat masuk pada issuer dan mode aktif, serta menyerialkan perubahan peran dan status. Migrasi membatalkan tautan undangan v1 yang ambigu. Owner Console dapat menerbitkan ulang undangan dengan tujuan khusus untuk akun staf yang masih menunggu kata sandi pertama.
- Aktivasi staf memberikan konfirmasi untuk kembali ke desktop. Callback Organizer tidak menerbitkan sesi web untuk staf internal. Logout web membatalkan flow browser yang masih tertunda dan mencabut sesi yang sudah dihasilkan flow tersebut. Callback yang sedang bertukar code memeriksa kembali flow di dalam transaksi penerbitan sesi.
- Core menyimpan hasil logout berbasis hash token selama lima menit agar retry dapat mengambil kembali URL end-session provider. Console dan Studio menampilkan kegagalan pencabutan dan mempertahankan pilihan retry ketika server belum mengonfirmasi logout. Setelah pencabutan Core berhasil, kegagalan membuka browser tetap dapat dicoba ulang.
- Konfigurasi OIDC mengharuskan hostname cookie terpisah untuk pilot dan memeriksa kecocokan domain ingress dari Compose. HTTP localhost masih dapat memakai port berbeda saat pengembangan. SSE memvalidasi sesi sebelum mengirim nama topik dan berhenti ketika pemeriksaan berkala gagal.
- Startup pilot mencabut bearer dan cookie legacy tanpa profil agar token dari sebelum cutover tetap tertolak ketika mode transisi dipulihkan. [Urutan rollout dan rollback kompatibel](STAGING.md#checkpoint-rollback-yang-kompatibel)

Uji SQL tanpa kompilasi di PostgreSQL 17 disposable lulus untuk migrasi v1, status Google yang belum terbukti, invalidasi undangan ambigu dengan reset biasa tetap ada, serta pembatalan flow Organizer tanpa menghapus sesi Team.

### Hasil Core dan desktop-session pascareview

Penguji Codex pada 5 Desember 2026 UTC, Windows 11 Pro, Rust 1.100.0, Node 26.13.1 dan PostgreSQL 17.12. Basis `7346bf89c522d8b80e881e3e5e449cb65e65f875`. Build terfokus memakai satu job Cargo, cache yang sudah ada, dan `KEMXTRI_BUILD_REVISION=f0106-postreview-7346bf8`. Salinan beku berada di `target/f01-06-evidence/postreview-59267601` pada worktree.

| Biner beku | SHA-256 |
| --- | --- |
| Core API | `193fa064e5ff87e120ac032ab0cefaf39b7ab50f74b1a66d9b199b9aa1e8da39` |
| Unit Core | `679dd74141cfe89680b47a9f3cafab7d9cba9210edd40cdf63d765f78a3596b9` |
| Fixture PostgreSQL | `bbe7c45b496fddf841f86d74555de4e0a34016c6f95bcf973fac9c4f64c3e24c` |
| Unit desktop-session | `c47c31b501f004fef66ab681bb8a869c15be952c5c09fdbe8a132095d56846f9` |

- `cargo check --locked --offline -j 1 -p kemxtri-core-api -p kemxtri-desktop-session --tests` dan `cargo build --locked --offline -j 1 -p kemxtri-core-api --bin kemxtri-core-api` lulus. Target unit Core, fixture `f01_06_oidc`, serta test desktop-session selesai dikompilasi dengan `--no-run` sebelum slot dilepas.
- Executable unit Core lulus 5/5 untuk batas sesi, scope aplikasi, kepemilikan akun, dan provenance Google. Unit desktop-session lulus 1/1 untuk parser callback PKCE loopback. Lalu executable `f01_06_oidc --ignored --no-capture` lulus 1/1 dalam 0,57 detik pada PostgreSQL disposable, termasuk migrasi v1/v2, Google ambigu, undangan v1, preservasi ID/riwayat, pemulihan dan batas sesi kelima profil.
- `node tests/contract/f01-06-oidc.mjs <core-beku>` lulus pada database pilot dan transisi terpisah, termasuk cutover dan restart kembali ke transisi. Smoke memeriksa hostname cookie lintas port, guard Owner terakhir, aktivasi staf tanpa sesi Organizer, logout saat callback tertunda, retry URL end-session, pencabutan, dan bearer pengguna yang belum tertaut sesudah transisi dipulihkan. Rerun pada dua database kosong dengan skenario SSE juga lulus. Stream yang dicabut berhenti sebelum mengirim topik ketika mutasi dilakukan melalui sesi lain.

Kelima database, container, dan jaringan uji dibersihkan. Build ini memverifikasi Core dan library desktop. Bukti paket/UI Windows dan image staging yang tercatat sebelumnya tetap merujuk ke build terdahulu. Tenant O-05, bukti staging pascareview, dan review akhir acceptance masih terbuka.

### Review akhir ronde 1 dan tindak lanjutnya

Review defensif independen (Claude Opus, effort tinggi) pada 5 Desember 2026 UTC memeriksa tree kandidat `41fc23010d2a10b52e9dbd4bf548dae469b14f43` di atas basis `7346bf89c522d8b80e881e3e5e449cb65e65f875` dan menyetujuinya tanpa blocker. Sesudah penyelarasan dengan master `8715a0a066ab0378afa251499fd1d8236c15e76d` (F01-08), catatan non-blocking ditindaklanjuti di sumber:

- Penolakan penautan dan benturan email tercatat di audit. Halaman login mengarahkan pengguna lama ke aktivasi lebih dulu dan ke kode pemulihan bila gagal. Operator dapat melepas identitas dari akun baru yang terlanjur dibuat.
- Logout membatalkan flow tertunda dan mencabut sesi hasil callback yang berimpit dalam dua pernyataan terpisah.
- `OIDC_ALLOW_LEGACY_SESSIONS` selain `true` atau kosong menggagalkan validasi konfigurasi.
- Rute bukti retirement/penghapusan Studio dari F01-08 mensyaratkan sesi Studio. Rute operasi Owner mensyaratkan sesi Console. Sesi legacy tetap diterima selama mode transisi.
- Sisa: callback web Organizer selalu menuju `/account` dan belum meneruskan tujuan `next`.

Hasil build dan uji pada kandidat gabungan dicatat terpisah. Bukti di atas tetap merujuk ke snapshot yang diuji saat itu.

## Kandidat gabungan sesudah F01-08

Penguji Claude pada 5 Desember 2026 UTC, Windows 11 Pro 10.0.26300, Rust 1.100.0, Node 26.13.1, PostgreSQL 17.12 portabel, Docker Engine 29.9.3. Basis master `8715a0a066ab0378afa251499fd1d8236c15e76d`. Core, Worker dan binary uji dibangun pada `56e8824` (tree `ec237edb27756cd8c524c6c939a2c20d3d261564`). Desktop, web dan image dibangun pada `4bf3ef9` (tree `895e1d25e4d82f3735252f48e1a9fc73ed768a7d`). Sumber `services`, `crates`, `apps`, `packages` dan Cargo identik di antara keduanya dan sampai `2f72841`; selisihnya hanya uji dan `deploy/idp`. Semua build memakai satu job Cargo. Semua data sintetis pada database, container dan profil baru.

| Artefak | SHA-256 |
| --- | --- |
| Core API | `9b18390dad277bed582797eb7e926e91dff098820858557211cd883039c1001f` |
| Core Worker | `484648c536f84770d3e295d2fa2bc3044500b6535e111e3a636ac151611da9aa` |
| Unit Core | `62ded97f35fd2c0f03e61018105d5e9b4ea9beac651e10ce2d8bc16cdfa14ea5` |
| Fixture `f01_06_oidc` | `a6afa6d595f8501c27e9d2c483ed26be5767e365d1bb527f5cb761f1b0a52ade` |
| Pembanding `f01_03_hub_data` | `5abfefc42ea9a458090daeee14306043fb8adfa6dbf6d08fc360ce6f11c89496` |
| Unit Studio | `10278f4eeb510538fffc70469db6fdd539ad5453ff7d2cc1e639689fff768765` |
| Console release | `02df3b1cab256db3db17131bb9cdce3d801998795cba7dc99b55a5b68f91d35d` |
| Studio release | `b4849876e222bb921d4a2a584aa6d2a8d13bdbbca7def2b250d668c59c8275cc` |
| Web Auth, `index.html` | `9905cade5f7123358dff72d67f95cd820ad3958d4c777e22695603db75762664` |
| Web Main, `index.html` | `840332d0070941a5374d78f6c73985a0a3ecca732ad41e1fe162bb34d87b5e2f` |
| Web Organizer, `index.html` | `f58817df59f4b52d3592dc3975d57959f7f70bf5559d8758089ed41160fad62b` |
| Web Team, `index.html` | `c180f5c7b80415379b2b42d3217ebd36c6fbcc6d27d8c5db9b66b851d8d697e8` |

### Rust, smoke dan pembanding F01-08

- `cargo check`, `cargo build` dan `cargo test` untuk Core, Worker dan desktop-session selesai dengan exit 0. Unit Core 5/5, unit desktop-session 1/1, `cargo test -p kemxtri-studio --lib` 27/27 dan `f01_06_oidc --ignored` 1/1.
- Smoke `f01-06-oidc.mjs` lulus pada mode pilot dan transisi. Sejak F01-08, tautan undangan lokal masuk ke folder tangkapan email dan notifikasi perubahan lewat outbox, sehingga smoke membaca berkas tersebut dan menjalankan Worker di samping Core.
- [Uji adapter](../../../tests/contract/f01-06-adapter.mjs) lulus 5/5.
- F01-08: oracle `f01-08-policy.test.cjs` 8/8, `f01-08-release.sh` lulus, dan `f01-08-runtime.mjs` selesai dengan exit 0 beserta pembanding F01-03 4/4, F01-04 5/5 dan harness Studio. Rehearsal cutover Studio (`F01_08_LEGACY_API`) tidak dijalankan karena binary lama tidak tersedia. Fixture PGlite tidak dijalankan ulang.

### UI Windows

`f01-06-desktop.cjs` lulus untuk Console dan Studio release di atas dengan Playwright Core 1.65.2 dan IdP sintetis: sign-in PKCE lewat browser sistem, kredensial bertahan sesudah reload dan terikat origin, scope RPC per aplikasi, logout dari menu, kredensial Windows terhapus dan bearer lama mendapat 401.

### Image staging

Image dibangun dari [web.Dockerfile](../../../infra/docker/web.Dockerfile) atas `git archive` dari `4bf3ef9`, dengan satu tambahan di salinan scratch: `ENV CARGO_BUILD_JOBS=1`. Rincian ada di [STAGING.md](STAGING.md#hasil-kandidat-gabungan-f0106-merged-4bf3ef9).

### Zitadel v4.21.0 lokal

[flows.mjs](../../../infra/deployment/idp/lab/flows.mjs) menjalankan Core dan Worker kandidat terhadap instans Docker loopback baru dan menggerakkan Login UI asli dengan Edge headless. Delapan alur lulus:

1. Login lewat provider menerbitkan sesi aplikasi Main saja.
2. Logout mengakhiri sesi Core seketika, lalu sesudah konfirmasi akun sesi provider, dan login berikutnya meminta kredensial lagi.
3. Alamat yang belum terverifikasi wajib mengonfirmasi kode dari email.
4. Reset password lewat email selesai di provider.
5. Adapter membaca Events API dan mencabut sesi Core orang tersebut. Sesi orang lain tetap hidup.
6. Sandi lama ditolak dan pembacaan ulang event tidak mencabut sesi baru.
7. Staf lama menautkan akun dengan bukti sandi, lalu Console dan Studio masuk lewat PKCE dengan listener loopback nyata. `list_users` 200 untuk Console dan 403 untuk Studio.
8. Menonaktifkan pengguna provider mencabut kedua bearer desktop.

Temuan yang diperbaiki: tanpa `EMAIL_VERIFICATION=true` pada Login UI, alamat belum terverifikasi diteruskan ke Core dan ditolak tanpa jalan verifikasi. Perilaku yang dicatat: logout Core tidak mengirim `id_token_hint`, sehingga provider meminta pengguna memilih akun yang diakhiri. Issuer lab harus `http://127.0.0.1` karena Core hanya menerima HTTP lokal pada alamat itu.

Adapter juga dijalankan sebagai container dari Compose dengan override loopback: sehat, tanpa capability, kursor tersimpan. Satu polling pertama gagal 502 saat provider baru menyala lalu pulih. [backup.sh](../../../infra/deployment/idp/backup.sh) menghasilkan arsip `age` (lewat container pengganti karena `age` tidak terpasang di host) dan [restore-check.sh](../../../infra/deployment/idp/restore-check.sh) memulihkannya ke proyek terisolasi dalam 23 detik. Pada salinan itu, pembuatan sesi akun sintetis menjawab 201 dan sandi salah 400. Lab memakai sekitar 560 MiB di VM Docker. Semua container, volume dan image buatan sendiri dihapus.

## Kandidat sesudah review ronde 2

Penguji Claude pada 6 Desember 2026 WIB di lingkungan yang sama. Kandidat `8a3404d` (tree `dff31563995f4356226aeb1698bced241194ac25`), basis master `8715a0a`. Review ronde 2 atas `ec11855` meminta perubahan. Bagian ini menggantikan bagian gabungan di atas untuk Core, Console, Studio dan image.

| Temuan | Perbaikan |
| --- | --- |
| Blocking: nomor urut event berulang sesudah database IdP dipulihkan, sehingga pencabutan baru dianggap duplikat | `eventId` adapter memuat waktu event |
| Lebih dari 200 event pada satu waktu menghentikan adapter | Halaman 1000, batas API. Di atas itu adapter berhenti dengan waktunya dan [langkah manual](../../runbooks/IDENTITY-PROVIDER.md) |
| Console dan Studio menganggap login password saat opsi login tidak terbaca | Mode dibaca ulang saat sesi berakhir dan sebelum setiap login. Password tidak dikirim bila mode tidak diketahui |
| Akun yang sudah tertaut tidak dapat dipulihkan | Perintah operator [`unlink-oidc-identity`](../../../services/core/api/README.md#upgrading-to-accounts-v2-oidc): ID dan data tetap, sesi, identitas, password, subject Google dan tautan dihapus, penautan berikutnya hanya lewat kode pemulihan |
| Runbook restore dan sinyal pemantauan keliru | [Pemulihan provider](../../runbooks/IDENTITY-PROVIDER.md#recovering-the-running-provider) ditulis ulang |
| Adapter tanpa capability tidak dapat membaca secret mode 600 milik user lain | File secret adapter mode 644 dalam folder mode 700. Pada container Linux, root tanpa capability mendapat `EACCES` untuk mode 600 milik UID 1000 dan dapat membaca mode 644 |

Dua temuan di luar review: perintah operator identitas yang ditolak keluar lewat panic tanpa pesan saat migrasi tidak dikelola (pada binary sebelum perbaikan 13 dan 18 dari 20 percobaan, sesudahnya 0 dari 80), dan `deploy/idp/.env.example` diabaikan `.gitignore` sehingga belum pernah ter-commit.

| Artefak | SHA-256 |
| --- | --- |
| Core API | `49cd4f642879cf43e8dca84f3bb1232ab909ec2278cdac81bea590024077bde3` |
| Core Worker | `25aaca88caa785a57bc7eab6487194e2ffedf4f5c7b8a83149aad3c11a205af7` |
| Unit Core | `7a792ca8739a5f7697981e30c9aa99b44ee7f12582a1967303d1436545ce8fc5` |
| Fixture `f01_06_oidc` | `1e45fc812c997168bfdd9c8f3d0b2ce3f3086020a90791d8f8fa350ee71703f4` |
| Pembanding `f01_03_hub_data` | `f91ae29b7ebac770663f9b9c3b6148ed0d77bf73c81ee2d665eddcfa59e10a24` |
| Console release | `25cabe327c67fef97359925618b058d6ec77d5b383912811d7f2519d07ea47eb` |
| Studio release | `184b451d3eb3ecf5aa3b2be452cc9b0b37012cb54290e09bb9cfcb179c2afc75` |

- `cargo build` dan `cargo test` Core, Worker dan desktop-session exit 0. Unit Core 5/5 dan `f01_06_oidc --ignored` 1/1, termasuk alur unlink lalu pemulihan. Unit Studio dipakai ulang dari `56e8824` karena sumber Rust Studio dan `crates` tidak berubah.
- Smoke `f01-06-oidc.mjs` lulus pada mode pilot dan transisi, kini termasuk perintah operator yang ditolak dan unlink yang mengakhiri sesi. Pemeriksaan penolakan gagal pada binary sebelum perbaikan.
- [Uji adapter](../../../tests/contract/f01-06-adapter.mjs) lulus 8/8.
- `f01-08-runtime.mjs` exit 0 dengan 59 baris PASS, termasuk pembanding F01-03 4/4, F01-04 5/5 dan harness Studio. Oracle policy dan release F01-08 tidak diulang karena berkas yang diujinya tidak berubah. Rehearsal cutover Studio lama dan fixture PGlite tetap tidak dijalankan.
- `f01-06-desktop.cjs` lulus untuk Console dan Studio release di atas, dengan satu kasus baru: kredensial tersimpan yang ditolak ketika pembacaan opsi pertama gagal tetap berakhir pada login browser tanpa mengirim password. Kasus itu gagal pada Console `4bf3ef9`.
- Image staging dan upgrade: [STAGING.md](STAGING.md#hasil-kandidat-f0106-r2fix-8a3404d).
- Delapan alur [flows.mjs](../../../infra/deployment/idp/lab/flows.mjs) pada Zitadel v4.21.0 lokal lulus ulang dengan Core di atas dan adapter baru, pada instans dan database baru.

### Latihan pemulihan provider

Dijalankan pada 6 Desember 2026 WIB pada Zitadel v4.21.0 loopback dengan akun sintetis. Blok shell diambil dari [runbook](../../runbooks/IDENTITY-PROVIDER.md#recovering-the-running-provider). Yang diganti hanya nama proyek, berkas, isian dan helper Core. Sesudah backup, satu pengguna dikunci (pencabutan sampai di Core) dan satu pengguna baru mendaftar.

1. `restore-check.sh` lulus atas arsip yang akan dipulihkan.
2. Daftar pada langkah 3 hanya menyebut pengguna yang dikunci, dan tidak ada sesi Core yang tersisa.
3. Volume rusak disalin, volume asli dihapus, lalu dump dipulihkan ke volume baru. Penguncian dan pendaftaran sesudah dump hilang.
4. Penguncian diulang. Nomor urut event sama (4) sebelum dan sesudah restore, jadi temuan blocking ronde 2 terjadi pada provider nyata. Adapter baru menghasilkan ID event berbeda dan Core mencatat pencabutan baru. Pengguna tanpa event dapat masuk lagi.
5. Pendaftaran ulang alamat yang sama ditolak. `unlink-oidc-identity` lalu `issue-oidc-recovery` memindahkan akun dengan ID yang sama ke pengguna provider baru.
6. Perintah kursor untuk adapter yang macet memindahkan kursor adapter dari Compose, dan adapter kembali sehat.

Batas: Core dan `psql` di host menggantikan kontainer `kemxtri-prod`, sehingga `service`, `docker stop` dan `docker start` tidak dijalankan. Penguncian pada langkah 5 runbook dilakukan lewat API, bukan konsol. Pengiriman pencabutan pada langkah 6 memakai adapter di host, dan `age` berjalan dari container pengganti. Dua percobaan sebelumnya berhenti karena kesalahan skrip latihan (pemeriksaan nama volume dan konversi path Git Bash). Perintah runbook tidak berubah, dan hasil di atas berasal dari satu jalan penuh. Kontainer lab memakai sekitar 375 MiB. Semua container, volume, network dan image buatan sendiri dihapus.

## Kandidat sesudah review ronde 3

Penguji Claude pada 6 Desember 2026 WIB di lingkungan yang sama. Kandidat `7af378d` (tree `b5266c26bf6b19f9ce9eddc6914c8311c00bab33`), basis master `8715a0a`. Review ronde 3 atas `c1d5acc` menyetujui tanpa temuan blocking dan memberi lima temuan non-blocking. Bagian ini menggantikan bagian ronde 2 untuk Core dan image. Console dan Studio tidak dibangun ulang karena sumber `apps`, `packages` dan `crates` tidak berubah sejak `8a3404d`.

| Temuan | Perbaikan |
| --- | --- |
| Arsip backup bernama waktu sesudah dump, sehingga pengguna yang dikunci selagi backup berjalan tidak masuk daftar pemulihan | [backup.sh](../../../infra/deployment/idp/backup.sh) mengambil waktu sebelum dump. Diuji dengan `docker` dan `age` pengganti yang memperlambat dump: nama arsip lebih lambat 3 detik dari awal dump pada skrip lama, dan tidak lebih lambat pada skrip baru. Tidak dijalankan pada provider lab |
| `release-oidc-identity` dapat menonaktifkan akun lama yang di-unlink lalu dipulihkan, karena akun itu tanpa password dan subject Google | Akun yang pernah di-unlink ditolak. Fixture gagal pada kode lama |
| `unlink-oidc-identity` menolak akun nonaktif, sehingga mengaktifkannya kembali mengembalikan akses identitas lama | Berlaku untuk akun nonaktif dan membiarkannya nonaktif. Fixture gagal pada kode lama. [README API](../../../services/core/api/README.md#upgrading-to-accounts-v2-oidc) kini menyebut bahwa akun internal juga dapat tertaut lewat undangan Owner |
| Mode transisi tidak menawarkan login password pada klien baru | Perilaku tidak diubah. [Dokumen rollback](STAGING.md#checkpoint-rollback-yang-kompatibel) kini menyatakannya. Diputuskan pengguna, 6 Desember 2026, opsi B: [keputusan](#keputusan-login-transisi) |
| Rancangan masih menyebut `eventId` tanpa waktu event | [SELF-HOSTED-IDP.md](SELF-HOSTED-IDP.md#event-pencabutan) diperbaiki |
| Callback web yang kedaluwarsa atau berulang berakhir sebagai JSON 401 | Kembali ke halaman masuk dengan `oidcError=expired`, tanpa cookie sesi. Cookie flow tetap, agar logout masih menemukan flow yang berjalan. Masa berlaku flow tetap 5 menit. Smoke dan probe staging kini mengharapkan 303. Smoke gagal pada Core `8a3404d` (401 bukan 303) |

| Artefak | SHA-256 |
| --- | --- |
| Core API | `52b9c068868c19ed2f8534f7f964162af1a9c93e0f0cfbc8de67070e1dd503ee` |
| Core Worker | `f161c096ae3882eef126d0e2c3eddca58568310f56d141fbab04ebc9b9bc34b5` |
| Unit Core | `6ec57fb517cf0d0595786312cdbe165afa5a614f0af14386de9fa1b3f2f373bf` |
| Fixture `f01_06_oidc` | `4b685abf7fa66dbd9e487a159fc65c3c3b830d6ba6bc68785263f0589c1ccad1` |
| Pembanding `f01_03_hub_data` | `2c0ddb509558415ca9d5a27c3a4927902fb4b3e4bfc992af05d30fd130ccf712` |
| Console dan Studio release | tidak berubah, lihat tabel ronde 2 |

- `cargo build` dan `cargo test` Core, Worker dan desktop-session exit 0. Unit Core 5/5 dan `f01_06_oidc --ignored` 1/1.
- Smoke `f01-06-oidc.mjs` lulus pada mode pilot dan transisi. [Uji adapter](../../../tests/contract/f01-06-adapter.mjs) lulus 8/8.
- `f01-08-runtime.mjs` exit 0 dengan 59 baris PASS. Rehearsal cutover Studio lama dan fixture PGlite tetap tidak dijalankan.
- `f01-06-desktop.cjs` lulus untuk Console dan Studio release ronde 2 terhadap Core baru.
- Image staging, probe dan upgrade: [STAGING.md](STAGING.md#hasil-kandidat-f0106-r3fix-7af378d).
- Zitadel lokal tidak diulang untuk kandidat ini. Perubahan Core hanya menyentuh jalur callback yang kedaluwarsa dan perintah operator, dan delapan alur serta latihan pemulihan dijalankan pada Core ronde 2.

## Keputusan login transisi

Diputuskan pengguna pada 6 Desember 2026, opsi B. Web, Console dan Studio versi ini hanya masuk lewat provider, tanpa form password lama. Tidak ada perubahan kode. `OIDC_ALLOW_LEGACY_SESSIONS=true` tetap hanya membuka login password dan Google lama untuk klien lama dan API.

Konsekuensi untuk runbook cutover dan rollback:

- Bila provider bermasalah sesudah klien baru terpasang, pengguna klien baru tidak dapat masuk. Pulihkan provider, atau pasang kembali klien versi lama (web lama bersama Core, Console dan Studio lama) dan nyalakan mode transisi. Mengubah mode transisi saja tidak menolong klien baru.
- Pulihkan provider lebih dulu bila mungkin: [pemulihan provider](../../runbooks/IDENTITY-PROVIDER.md#recovering-the-running-provider) dan [pemantauan](SELF-HOSTED-IDP.md#pemantauan) memberi peringatan dini.
- Pasang ulang klien lama hanya setelah memeriksa [checkpoint rollback](STAGING.md#checkpoint-rollback-yang-kompatibel). Akun yang sudah tertaut tetap memakai provider, dan pengguna yang belum tertaut dapat masuk dengan klien lama.
- Jangan menambah form password pada klien baru tanpa keputusan baru dari pengguna.

## Yang masih terbuka

- **Gerbang [G-VPS](../../business/TASKS.md#g-vps).** Atas keputusan pengguna pada 6 Desember 2026, F01-06 dicentang untuk cakupan kode dan bukti lokal, dan acceptance pada instans VPS nyata dipindah ke gerbang G-VPS. G-VPS wajib lulus sebelum cutover atau pilot dan sebelum deploy produksi apa pun. [Daftar bukti](SELF-HOSTED-IDP.md#bukti-penerimaan-pada-instans-nyata). Instans lokal tidak membuktikan TLS publik, SMTP nyata, Google, passkey, atau pemulihan pada server, termasuk `docker stop` dan `docker start` Core pada container produksi (langkah 2 dan 6 runbook pemulihan provider). Dependensi F01-07 dan tugas lain tidak berubah.
- Catatan review ronde 4 (disetujui, semuanya non-blocking) dibawa ke tugas lanjutan:
  - Callback web Organizer selalu menuju `/account` dan belum meneruskan tujuan `next`: dikerjakan di [F02-01](../../business/TASKS.md#f02-01).
  - Setelah `unlink-oidc-identity` pada akun nonaktif, pesan CLI menyuruh menerbitkan kode pemulihan, padahal `issue-oidc-recovery` menolak akun nonaktif. Aktifkan akun lebih dulu. Pesan di `services/core/api/src/main.rs` diperbaiki pada build Core berikutnya, bersama perubahan Core lain yang memaksa build ulang.
  - Pengguna yang sudah masuk dan membuka ulang URL callback lama melihat peringatan gagal masuk di `packages/session/src/web-account.tsx` selagi sesinya valid. Hanya tampilan. Dikerjakan di tugas web yang berikutnya menyentuh alur masuk web ([F02-01](../../business/TASKS.md#f02-01)).
  - Alur desktop yang kedaluwarsa tidak memberi tahu aplikasi, karena tidak ada baris flow untuk dibaca. Aplikasi menunggu batas waktunya sendiri. Sama seperti sebelumnya. Perhatikan saat acceptance G-VPS.
