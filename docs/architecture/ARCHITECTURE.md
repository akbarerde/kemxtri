# Arsitektur solusi KEMXTRI

Rancangan rilis pertama memilih monorepo dan Multi-Crate Modular Monolith. Core API dan Core Worker adalah dua executable yang memakai pustaka domain Rust yang sama. Klien web dan Windows dapat dirilis terpisah. Nama direktori, host dan teknologi yang diklasifikasikan sebagai rekomendasi mengikuti status dalam blueprint.

## Konteks dan aplikasi

| App | Directory | Host / platform | Primary audience |
| --- | --- | --- | --- |
| KEMXTRI Main | `apps/web/main` | `https://kemxtri.com` | Visitor, customer |
| KEMXTRI Auth | `apps/web/auth` | `https://auth.kemxtri.com` | All users |
| KEMXTRI Organizer | `apps/web/organizer` | `https://app.kemxtri.com` | Organizer owner, admin, manager |
| KEMXTRI Team | `apps/web/team` | `https://pwa.kemxtri.com` | Cashier, gate officer, redemption officer |
| KEMXTRI Console | `apps/native/console` | Windows | Internal administration |
| KEMXTRI Studio | `apps/native/studio` | Windows | Design and production |
| KEMXTRI Core API | `services/core/api` | `https://api.kemxtri.com` (proposed) | Web, native, provider webhooks |
| KEMXTRI Core Worker | `services/core/worker` | Private runtime | Internal jobs and events |

```mermaid
flowchart LR
    Web["Main, Auth, Organizer, Team PWA"] --> Edge["Edge HTTPS"]
    Native["Console dan Studio Windows"] --> Edge
    Provider["Webhook provider"] --> Edge
    Edge --> API["Core API Axum"]
    API --> Modules["Use case dan modul Rust"]
    Worker["Core Worker"] --> Modules
    Modules --> DB[("PostgreSQL, outbox dan jobs")]
    DB --> Worker
    Modules --> Assets[("Object storage privat")]
    Modules --> Adapter["Adapter integrasi"]
    Adapter --> X["Xendit"]
    Adapter --> B["Biteship"]
    Adapter --> R["Resend"]
```

