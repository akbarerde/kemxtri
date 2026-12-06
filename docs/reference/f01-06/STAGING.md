# Rehearsal image staging F01-06

Gunakan proyek Compose sekali pakai `kemxtri-f0106-stage` pada Docker Desktop dan basis `7346bf89c522d8b80e881e3e5e449cb65e65f875`. Empat web dan kedua executable Windows yang sudah diuji tercatat di [bukti lokal](README.md#uji-browser-dan-windows-dengan-idp-sintetis). Gunakan kembali aset web dengan hash yang tercatat ketika sumbernya sama. Image rehearsal memakai binary Linux Core dan Worker dari snapshot kandidat.

## Siapkan cache dan snapshot

1. Periksa image lokal dengan `docker image inspect`. Cache Linux F01-05 memakai `kemxtri-f0105-patched-builder:18cf11302c69d1e20dd7fc6a96b835e9efe5d157`, image ID `sha256:47fbeb64f3dc5d3edf8435111e4c9d9f9545bdf1404cbd86a4cf55434a9ca75c`, Rust 1.100.0 dan `/workspace/target/release` yang sudah hangat. Image runtime API dan Worker F01-05 memakai tag `18cf11302c69d1e20dd7fc6a96b835e9efe5d157` yang sama. Gunakan runtime itu sebagai dasar untuk mempertahankan `pg_dump` 17 dan UID 1000. Edge dapat memakai image `caddy:2` lokal. [Bukti cache F01-05](../../runbooks/F01-05-REHEARSAL.md#hasil-lokal)
2. Buat snapshot sumber di scratch di luar checkout. Gunakan daftar `git ls-files --cached --others --exclude-standard`, termasuk file baru F01-06. Salin file yang masih ada dan catat basis serta SHA-256 manifest snapshot. Abaikan `.git`, `.env*`, `target`, `node_modules`, dan data lokal. Siapkan aset `dist/client` yang sudah diuji ke direktori terpisah `web/{main,organizer,auth,team}` dan periksa ulang hash `index.html`.
3. Preflight dengan container builder `--rm --pull never --network none`. Bandingkan pasangan nama/versi crates.io pada `Cargo.lock` dengan arsip `.crate` di `/usr/local/cargo/registry/cache/index.crates.io-1949cf8c6b5b557f`. Salin arsip yang kurang dan metadata sparse-index `.cache` yang cocok dari cache Rust host yang dipasang read-only. Pertahankan arsip cache lama. Gunakan `cargo tree --locked --offline --target x86_64-unknown-linux-gnu -p kemxtri-core-api -p kemxtri-core-worker` untuk membuktikan resolusi target Linux sebelum meminta slot build. Cache lintas OS hanya menyumbang sumber registry, sementara hasil kompilasi tetap dari cache Linux. Jika preflight atau estimasi kompilasi di luar slot, catat blocker dan tinggalkan image tanpa build.
4. Setelah slot tersedia, jalankan builder baru dengan `--network none --pull never`, overlay snapshot di `/workspace` dan salin delta registry yang sama. Jalankan satu kali dari `/workspace`:

```sh
CARGO_BUILD_JOBS=1 KEMXTRI_BUILD_REVISION="$release" \
  cargo build --locked --offline -j 1 --release -p kemxtri-core-api -p kemxtri-core-worker
```

Salin kedua binary Linux dari `/workspace/target/release` ke konteks packaging. Catat durasi, SHA-256 binary dan kondisi cache, lalu lepaskan slot compiler. Jangan memakai tag tempat uji F01-05 atau tag produksi untuk kandidat.

Preflight 5 Desember 2026 UTC mula-mula menemukan arsip `bs58` belum tercakup karena overlay awal hanya menyalin dependensi baru. Overlay seluruh versi hilang pada lockfile kemudian menemukan 420 arsip di cache host dan menambahkan metadata sparse-index untuk seluruh entri yang hilang, termasuk entri yang arsipnya berasal dari target lain. `cargo tree` Linux menghasilkan 927 baris secara offline. Target release lama berukuran 824 MiB dan cache registry hasil overlay 104 MiB.

## Kemas image dari artefak yang sudah dibuat

Susun konteks scratch berisi `bin/kemxtri-core-api`, `bin/kemxtri-core-worker`, `web/<app>/` dan salinan Caddyfile yang dipakai kandidat. Contoh Dockerfile packaging berikut hanya menyalin artefak dan memakai image dasar lokal. Candidate dir pada stage API menjaga pemilihan aset tetap jelas.

```dockerfile
ARG API_BASE=kemxtri-f0105-stage-api:18cf11302c69d1e20dd7fc6a96b835e9efe5d157
ARG WORKER_BASE=kemxtri-f0105-stage-worker:18cf11302c69d1e20dd7fc6a96b835e9efe5d157
ARG CADDY_BASE=caddy:2

FROM ${API_BASE} AS api
COPY --chmod=0755 bin/kemxtri-core-api /usr/local/bin/kemxtri-core-api
COPY web/main/ /opt/f0106/marketplace/
COPY web/organizer/ /opt/f0106/organizer/
ENV MARKETPLACE_DIR=/opt/f0106/marketplace ORGANIZER_DIR=/opt/f0106/organizer

FROM ${WORKER_BASE} AS worker
COPY --chmod=0755 bin/kemxtri-core-worker /usr/local/bin/kemxtri-core-worker

FROM ${CADDY_BASE} AS edge
ARG KEMXTRI_RELEASE
ENV KEMXTRI_EDGE_RELEASE=${KEMXTRI_RELEASE}
COPY Caddyfile /etc/caddy/Caddyfile
COPY web/auth/ /srv/auth/
COPY web/team/ /srv/team/
```

Gunakan `docker build --pull=false --network none --target <api|worker|edge>` untuk tiap image lokal, dengan `API_BASE` dan `WORKER_BASE` mengarah ke image F01-05 di atas, serta `KEMXTRI_RELEASE` yang sama. Tag sesuai hasil render Compose `kemxtri-f0106-stage-<api|worker|edge>:<release>`. Verifikasi masing-masing image ID dengan `docker image inspect` sebelum `up --no-build --pull never`. Rehearsal ini memanfaatkan runtime dan aset yang sudah dibuat. Reproduksi dari Dockerfile produksi dapat diperiksa terpisah saat diperlukan.

## Jalankan Compose terisolasi

Buat env disposable dari [contoh env](../../../infra/deployment/prod/.env.example). Isi `MARKETPLACE_DOMAIN=main.f0106.localhost`, `ORGANIZER_DOMAIN=organizer.f0106.localhost`, `AUTH_DOMAIN=auth.f0106.localhost`, `TEAM_DOMAIN=team.f0106.localhost`, HTTP `127.0.0.1:19080` dan HTTPS `127.0.0.1:19443`. Gunakan tiga origin HTTPS dengan port 19443, termasuk `TEAM_ORIGIN=https://team.f0106.localhost:19443`. Set `OIDC_ISSUER=http://127.0.0.1:19506`, `OIDC_END_SESSION_URL` ke path `/end-session` pada issuer yang sama, `OIDC_ALLOW_LOOPBACK_HTTP=true`, client IDs `synthetic-web`, `synthetic-console`, `synthetic-studio`, rahasia klien web fixture yang ditetapkan runner, dan rahasia revokasi acak tersendiri. Biarkan Google, Resend dan mode transisi kosong. Pakai dua sandi PostgreSQL sintetis serta volume kosong. Override Compose berikut hanya untuk laboratorium.

```yaml
services:
  web:
    ports:
      - "127.0.0.1:19506:19506"
  fixture-idp:
    image: node:26-slim
    network_mode: "service:web"
    read_only: true
    volumes:
      - "<absolute-worktree>/tests/contract:/fixture:ro"
    command: ["node", "/fixture/f01-06-oidc.mjs", "--idp-only", "19506", "19443", "--shared-container"]
```

IdP berbagi namespace jaringan API, sehingga URL issuer loopback yang sama dapat dipakai Core dan browser host. Port IdP host hanya terikat ke `127.0.0.1`, dan PostgreSQL tetap pada jaringan internal. Pralulus fixture IdP dilakukan memakai image Node lokal, koneksi dari host serta namespace container dan satu pertukaran PKCE bertanda tangan. Redirect ke host yang tidak terdaftar mendapat 400.

Definisikan `stage` sebagai `docker compose -p kemxtri-f0106-stage --env-file <stage.env> -f deploy/prod/compose.yaml -f <override.yaml>`. Jalankan secara berurutan:

```text
stage config --format json
stage up -d --no-build --pull never --wait postgres
stage run --rm --no-deps --pull never web validate-config
stage run --rm --no-deps --pull never web migrate
stage run --rm --no-deps --pull never web migrate
stage up -d --no-build --pull never --wait
```

Periksa hasil render tanpa mencatat rahasia. Pastikan hanya Core mendapat `OIDC_*`, semua host dan port benar, serta image memiliki tag kandidat. Periksa `migrate` pengulangan menerapkan nol perubahan. Salin CA publik lokal Caddy dari `/data/caddy/pki/authorities/local/root.crt` ke scratch dan gunakan hanya melalui `curl.exe --cacert` atau klien HTTPS dengan CA spesifik. Gunakan `--resolve <host>:19443:127.0.0.1` untuk keempat host. Pertahankan validasi TLS.

1. Periksa HTML dan aset, `/api/health` build kandidat, `/api/sites` pada Auth, kesehatan Worker dan koneksi privat PostgreSQL. Gunakan `validate-config` pada proses satu kali dengan `OIDC_WEB_CLIENT_SECRET` dikosongkan untuk menguji startup parsial. Periksa kode keluar dan pesan tersamar.
2. Ikuti `/api/auth/oidc/start` di Main, Organizer dan Team dengan jar cookie sementara, CA uji dan host allowlist. Jalankan Organizer sebelum Team untuk menyiapkan identitas organizer fixture. Buktikan callback sukses, cookie `__Host-` memiliki Secure, HttpOnly, SameSite=Lax, dan path root, serta jar satu host tidak memberi sesi di host lainnya. Panggil `/api/auth/get-session` sesudah callback. Ulangi login dengan state salah untuk memeriksa penolakan. Uji logout dan event revokasi sintetis melalui ingress, termasuk idempotensi, bearer yang masih aktif dan handoff yang belum ditukar. Simpan kode status dan nama atribut tanpa query, header Authorization atau nilai cookie.
3. Untuk fixture upgrade, mulai dari database sintetis accounts v1 dengan image F01-05, simpan dump dan ukuran serta referensi sebelum cutover. Jalankan satu migrator kandidat, bandingkan ID dan histori, lalu uji mode transisi pada image yang kompatibel dengan accounts v2. Image F01-05 akan menolak accounts v2, sehingga rollback lintas versi menggunakan cadangan pramigrasi pada volume terpisah. [Runbook pemulihan](../../runbooks/PRODUCTION-DEPLOYMENT.md)
4. Catat SHA snapshot dan image, versi Docker/PostgreSQL/Caddy, penguji UTC dan hasil tersamar. Hentikan proyek bernama ini dengan `stage down --volumes` setelah memverifikasi nama dan bahwa volume hanya berisi fixture.

Untuk probe noninteraktif, set `KEMXTRI_F01_06_STAGE_REVOCATION_SECRET` dari env fixture tanpa mencetak nilainya. Jalankan `node tests/contract/f01-06-staging.mjs <ca-root.pem> <release>`. Probe memakai CA lokal dan SNI untuk seluruh host, menguji aset kandidat, callback sintetis, isolasi cookie, logout, dan revokasi idempoten. Probe tidak mengulang pengujian UI WebView2.

## Batas penerimaan provider

Rehearsal lokal dapat membuktikan migrasi dan rollback sintetis, ingress TLS, isolasi cookie, konfigurasi replay dan revokasi Core, kepemilikan penautan, batas sesi, serta PKCE Console/Studio dengan executable yang sudah tercatat. Tenant O-05 diperlukan untuk membuktikan klaim dari issuer dan subject yang konsisten lintas klien, login Google yang sudah tertaut, verifikasi email dan pemulihan terkelola, serta logout dan reset yang benar-benar mengakhiri sesi provider. Buktikan pula pengiriman event provider yang diverifikasi adapter dan pencabutan Core, cakupan izin operator, serta passkey cadangan untuk F01-07. Gunakan tenant terisolasi yang disediakan pemilik saat akses tersedia.

## Checkpoint rollback yang kompatibel

Cutover pilot dan deploy produksi menunggu gerbang [G-VPS](../../business/TASKS.md#g-vps): acceptance F01-06 pada VPS nyata wajib lulus lebih dulu (keputusan pengguna, 6 Desember 2026).

Sebelum cutover pilot, jadikan rilis yang sudah membaca accounts v2 sebagai checkpoint operasional dengan OIDC issuer yang sama dan `OIDC_ALLOW_LEGACY_SESSIONS=true`. Rekam layout dan image yang sudah dibuktikan. Setelah snapshot transisi sehat, jalankan kandidat dalam mode pilot pada database yang sama. Startup pilot mencabut seluruh token legacy tanpa profil sebelum menerima akses. Jika alur pilot perlu dikembalikan, pulihkan layout transisi yang memakai schema v2 tanpa mengubah issuer atau menurunkan skema. Pengguna lama yang belum tertaut dapat masuk ulang menggunakan jalur transisi, yaitu klien lama dan API. `/api/auth/options` tetap melaporkan OIDC pada mode ini, sehingga web serta Console dan Studio rilis ini hanya menawarkan login provider. Checkpoint ini tidak menolong pengguna klien baru saat provider bermasalah. Pengguna memutuskan pada 6 Desember 2026 (opsi B) bahwa klien baru tidak menawarkan form password selama transisi. Bila provider bermasalah, pasang kembali klien versi lama atau tunggu provider pulih ([keputusan](README.md#keputusan-login-transisi)). Token mereka yang diterbitkan sebelum cutover tetap tercabut, dan akun tertaut tetap memakai OIDC. Uji checkpoint ini dengan bearer milik akun yang belum tertaut dan yang sudah tertaut serta periksa transaksi pascamigrasi.

`release.sh rollback` ke binary F01-05 berhenti pada `verify-schema` setelah accounts v2. Jika perlu kembali ke binary pramigrasi, gunakan [pemulihan lintas versi](../../runbooks/PRODUCTION-DEPLOYMENT.md) pada volume terpisah dan rekonsiliasi transaksi sejak dump terakhir sebelum membuka akses. Checkpoint kompatibel di atas perlu diverifikasi ulang pada build pascareview sebelum dipakai untuk cutover.

## Hasil kandidat f0106-r3fix-7af378d

Penguji Claude pada 6 Desember 2026 WIB. Image dibangun dari [web.Dockerfile](../../../infra/docker/web.Dockerfile) atas `git archive` dari `7af378ddab3943faf764709eeabddead0504f056`, dengan `ENV CARGO_BUILD_JOBS=1` pada salinan scratch. Frontend 97 detik, backend 746 detik.

| Artefak | Hash |
| --- | --- |
| Binary Linux API | `515d406b543fafe21369c185f69174fc72f73200c8292a04616d15d5dd8738ec` |
| Binary Linux Worker | `53297bfb135c4b5c55bd61cee2c1ac7bdfe989fc78abbf1f8c5d76b719e7c755` |
| Image API | `sha256:8ddff284b3e7256386ae8200db0b2a765c75a48e9f8ad57bc349f5b310deac24` |
| Image Worker | `sha256:c61ef55595fa10f4e3274b9f559a18d26049d2224077873608045d015be1cbc2` |
| Image Edge | `sha256:424f11ed58d498cdaa51bee15b321417266d8a6a0f3e6121025aef70a8d4a882` |

- `validate-config` menerima konfigurasi lengkap dan menolak yang kehilangan rahasia klien web. Migrasi pertama menerapkan 21 langkah dan pengulangannya nol.
- `up --no-build --pull never --wait` sehat dan [probe staging](../../../tests/contract/f01-06-staging.mjs) lulus tiga bagian. Callback dengan state salah, tanpa cookie flow dan berulang kini kembali ke halaman masuk (303, `oidcError=expired`) tanpa cookie sesi.
- Upgrade dari binary API master `8715a0a`: hanya accounts v2 yang diterapkan. ID, email, nama, profil, penanda waktu, jumlah sesi dan audit tidak berubah. `verify-schema` master menolak dengan `error.newerData`, kandidat lulus.
- Proyek, volume dan image buatan sendiri dihapus sesudah uji.

## Hasil kandidat f0106-r2fix-8a3404d

Penguji Claude pada 6 Desember 2026 WIB. Image dibangun dari [web.Dockerfile](../../../infra/docker/web.Dockerfile) atas `git archive` dari `8a3404d1ec82f7cc696a347ffc6f3f55203f4e12`, dengan `ENV CARGO_BUILD_JOBS=1` pada salinan scratch. Frontend 88 detik, backend 724 detik.

| Artefak | Hash |
| --- | --- |
| Binary Linux API | `e5fbbe8cd50eee9f576b4c34a4b7f59c7988604d8f5bf0b6d474686613627115` |
| Binary Linux Worker | `242dcd3420ccdc5c882e731af729de9a6d42068bf2f15af146bd5ad7ab37636c` |
| Image API | `sha256:50c96d3708fcc7b3c24152e09eb84d0eb4b0ca5f820139e74a5545ebd79090fb` |
| Image Worker | `sha256:e134c3d3885223f9a1665a62737a00fc261ad9c3d3d6a35bba94da92082cf09e` |
| Image Edge | `sha256:bc886c3713363d4ea03070ef14ac6ed2010936390ab32fef3ee26ddb6ff09981` |

- Render Compose: hanya Core mendapat sepuluh pengaturan `OIDC_*`, port fixture hanya loopback. `validate-config` menerima konfigurasi lengkap dan menolak yang kehilangan rahasia klien web. Migrasi pertama menerapkan 21 langkah dan pengulangannya nol.
- `up --no-build --pull never --wait` sehat dan [probe staging](../../../tests/contract/f01-06-staging.mjs) lulus tiga bagian.
- Upgrade: binary API master `8715a0a` (hash pada tabel di bawah) dalam image kandidat membuat accounts v1 dengan identitas, profil (penanda waktu 42) dan satu sesi sintetis. Migrator kandidat hanya menerapkan accounts v2. ID, email, nama, profil, penanda waktu, jumlah sesi dan jumlah audit tidak berubah. `verify-schema` master menolak dengan `error.newerData`, kandidat lulus.
- Proyek, volume dan image buatan sendiri dihapus sesudah uji.

## Hasil kandidat gabungan f0106-merged-4bf3ef9

Penguji Claude pada 5 Desember 2026 UTC. Image F01-05 dan cache builder lama sudah dihapus, sehingga image dibangun baru dari [web.Dockerfile](../../../infra/docker/web.Dockerfile) atas `git archive` dari `4bf3ef9ca2028da795460246af7df1ac6da2858c`, dengan `ENV CARGO_BUILD_JOBS=1` pada salinan scratch. Frontend 107 detik, backend 935 detik. PostgreSQL 17.12 dan Caddy 2.11.9.

| Artefak | Hash |
| --- | --- |
| Binary Linux API | `6cac76246f04635b9dd23d968d6501b88bf89f669395f836857e36558975d192` |
| Binary Linux Worker | `24821d5eb427f682bab67945bd5c3a89c1229d805491b16e9971da279802991a` |
| Image API | `sha256:be14c337946aaa65be605cdc8859534c710d3cbae51e3c8831095c8c28fbb297` |
| Image Worker | `sha256:ef86171708be3fac7806895ec2f906b9fb9ecaf4e79d5cce9004ca1a40a6b6fb` |
| Image Edge | `sha256:b9bb85d5e907be0fe47c7e27037a774ad4d8cf29cbf43f3fef8cb1e8c4feab2b` |
| Binary API master `8715a0a` untuk fixture upgrade | `578bd529597a059e0082b0de76c4fc99443cef53dbb627ca339ee445af5c4d77` |

- Render Compose: hanya Core mendapat sepuluh pengaturan `OIDC_*`, port fixture hanya loopback. `validate-config` menerima konfigurasi lengkap dan menolak yang kehilangan rahasia klien web. Migrasi pengulangan menerapkan nol perubahan.
- `up --no-build --pull never --wait` sehat dan [probe staging](../../../tests/contract/f01-06-staging.mjs) lulus tiga bagian: TLS empat host dan aset kandidat; callback, state, replay, cookie `__Host-` dan logout; revokasi terautentikasi yang idempoten.
- Upgrade: image master `8715a0a` (F01-08) membuat accounts v1 dengan identitas, profil (penanda waktu 42) dan satu sesi sintetis. Migrator kandidat hanya menerapkan accounts v2. ID, nama, profil, penanda waktu, jumlah sesi dan audit tidak berubah. `verify-schema` master menolak dengan `error.newerData`, kandidat lulus.
- Proyek, volume dan image buatan sendiri dihapus sesudah uji.

## Hasil aktual snapshot f0106-d19ecb3d32f16874

Hasil ini mendahului perbaikan sumber pascareview. Gunakan snapshot sumber, binary, dan database disposable yang baru untuk pengujian pascareview. [Perbaikan pascareview](README.md#perbaikan-sumber-pascareview-kandidat)

Penguji Codex pada 5 Desember 2026 UTC, Windows 11 Pro 10.0.26300, Docker Engine 29.9.3 `linux/amd64`, Docker Compose 5.7.0, Rust 1.100.0, PostgreSQL 17.12 dan Caddy 2.11.9. SHA-256 sumber `d19ecb3d32f16874d3621742156c87754337379019f4baef68da9594918ce432` dihitung dari tree cache F01-05 dan delta sumber kandidat dengan path serta byte file tersortir. Build API dan Worker satu job offline lulus dalam 5 menit 23 detik. Packaging memakai runtime F01-05 dan empat artefak web yang hash-nya diperiksa ulang.

| Artefak | Hash |
| --- | --- |
| Binary Linux API | `4a2c10da7fe4d6d3b4c8d5a3cefdd7cc5310df70972b3c857da53fcdba100e99` |
| Binary Linux Worker | `b72d6c79eea071d885de57158545790fba8d1f5e7fa00629766b503c5903d128` |
| Image API | `sha256:2f25aededbab53240f41080509fffa645361afa91494076f8d804691b3fe293b` |
| Image Worker | `sha256:46aa8a55d789fd59639cc0013592722559f383b9cd3a208f99d6d2176ad6f1bf` |
| Image Edge | `sha256:5b40ecf308008c629ef11f5ff62d645079902783fa04b28cc371814cb63fd01f` |

- Render Compose lulus. Port fixture hanya terikat loopback, PostgreSQL tidak memiliki port publik dan hanya Core menerima konfigurasi OIDC. `web validate-config` menerima konfigurasi lengkap dan menolak konfigurasi yang kehilangan rahasia klien web.
- Image F01-05 membuat accounts v1 pada PostgreSQL disposable. `psql -c` menyisipkan satu identitas dan profil sintetis. `web migrate` kandidat hanya menerapkan accounts v2, menjaga ID, nama profil dan penanda waktu 42. Migrasi pengulangan menerapkan nol perubahan. Pemeriksaan `verify-schema` image F01-05 menolak accounts v2 dengan `error.newerData`. Pemulihan dump lintas versi tercakup dalam prosedur.
- `up --no-build --pull never --wait` mencapai status sehat. Probe staging dengan CA lokal mendapat HTTPS 200 untuk HTML, aset dan health pada empat host, serta daftar origin kandidat pada Auth. Organizer, Team dan Main menyelesaikan callback sintetis melalui ingress. State salah, cookie flow yang hilang, dan replay ditolak. Ketiga cookie sesi memakai prefiks `__Host-` dan atribut aman.
- Logout Organizer mencapai IdP sintetis dan mempertahankan sesi Team. Event revokasi yang terautentikasi mencabut sesi Team untuk identitas yang sama dan menjaga sesi Main. Pengiriman ulang event mendapat 204.
- Proyek Compose dan volume disposable dibersihkan. Ketiga image kandidat tersedia lokal dengan tag snapshot di atas. Uji UI Windows dan web yang sudah lulus dipakai kembali, dan bukti tenant O-05 masih terbuka.
