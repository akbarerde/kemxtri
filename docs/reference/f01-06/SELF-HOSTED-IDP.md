# F01-06 · IdP self-hosted di Hostinger VPS

Keputusan pengguna, 5 Desember 2026: O-05 memakai IdP yang di-host sendiri pada Hostinger VPS KVM 2 dengan data di Indonesia. Zitadel Cloud tidak dipilih. Perbandingan paket terkelola di [README](README.md#pilihan-o-05) menjadi catatan persiapan terdahulu. Dokumen ini adalah rancangan. Belum ada VPS, DNS, instans server, atau deploy yang dibuat.

**Acceptance di VPS nyata dipindah ke gerbang [G-VPS](../../business/TASKS.md#g-vps).** Pada 6 Desember 2026 pengguna menyatakan VPS belum dibeli dan persetujuan biaya (O-15) ditunda. Pekerjaan lokal memakai Zitadel di Docker pada komputer pengembang dengan data sintetis, dan atas keputusan pengguna F01-06 dicentang untuk cakupan kode dan bukti lokal. [Bukti pada instans VPS nyata](#bukti-penerimaan-pada-instans-nyata) wajib lulus di G-VPS sebelum cutover atau pilot dan sebelum deploy produksi apa pun. Berkas deployment dan runbook berada di [deploy/idp](../../runbooks/IDENTITY-PROVIDER.md).

## Verifikasi lokasi Hostinger

Diperiksa 5 Desember 2026 pada halaman resmi.

| Pertanyaan | Hasil |
| --- | --- |
| Indonesia ditawarkan untuk VPS | Ya. Artikel dukungan, terakhir diubah 4 Desember 2026, mencantumkan "Asia: India, Indonesia, and Malaysia" untuk paket VPS. [Lokasi server](https://www.hostinger.com/support/1583267-where-are-hostinger-servers-located/) |
| KVM 2 tersedia di Indonesia | Halaman VPS Indonesia mencantumkan KVM 2: 2 vCPU, 8 GB RAM, NVMe 100 GB, bandwidth 8 TB. [VPS Indonesia](https://www.hostinger.com/vps/servers/indonesia) |
| Harga yang tampil (promosi) | Rp151.900 per bulan untuk 24 bulan (Rp3.645.600 dibayar di muka), perpanjangan Rp232.900 per bulan. Dalam USD: US$8,79, perpanjangan US$14,99. Pengeluaran mengikuti O-15. [Harga ID](https://www.hostinger.com/id/vps-hosting) |
| Kota pusat data | Tidak disebut untuk pusat data Indonesia. |
| Kepastian saat pembelian | Ketersediaan dapat berubah tanpa pemberitahuan. Daftar final ialah yang tampil di dashboard saat setup atau pemindahan server. |
| Lokasi backup mingguan Hostinger | **Tidak disebut untuk VPS.** Artikel yang sama hanya menyatakan backup hosting web dapat disimpan di negara lain. |

Dua hal belum dapat dipastikan dari sumber publik: apakah akun pengguna dapat memilih Indonesia untuk KVM 2 saat setup, dan di negara mana backup mingguan serta snapshot VPS disimpan. Bila dashboard tidak menawarkan Indonesia, pekerjaan berhenti dan keputusan lokasi kembali ke pengguna. Bila Hostinger tidak menyatakan backup tetap di Indonesia, pengguna memutuskan apakah backup platform itu dapat diterima. Halaman resmi juga berbeda soal pemindahan lokasi: artikel dukungan menyatakan lokasi VPS tetap setelah setup, halaman Indonesia menyatakan dapat diubah dari dashboard. Instal ulang di pusat data lain menghapus data, backup dan snapshot.

## Pilihan perangkat lunak: Zitadel self-hosted

Usul: **Zitadel v4.21.0** (rilis 1 Desember 2026) dengan image resmi tanpa modifikasi, versi dipatok.

| Kriteria | Zitadel v4 | Keycloak |
| --- | --- | --- |
| Lisensi | Server AGPL-3.0-only, `apps/login` MIT, `proto/` Apache 2.0. Mengubah server lalu menyediakannya lewat jaringan mewajibkan sumber perubahan dibuka. [Lisensi](https://github.com/zitadel/zitadel/blob/main/LICENSING.md) | Apache 2.0. [Lisensi](https://github.com/keycloak/keycloak/blob/main/README.md) |
| Memori | Sekitar 512 MB untuk server. Quickstart Compose meminta mesin minimal 2 GB. Angka untuk Login V2 tidak dipublikasikan. [Kebutuhan](https://zitadel.com/docs/self-hosting/manage/production) | Dasar sekitar 1.250 MB per pod menurut panduan sizing. [Sizing](https://github.com/keycloak/keycloak/blob/main/docs/guides/high-availability/partials/concepts/perf_recommendations.adoc) |
| Event untuk pencabutan | Webhook bertanda tangan (Actions V2) dan API pencarian event. | Memerlukan SPI event listener Java buatan sendiri. |
| Kesesuaian dengan persiapan | Alur Hosted Login, penautan dan klaim sudah dipetakan di persiapan F01-06. | Konfigurasi dan adapter baru. |

Authentik, Ory dan lainnya tidak diperiksa mendalam. Zitadel mendukung PostgreSQL 14 sampai 18 dan memerlukan HTTP/2 di proxy. Passkey tersedia untuk F01-07, dengan dua hal yang harus dibuktikan pada instans nyata:

- Pada v4.21.0 klaim `amr` untuk passkey bernilai `["user","mfa"]` tanpa memeriksa bendera verifikasi pengguna. Paket WebAuthn memperlakukan nilai yang tidak ditentukan sebagai `discouraged`. F01-07 harus membuktikan bahwa PIN atau biometrik benar-benar diwajibkan sebelum memakai `amr`. [amr.go](https://github.com/zitadel/zitadel/blob/v4.21.0/internal/api/oidc/amr.go) · [converter.go](https://github.com/zitadel/zitadel/blob/v4.21.0/internal/webauthn/converter.go)
- Login Google atau password biasa tidak boleh terhitung sebagai MFA.

## Konfigurasi integrasi Core

`<id>` ialah domain IdP. `<main>`, `<organizer>` dan `<team>` ialah domain aplikasi yang sudah ada di `.env` produksi.

| Item | Nilai rancangan |
| --- | --- |
| `OIDC_ISSUER` | `https://<id>` |
| `OIDC_END_SESSION_URL` | `https://<id>/oidc/v1/end_session` |
| Klien web (`OIDC_WEB_CLIENT_ID` dan secret) | Aplikasi tipe Web, callback `https://<main>/api/auth/oidc/callback`, `https://<organizer>/api/auth/oidc/callback`, `https://<team>/api/auth/oidc/callback`. Post-logout `https://<main>/`, `https://<organizer>/`, `https://<team>/`. |
| Klien Console dan Studio | Dua aplikasi tipe User Agent (publik, tanpa secret, PKCE). Core yang menukar code, sehingga callback keduanya `https://<organizer>/api/auth/oidc/callback` dan post-logout `https://<organizer>/`. Loopback Windows hanya antara Core dan aplikasi desktop. |
| `OIDC_TRUSTED_AUDIENCES` | ID project serta ketiga ID klien. Zitadel memasukkan seluruh klien dalam satu project dan ID project ke `aud`. Core tetap mewajibkan `azp` sama dengan klien alur. [Contoh token](https://zitadel.com/docs/guides/integrate/token-exchange) |
| Subject | ID pengguna Zitadel, sama untuk ketiga klien dalam satu instans. Buktikan pada instans. |
| Kebijakan login | Verifikasi email wajib (`EMAIL_VERIFICATION=true` pada Login UI), email dan password, registrasi untuk pengguna baru, passkey diizinkan. |
| Google | IdP Google dengan pembuatan akun diizinkan dan **penautan otomatis berdasarkan email atau username dimatikan**. Redirect `https://<id>/idps/callback`. [Google](https://zitadel.com/docs/guides/integrate/identity-providers/google) |
| Domain IdP | Tetapkan sebelum pendaftaran passkey. RP ID passkey mengikuti domain. Mengubah domain memerlukan setup ulang. |
| Telemetri | `ZITADEL_SERVICEPING_ENABLED=false`. [Service Ping](https://zitadel.com/docs/self-hosting/manage/service_ping) |

Core mengirim `prompt=login` dan `max_age=0` lalu menolak `auth_time` yang tidak segar. Pada instans lokal v4.21.0 token diterima dengan `auth_time` segar dan `aud` tepercaya ([hasil lokal](README.md#zitadel-v4210-lokal)). Buktikan lagi pada instans nyata, termasuk saat sesi provider lama masih hidup.

## Event pencabutan

Pada v4.21.0, eksekusi webhook yang gagal dibatalkan tanpa percobaan ulang dan event yang berumur lebih dari 5 menit dibuang. [worker.go](https://github.com/zitadel/zitadel/blob/v4.21.0/internal/execution/worker.go) · [defaults.yaml](https://github.com/zitadel/zitadel/blob/v4.21.0/cmd/defaults.yaml) Webhook saja tidak cukup untuk jaminan pencabutan.

[Adapter](../../../infra/deployment/idp/revocation-adapter.mjs) membaca `POST /admin/v1/events/_search` setiap 5 detik melalui alamat HTTPS publik, memakai service user dengan peran baca `IAM_OWNER_VIEWER`. Kursor waktu dibaca ulang dengan tumpang tindih satu menit dan hanya maju sesudah Core menerima seluruh event lewat `POST /api/auth/oidc/revoke`. `eventId` dibentuk dari ID agregat, jenis, sequence dan waktu event, sehingga pembacaan ulang aman karena Core idempoten. Waktu event diperlukan karena sequence berulang sesudah database provider dipulihkan. Berkas kursor yang rusak atau respons yang tidak dikenali menghentikan pengiriman. [Uji kontrak adapter](../../../tests/contract/f01-06-adapter.mjs) memakai pengganti loopback. Bentuk respons API event dicocokkan dengan [proto v4.21.0](https://github.com/zitadel/zitadel/blob/v4.21.0/proto/zitadel/admin.proto) dan terbukti pada instans lokal v4.21.0 untuk ganti password serta penonaktifan. Instans nyata masih harus membuktikannya.

Konsekuensi yang diterima: pencabutan tertunda paling lama satu interval, dan login yang terjadi beberapa detik sesudah reset dapat dicabut sekali lagi.

| Jenis event yang mencabut | Alasan |
| --- | --- |
| `user.human.password.changed` | Reset atau ganti password. |
| `user.deactivated`, `user.locked`, `user.removed` | Akses akun dihentikan. |
| `user.human.externalidp.removed`, `user.human.externalidp.cascade.removed` | Tautan Google dilepas. |
| `user.human.passwordless.token.removed` | Passkey dicabut, termasuk saat pemulihan F01-07. Nama event faktor U2F perlu diperiksa bersama F01-07. |

`session.terminated` dan `user.human.signed.out` **tidak** dipetakan. Logout satu aplikasi memanggil end-session sehingga memetakannya akan memutus sesi aplikasi lain dan melanggar isolasi per aplikasi. Untuk mencabut seluruh sesi satu orang secara manual, nonaktifkan lalu aktifkan kembali pengguna di IdP sehingga event pencabutan terbit. [Event API](https://zitadel.com/docs/guides/integrate/zitadel-apis/event-api)

## Kecukupan KVM 2

[Compose produksi](../../../infra/deployment/prod/compose.yaml) menjalankan Caddy, Core API (`web`, juga menyajikan Main dan Organizer), Worker dan PostgreSQL. Modul ERP dan bekas hub berada di dalam Core. Auth dan Team disajikan statis oleh Caddy. Batas memori berikut ialah usulan awal, belum diukur.

| Layanan | Batas usulan |
| --- | --- |
| Sistem operasi dan Docker | 800 MB |
| PostgreSQL KEMXTRI | 1.536 MB |
| Core API | 768 MB |
| Worker | 512 MB |
| Caddy | 128 MB |
| Zitadel server | 1.024 MB |
| Zitadel Login V2 | 512 MB |
| PostgreSQL IdP | 768 MB |
| Adapter pencabutan dan pemantau | 384 MB |
| **Total** | **6.432 MB dari 8.192 MB**, sisa sekitar 1,7 GB, ditambah swap 4 GB |

Kesimpulan: muat untuk pilot dengan batas memori, dengan tiga risiko yang harus diukur pada instans:

1. **CPU saat hashing password.** Zitadel menyarankan 4 core untuk lonjakan hashing, KVM 2 memiliki 2. Ukur waktu login serentak dan setel biaya hasher bila perlu. Uji beban pilot tetap mengikuti F06.
2. **Build rilis di VPS.** `pnpm prod:deploy` membangun image Rust di host. Pada 2 vCPU, build berbagi CPU dan memori dengan login. Batasi satu job dan ukur. Bila login terganggu atau memori habis, bangun image di luar VPS lalu muat ke host.
3. **Disk 100 GB.** Image, cache build, dua database, berkas Studio dan 14 set backup berbagi disk. Peringatan pada 75% dan 85%.

Satu VPS tidak memiliki cadangan aktif. Gangguan host menghentikan login dan aplikasi sekaligus. KVM 4 menjadi pilihan bila pengukuran gagal, dengan keputusan pengguna dan O-15.

## TLS dan jaringan

Caddy yang sudah ada menambah host `<id>` dengan sertifikat ACME otomatis. `/ui/v2/login/*` diteruskan ke Login V2 port 3000 dan sisanya ke server lewat `h2c://` port 8080. [Contoh Caddy](https://zitadel.com/docs/self-hosting/manage/reverseproxy/caddy) Hanya 22, 80 dan 443 yang terbuka. Server IdP, Login, kedua PostgreSQL dan adapter tidak memiliki port publik. PostgreSQL IdP memakai kontainer, volume, jaringan dan sandi terpisah dari PostgreSQL KEMXTRI. `ExternalDomain`, `ExternalPort` dan `ExternalSecure` harus persis sama dengan alamat publik.

## Backup dan pemulihan database IdP

- Setiap malam [backup.sh](../../../infra/deployment/idp/backup.sh): `pg_dump -Fc` database Zitadel, `pg_dumpall --globals-only`, identitas image, token Login UI (hanya ditulis saat instans pertama dibuat), jumlah baris per instans dan SHA-256.
- Masterkey 32 byte disimpan di luar VPS oleh pemilik. Nilainya tidak dapat diganti, dan dump tidak dapat dipakai tanpanya. Masterkey tidak masuk arsip dump.
- Arsip dienkripsi dengan kunci publik `age` milik pemilik sebelum keluar dari host. Kunci privat tetap offline.
- Salinan di luar VPS diambil ke komputer pemilik di Indonesia. Backup Hostinger tidak diandalkan sebelum lokasinya dipastikan.
- Simpan 14 hari. Usul RPO 24 jam dan RTO 2 jam, menunggu persetujuan.
- Uji restore bulanan dan sebelum upgrade [restore-check.sh](../../../infra/deployment/idp/restore-check.sh): proyek Compose baru yang terisolasi tanpa jalur keluar, volume kosong, periksa SHA-256, pulihkan dump, cocokkan ID instans serta jumlah pengguna dan event, lalu jalankan versi image yang sama dengan masterkey yang sama sampai sehat. Login satu akun sintetis pada salinan membuktikan masterkey cocok. Uji restore terisolasi dengan data sintetis lulus pada 5 Desember 2026 UTC ([hasil lokal](README.md#zitadel-v4210-lokal)).
- Pemulihan ke proyek berjalan mengembalikan provider ke waktu dump. Sandi lama dan pengguna yang sesudahnya dikunci kembali berlaku, dan event-nya ikut hilang sehingga adapter tidak dapat menerapkannya lagi. Seluruh sesi Core dicabut, lalu penguncian dan perubahan sandi sesudah dump diulang sebelum Core dinyalakan ([langkah](../../runbooks/IDENTITY-PROVIDER.md#recovering-the-running-provider)). Langkah ini baru dilatih pada lab loopback dengan Core dan `psql` lokal ([hasil](README.md#latihan-pemulihan-provider)). Perintah terhadap kontainer `kemxtri-prod` dan restore pada instans nyata masih terbuka.

## SMTP

Zitadel memerlukan penyedia SMTP sendiri untuk verifikasi email dan reset. Layanan bawaan hanya untuk pengujian. [SMTP](https://zitadel.com/docs/guides/manage/console/default-settings) Gunakan port 587 dengan STARTTLS atau 465 dengan TLS, alamat pengirim pada domain milik sendiri, serta SPF, DKIM dan DMARC. Bila domain pengirim berbeda dari domain instans, setelan `SMTPSenderAddressMatchesInstanceDomain` perlu dimatikan. Core saat ini memakai Resend. Penyedia SMTP memproses alamat email dan tautan reset, dan lokasinya belum diperiksa. Pengguna memutuskan apakah pemrosesan di luar Indonesia dapat diterima.

## Pemantauan

| Sinyal | Ambang peringatan |
| --- | --- |
| Pemeriksa dari luar VPS: `https://<id>/.well-known/openid-configuration` dan `/api/health` | Dua kegagalan berturut-turut |
| Healthcheck kontainer (`/app/zitadel ready`, healthcheck Login, PostgreSQL) | Tidak sehat atau restart berulang |
| Healthcheck adapter pencabutan (`checkedAt`, putaran lengkap terakhir) | Lebih dari 5 menit. Kursor hanya maju bila ada event |
| Backup IdP terakhir | Lebih dari 26 jam |
| Disk dan memori | Disk 75% dan 85%, memori tersedia di bawah 800 MB |
| Sertifikat dan SMTP | Sisa kurang dari 14 hari, kegagalan kirim |

Log tidak memuat token, kode, tautan reset atau secret.

## Kebutuhan dari pengguna

Nilai rahasia diminta lewat `request_secret` oleh thread induk. Jangan kirim rahasia lewat chat.

| No | Kebutuhan | Alasan | Format | Rahasia |
| --- | --- | --- | --- | --- |
| 1 | Konfirmasi bahwa hPanel menawarkan Indonesia untuk KVM 2 (VPS Ubuntu 24.04) | Dashboard ialah daftar final | Ya atau tidak, nama lokasi yang tampil, tangkapan layar tanpa data akun | Tidak |
| 2 | Jawaban dukungan Hostinger tentang lokasi backup mingguan dan snapshot VPS Indonesia, serta keputusan bila di luar Indonesia | Syarat data di Indonesia | Teks jawaban dan keputusan: terima atau tolak | Tidak |
| 3 | Persetujuan biaya VPS dan durasi paket | O-15 | Nominal rupiah dan penyetuju | Tidak |
| 4 | Keadaan VPS saat ini: sudah ada deployment atau data akun nyata | Menentukan urutan migrasi dan rollback | Ya atau tidak, nama host | Tidak |
| 5 | Alamat VPS dan akses SSH. Pengguna memasang kunci publik komputer dev lewat hPanel, sehingga kunci privat tidak berpindah | Setup dan deploy | IP atau hostname dalam teks, konfirmasi kunci terpasang, nama user awal. Sandi sudo bila diminta host | Hanya sandi sudo |
| 6 | Domain: domain IdP (misalnya `id.<domain>`) dan domain Main, Organizer, Auth, Team. Pengguna membuat A record | Issuer, callback, TLS, RP ID passkey. Domain IdP dianggap tetap | Daftar FQDN, konfirmasi A record sudah dibuat | Tidak |
| 7 | Penyedia SMTP dan keputusan lokasi pemrosesan | Verifikasi email dan reset | Nama penyedia, host, port, mode TLS, username, alamat dan nama pengirim. Sandi atau API key. Record SPF, DKIM, DMARC dibuat pengguna | Sandi atau API key |
| 8 | Klien Google OAuth tipe Web application | Login Google dan bukti akun Google lama | Redirect: `https://<id>/idps/callback` dan `https://<organizer>/api/auth/callback/google`. Client ID teks, client secret. Status layar persetujuan (published atau daftar test user) | Client secret |
| 9 | Admin awal IdP dan admin cadangan | Konsol IdP | Dua alamat email. Sandi awal admin pertama | Sandi awal |
| 10 | Kunci publik `age` untuk backup dan tempat menyimpan masterkey | Restore dan enkripsi salinan luar host | Teks `age1...`, konfirmasi pengelola sandi untuk masterkey | Tidak (kunci privat dan masterkey tidak dikirim) |
| 11 | Kotak email uji yang dapat dibaca pengguna dan satu akun Google uji | Bukti verifikasi, reset, akun lama dan Google. Pengguna sendiri yang login | Minimal tiga alamat email dan satu alamat Google uji | Tidak |
| 12 | Tujuan peringatan operasional | Pemantauan | Alamat email operator | Tidak |
| 13 | Persetujuan menyentuh VPS dan jendela waktu | Perubahan eksternal | Persetujuan tertulis dan waktu WIB | Tidak |

Untuk F01-07 kelak diperlukan dua autentikator uji pada perangkat berbeda.

## Bukti penerimaan pada instans nyata

1. Login pengguna baru dan lama di Main, Organizer, Team, Console dan Studio, dengan `iss`, `sub`, `aud`, `azp` dan `auth_time` tersamar.
2. Verifikasi email dan reset password lewat SMTP nyata, termasuk tautan kedaluwarsa dan sekali pakai.
3. Login Google yang sudah tertaut, serta penolakan penautan akun lama yang hanya berbagi alamat email.
4. Perpindahan akun lama dengan ID dan histori yang sama serta pencabutan sesi lama.
5. Logout per aplikasi yang mengakhiri sesi IdP tanpa memutus aplikasi lain, dan login ulang segar setelah batas sesi.
6. Pencabutan lewat reset password dan penonaktifan, termasuk saat Core atau adapter mati lalu hidup kembali.
7. Restore database IdP dari backup pada proyek terpisah.