Web memakai SDK bertipe dan dapat memanggil Core lewat proxy pada origin aplikasi. Native memakai HTTPS serta capability sistem minimum. Team memerlukan keputusan online Core untuk penukaran dan akses pilot. Studio menarik data cetak dari batch yang sudah diterbitkan. [§2](../../KEMXTRI.md#2-architecture-decisions) · [§3](../../KEMXTRI.md#3-application-ecosystem) · [§6](../../KEMXTRI.md#6-web-and-native-architecture)

## Struktur dan batas dependensi

| Bagian blueprint | Peran | Batas |
| --- | --- | --- |
| `apps/web` | Main, Auth, Organizer dan Team dengan TanStack Start, TanStack Router dan TypeScript | Validasi form, navigasi, status pending dan alasan hasil. Keputusan bisnis otoritatif di Core. |
| `apps/native` | Console dan Studio Windows. Baseline yang diusulkan memakai Tauri v2, React dan Vite. | Login di browser sistem. Batasi capability file/print/export sesuai tugas. |
| Paket bersama | Token UI, komponen, tipe kontrak, SDK dan utilitas murni | Aplikasi menggunakan package yang dibutuhkan. SDK mengikuti kontrak berversi, kredensial provider di backend. |
| `services/core` | API, worker, business crate, workflows, shared kernel, platform, migrations | Domain berisi invariant. Application merangkai use case dan port. Infra mengimplementasikan database/provider. Transport memetakan HTTP/event ke input use case. |
| Workflows | Operasi checkout, alokasi, receipt dan penukaran yang melibatkan beberapa modul | Gunakan interface modul dan transaksi yang terkoordinasi. Hindari siklus dependensi dan mutasi tabel milik modul lain. |

Arah dependensi memungkinkan unit test domain tanpa framework, serta pengujian transaksi dan adapter secara terpisah. Workspace Cargo/pnpm mengikuti pembagian paket sumber. [§4](../../KEMXTRI.md#4-technology-stack) · [§5](../../KEMXTRI.md#5-monorepo-structure) · [§7](../../KEMXTRI.md#7-core-services-and-clean-architecture)

## Tanggung jawab modul dan kemampuan publik

| Module / crate suffix | Owns | Public capabilities |
| --- | --- | --- |
| `identity` | Users, credentials, OAuth links, sessions | Register, authenticate, revoke session, resolve user |
| `organizers` | Personal/organization profile, membership, verification, tenant role | Create organizer, submit review, approve, assign membership |
| `activities` | Activity, venue, schedule, media, publishing | Create/update activity, publish, get public details |
| `catalog` | Wristband products, variants, features, pricing, print templates | List variants, validate config, quote |
| `commerce` | Cart, checkout, commercial order, immutable line snapshots, invoice | Add items, create order, confirm, cancel |
| `wristbands` | Design revision, UID capacity, batch, unit, print data, production and activation | Reserve capacity, review, record reprint, produce, activate a complete order |
| `ticketing` | Ticket types, activity inventory, reservation, buyer reference, named Ticket Holder and e-ticket | Reserve quota and holder together, issue, correct a typo for the same holder, exchange, void |
| `pos` | Organizer-owned products and promotions, inclusive menu price per Activity and product, outlet stock, terminals, cashier sessions, sales, item returns and cash movements | Apply the highest eligible item discount, preserve receipts, reserve and update stock, accept one tender per sale, record approved returns at the original outlet, reconcile the cash drawer and digital transactions per session |
| `redemption` | Benefits, vouchers, redemption rules, usage logs | Grant benefit, redeem atomically, reverse per policy |
| `access` | Credential registry, ticket–wristband binding, access grants, gates, policies, scan logs | Bind an active wristband at exchange, validate scan, revoke |
| `payments` | Payment attempts, refund, organizer balance per Activity, payout, reconciliation and provider references | Confirm payment, return surplus, reconcile balances, process staged payouts |
| `fulfillment` | Shipping quotes, shipment, shipment allocation, tracking | Quote, book, track, confirm delivery status |
| `notifications` | Email templates, delivery attempts and status | Queue/send notification, process delivery event |
| `reporting` | Read models, aggregates, exports | Query reports and authorized exports |
| `audit` | Security and business audit events | Append and query authorized audit records |

Schema `system` menyimpan infrastruktur untuk outbox, inbox, jobs dan idempotensi. Registry credential serta grant akses berada pada Access. Ticketing memegang klaim Ticket Holder, reservasi, tiket dan penukaran. Redemption memegang konsumsi benefit. [§8](../../KEMXTRI.md#8-business-modules-and-boundaries) · [§14.1](../../KEMXTRI.md#141-database-ownership) · [ERD](../database/ERD.md)

## Batas transaksi pada alur kritis

| Alur | Hasil yang ditulis bersama di Core | Efek lanjutan dan pemulihan |
| --- | --- | --- |
| Pembayaran gelang | Penerimaan terverifikasi dicatat sekali per transaksi. Keputusan pemenuhan memeriksa kapasitas, tarif dan status, lalu mencatat pesanan/refund yang sesuai dan outbox. | Worker memeriksa ulang pembatalan sebelum membuat unit/batch. Ekspor menggunakan unit persisten sehingga retry menghasilkan data cetak yang sama. |
| Konfirmasi penerimaan | Verifikasi sesi, penerima, izin, kelayakan per item dan alokasi. Konsumsi challenge, tulis konfirmasi dan aktifkan batch yang layak bersama outbox. | Tampilkan kembali hasil konfirmasi lama bila respons hilang. |
| Reservasi/penerbitan | Cadangkan seluruh kuota Activity/jenis dan seluruh klaim identitas, tetapkan nomor penerbitan unik per tiket dalam Activity. | Rekonsiliasi pelunasan dan notifikasi terlambat melalui waktu provider serta hasil satu pesanan. |
| Penukaran dan gate | Exchange, binding dan perubahan status tiket konsisten. Scan mengevaluasi grant, mencatat hasil dan mengonsumsi hak sesuai satu ID operasi. | Perangkat yang terputus menunggu jawaban dan mencoba ID yang sama. |
| Refund dan payout | Otorisasi saldo per Activity, catat kewajiban, alokasi dan pekerjaan pengiriman satu kali. | Provider dapat memberi jawaban tidak pasti. Worker menelusuri referensi asal sebelum mengirim ulang. |

Gunakan batas transaksi database untuk perubahan lokal. Simpan niat mengirim ke provider secara durable sebelum panggilan jaringan. Outbox dapat menyampaikan event berulang. Consumer memakai deduplikasi, lease, backoff/jitter dan penanganan pekerjaan gagal dengan replay terkontrol. [§12.6](../../KEMXTRI.md#126-independent-state-machines) · [§12.7](../../KEMXTRI.md#127-receipt-confirmation-and-batch-activation) · [§13.2](../../KEMXTRI.md#132-ticket-marketplace) · [§13.5](../../KEMXTRI.md#135-gate-access) · [§17](../../KEMXTRI.md#17-events-workflows-and-reliability) · [§18](../../KEMXTRI.md#18-offline-operations)

## Persiapan offline pada PWA Team

Pada Fase 09, perangkat terdaftar menyimpan data minimum sesuai penugasan, versi kebijakan, masa berlaku dan penanda sinkronisasi terakhir. Pisahkan draf yang belum dikirim dari antrean referensi operasi yang telah dikirim dan kehilangan respons. Tampilkan kedua status itu kepada petugas. Saat aplikasi aktif dan jaringan pulih, periksa kembali izin dan ambil hasil operasi melalui ID asal. Draf keranjang dibuka kembali oleh kasir untuk memeriksa harga, promo dan stok sebelum melanjutkan. Kedatangan jaringan atau proses sinkronisasi latar belakang tidak mengubah draf menjadi transaksi.

Keputusan pemberian gelang, akses venue/zona, penukaran benefit, pembayaran dan retur tetap memerlukan konfirmasi online dari Core. Saat sinkronisasi, Core mengambil hasil terkonfirmasi menurut ID operasi semula dan lingkupnya. Dua permintaan berbeda untuk hak yang sama tetap dinilai oleh modul pemilik hak. Jika hasil disengketakan, tautkan pemeriksaan supervisor ke operasi asal. Modul pemilik memvalidasi izin koreksi dan mencatat perubahan beserta jejak audit dalam satu transaksi. [FR-23](../business/PRD.md#fr-23) · [Keputusan Fase 09](../adr/0012-offline-policy.md#keputusan-implementasi)

## Penyimpanan, deployment dan operasi

- PostgreSQL dengan schema per pemilik, migrasi terkoordinasi dan constraint keunikan untuk transaksi serentak. Reporting dapat tertunda. Keputusan transaksi membaca state otoritatif.
- Object storage privat memisahkan artwork, revisi, preview dan hasil per batch. Akses unduhan bersifat terbatas waktu, berizin dan diaudit. Redis opsional sesuai kebutuhan load/rate limit.
- Staging dan produksi memiliki database, storage, kredensial provider dan secrets tersendiri. Reverse proxy melayani HTTPS. PostgreSQL dan worker berada pada jaringan privat. Migrasi dijalankan sebagai release job terkendali.
- CI memeriksa lint/typecheck, fmt/clippy, tes domain/integrasi, drift kontrak, build, smoke test dan rilis terkendali. Verifikasi signing installer serta update Windows.
- Pantau latensi di perangkat, keberhasilan exchange/scan, antrean webhook, umur outbox, backlog rekonsiliasi, SLA verifikasi dan kegagalan ekspor produksi. Gunakan correlation ID yang aman. Uji backup terenkripsi dengan restore hingga transaksi terakhir yang terkonfirmasi.
- Hapus ekspor produksi yang dapat dibuat ulang 7 hari kalender setelah pembuatan, log teknis tersamar 30 hari setelah kejadian dan cadangan terenkripsi 30 hari setelah pembuatan. Saat restore, terapkan kembali penghapusan yang jatuh tempo sebelum data digunakan. Periksa juga pemakaian hak masuk dan ikatan gelang yang sudah dikonfirmasi. [Masa simpan data operasional](../security/SECURITY-AND-PRIVACY.md#masa-simpan-data-operasional-pilot)

[§14.3](../../KEMXTRI.md#143-data-isolation-and-read-models) · [§17](../../KEMXTRI.md#17-events-workflows-and-reliability) · [§20](../../KEMXTRI.md#20-infrastructure-and-deployment) · [§21](../../KEMXTRI.md#21-development-conventions-and-testing) · [SOP operasional](../runbooks/STANDARD-OPERATING-PROCEDURES.md) · [Keputusan arsitektur](../business/ROADMAP-AND-DECISIONS.md#keputusan-arsitektur)

## Teknologi dan status pemilihan

Pilihan yang diwajibkan sumber mencakup frontend web TanStack Start/Router + TypeScript, Axum/Rust, dan Xendit/Biteship/Resend. PostgreSQL/SQLx, Tauri, generator OpenAPI/SDK dan object storage merupakan baseline rekomendasi. Versi serta kapabilitas provider perlu diverifikasi per produk melalui O-16. Status tiap keputusan tercantum di [matriks keputusan](../../KEMXTRI.md#2-architecture-decisions) dan [matriks teknologi](../../KEMXTRI.md#4-technology-stack).

[Indeks dokumen](../README.md) · [Sumber KEMXTRI 1.1.0-draft.78](../../KEMXTRI.md)
