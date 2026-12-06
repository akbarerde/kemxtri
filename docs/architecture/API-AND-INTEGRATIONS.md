# Kontrak API, event dan integrasi KEMXTRI

Katalog ini mencatat antarmuka yang diusulkan blueprint beserta kondisi yang perlu dipenuhi sebelum kontraknya dipakai. Tim klien dapat merancang alur berdasarkan hasil bisnis. Tim Core dan integrasi perlu memvalidasi skema payload, versi provider dan kasus tidak pasti sebelum membekukan kontrak.

## Konvensi HTTP dan kontrak

Baseline endpoint publik adalah `https://api.kemxtri.com/v1`. Web dapat menggunakan proxy `/api/v1` pada origin sendiri. Native memakai HTTPS base URL yang dikonfigurasi. Setiap resource diperiksa menurut actor, izin, organizer, Activity dan assignment, termasuk URL yang hanya menyebut ID. Namespace admin tetap memerlukan otorisasi. [§9.2](../../KEMXTRI.md#92-authorization) · [§15.1](../../KEMXTRI.md#151-http-conventions)

| Kontrak | Yang harus stabil |
| --- | --- |
| Bentuk request/response | Skema typed, waktu UTC, pagination cursor bila relevan, kode error yang dapat dibaca mesin dan request ID. |
| OpenAPI | Rust code-first menghasilkan `contracts/openapi/core.v1.json` serta SDK di `packages/sdk/api-client/src/generated/`. CI memeriksa breaking change dan drift. |
| Idempotensi | Ikat key pada actor/tenant, jenis operasi, fingerprint payload dan hasil. Payload yang berubah dengan key yang sama ditolak. Tetapkan masa simpan sesuai jendela retry. |
| Keputusan bisnis | Response membedakan menunggu, keputusan akhir dan perlu rekonsiliasi. Alasan benturan identitas tidak mengungkap pembeli lain. |
| Pemulihan koneksi Team Fase 09 | Setelah perangkat tersambung, verifikasi kembali registrasi, sesi dan penugasan sebelum mengembalikan hasil yang telah tercatat menurut ID operasi semula. Pengulangan permintaan yang masih diperlukan memakai ID asal dan otorisasi yang berlaku. Draf baru hanya masuk ke alur penjualan setelah kasir melanjutkan dan Core memeriksa harga, promo serta stok. [Operasi saat koneksi terputus](../business/BUSINESS-RULES.md#operasi-saat-koneksi-terputus-pada-fase-09) |
| Identitas setelah pembelian | Core mengembalikan maksimal empat karakter terakhir pada pesanan milik pembeli. Daftar peserta organizer dan respons gate mengecualikan seluruh nomor. Respons ringkasan organizer hanya memuat bentuk tersamar untuk rekening dan NPWP. Hak melihat bukti lengkap diperiksa sesuai tindakan dan penugasan. [Aturan tampilan](../security/SECURITY-AND-PRIVACY.md#tampilan-data-dan-pemberitahuan-pilot) |
| Error | Gunakan `application/problem+json` dengan `type`, `title`, `status`, `code`, `detail` dan `request_id`. Contoh sumber memakai 422 dengan `SEQUENCE_RANGE_EXCEEDED`. |

[§15.2](../../KEMXTRI.md#152-contract-management)

## Katalog rute usulan di bawah /v1

| Method | Proposed route (under `/v1`) | Owner / workflow |
| --- | --- | --- |
| POST | `/auth/register` | Identity, pendaftaran akun dasar |
| POST | `/auth/login` | Identity |
| POST | `/auth/logout` | Identity |
| GET | `/me` | Identity |
| GET / POST | `/organizers` | Organizers |
| POST | `/organizers/{id}/submit-verification` | Organizers |
| GET | `/organizers/{id}/verification` | Organizers |
| POST | `/organizers/{id}/verifications/{application_id}/appeal` | Organizers, banding pemilik atas pengajuan yang ditolak |
| GET / POST | `/organizers/{id}/activities` | Activities |
| GET | `/catalog/wristbands` | Catalog |
| POST | `/wristband-designs` | Wristbands |
| POST | `/carts/{id}/items` | Commerce |
| POST | `/checkouts` | Checkout workflow |
| GET | `/orders/{id}` | Commerce |
| POST | `/orders/{id}/payments` | Payments / workflow |
| GET | `/orders/{id}/shipments` | Fulfillment |
| POST | `/orders/{id}/receipt-challenges` | Kirim kode penerimaan pesanan lengkap ke email terverifikasi petugas yang ditunjuk |
| POST | `/orders/{id}/receipt-confirmations` | Konfirmasi oleh penerima yang ditunjuk dengan kode dan aktivasi atomik batch yang layak dari seluruh item yang tetap dipesan |
| GET | `/marketplace/activities` | Public activity read model |
| POST | `/ticketing/reservations` | Reservasi kuota dan Ticket Holder per Activity |
| POST | `/ticketing/exchanges` | Workflow loket, pencocokan identitas dan pengikatan gelang |
| POST | `/activities/{id}/payout-requests` | Payments, pencairan berizin dan MFA dengan pemeriksaan saldo serta status peninjauan refund per Activity |
| POST | `/pos/sessions` | POS |
| POST | `/pos/sales` | POS |
| POST | `/redemptions` | Redemption |
| POST | `/access/scans` | Access |

Rute POS dan Redemption mengikuti Fase 08 dan 07. Cakupan pilot dan daftar kemampuan produk lain tersedia di [PRD](../business/PRD.md). Rute untuk tindakan seperti koreksi gate, persetujuan gelang rusak atau pelepasan penundaan retensi masih memerlukan desain kontrak. [§15.1](../../KEMXTRI.md#151-http-conventions) · [§22](../../KEMXTRI.md#22-implementation-roadmap-and-acceptance-criteria)

## Operasi dengan hasil yang perlu dipertahankan saat retry

| Operasi logis | Input/guard utama | Hasil yang diambil ulang |
| --- | --- | --- |
| Checkout gelang | Snapshot item, desain/preview, quote dan kuantitas, seluruh kapasitas UID | Invoice, keputusan tarif dan kewajiban refund yang sama untuk transaksi asal. |
| Reservasi/terbit tiket | Semua kuota jenis/Activity dan identitas, kelayakan kanal berdasarkan jumlah seluruh tiket | Tenggat dari instruksi tersedia, semua tiket dengan nomor penerbitan tetap atau satu hasil gagal/refund sesuai sebab. |
| Konfirmasi penerimaan | Penerima yang ditunjuk, izin Activity, verifier kode dan versi alokasi (tanpa [unit pengganti kerusakan penyimpanan](../business/BUSINESS-RULES.md#ongkir-penggantian-stok-rusak)); seluruh item tersisa diterima layak | Satu konfirmasi pesanan, batch yang sama aktif. |
| Penukaran tiket | Ticket Holder terverifikasi, tiket sah tanpa penahanan, unit aktif dan tersedia, loket ditugaskan | Rekaman exchange awal dan satu binding. Bila stok habis, pertahankan tiket belum ditukar. |
| Scan gate atau koreksi | Periksa scope, binding, grant dan ID operasi; koreksi menyebut check-in asal dan supervisor yang ditugaskan | Keputusan dengan alasan, hitungan hak konsisten dan riwayat koreksi. |
| Rekonsiliasi dan sengketa Team | Cocokkan ID operasi, petugas, lingkup, jenis tindakan dan parameter asal. Untuk sengketa, rujuk operasi asal, alasan dan titik terkait. Periksa izin terpisah untuk meninjau dan untuk mengoreksi. | Hasil terkonfirmasi yang cocok langsung dikembalikan. Hasil yang masih menunggu tetap dapat ditelusuri dengan ID semula. Pengulangan laporan yang sama mengembalikan referensi kasus yang sama. Koreksi gate mencatat check-in asal, supervisor, alasan dan hasil serta memulihkan hak paling banyak satu kali. [Aturan rekonsiliasi](../business/BUSINESS-RULES.md#rekonsiliasi-dan-sengketa-setelah-koneksi-pulih) |
| Penjualan POS online | Sesi kasir aktif pada Activity, outlet dan terminal terkait. Core mengambil harga menu inklusif per produk pada Activity, memilih satu promo terbesar yang berlaku dan memeriksa stok bersama di outlet. | Untuk ID operasi yang sama, kembalikan satu penjualan beserta rincian struk asal dan pengurangan stok outlet satu kali. Respons menyebut diskon, pajak dan biaya layanan yang sudah termasuk serta total bayar. [Katalog dan stok](../business/BUSINESS-RULES.md#katalog-harga-dasar-dan-stok-pos) · [Harga dan struk](../business/BUSINESS-RULES.md#harga-menu-promo-dan-struk-pos) |
| Pembayaran POS | Satu metode untuk total struk. Untuk tunai, catat jumlah yang diserahkan dan kembalian. Untuk digital, periksa merchant, kanal yang lulus uji POS, referensi transaksi, mata uang, nominal dan status terverifikasi. | Laporkan status menunggu jika hasil digital belum pasti. Gunakan referensi semula saat memeriksa atau mengulang. Setelah konfirmasi, kembalikan struk asal dan catat pembayaran sekali. |
| Retur barang POS | Struk dan baris asal, kuantitas, outlet asal, sesi yang memproses retur, ID operasi, persetujuan supervisor outlet dan kondisi barang yang diterima. Periksa sisa kuantitas dan nominal sesudah memperhitungkan retur yang sedang diproses. | Kembalikan nilai per baris berdasarkan struk asal, metode pengembalian, status serta referensi retur. Untuk digital, tautkan ke transaksi asal dan perbarui hasil terverifikasi meski sesi telah ditutup. Pengulangan memakai referensi yang sama. Catat pengeluaran tunai dan penambahan stok layak jual masing-masing sekali apabila terlaksana. |
| Tutup sesi kasir | Sesi dan kasir yang ditugaskan, saldo awal, catatan kas masuk/keluar dan hitungan fisik akhir. | Simpan saldo yang diharapkan, hitungan fisik dan selisih. Tampilkan transaksi digital untuk dicocokkan dengan laporan kanal. Simpan hasil peninjauan selisih oleh supervisor berizin pada outlet itu. [Aturan kas per sesi](../business/BUSINESS-RULES.md#pembayaran-retur-dan-kas-per-sesi-pos) |
| Refund/pencairan | Alasan dan pembayaran asal, tiket/item terkait, saldo/plafon Activity, MFA bagi pengaju payout | Referensi pembayaran/refund/pencairan yang sama, status provider dan alokasi dana yang dapat direkonsiliasi. |

## Adapter provider

| Provider | Tanggung jawab | Bukti kontrak yang dibutuhkan |
| --- | --- | --- |
| Xendit | Instruksi bayar, konfirmasi transaksi, refund, setoran dan pencairan sesuai produk yang disepakati | Cocokkan merchant, order, mata uang, nominal, status, waktu berhasil dan referensi provider. Untuk penjualan tiket, verifikasi bruto dan biaya pemrosesan aktual pada laporan penyedia. Cocokkan dana neto dengan jumlah bagian organizer dan KEMXTRI. Rekonsiliasi outcome tidak pasti. Uji nominal penuh/sebagian, surplus dan refund berulang. |
| Biteship | Validasi area bila didukung, quote, booking, waybill dan tracking per kiriman | Simpan courier/service, expiry, allocation, quote snapshot dan ref provider. Uji tarif kedaluwarsa, pengiriman terbagi, booking retry serta tracking berulang/terbalik. |
| Resend | Email verifikasi/reset, hasil pengajuan, pemberitahuan pembayaran/kiriman dan kode penerimaan | Durable job, versi template, delivery log, deduplikasi, domain pengirim terverifikasi dan SPF/DKIM/DMARC. Uji keterlambatan serta penerbitan ulang kode terlindungi. |

**Kelayakan kanal tiket.** Catat kanal, lingkungan, tanggal, ukuran pesanan teruji, satuan uang, nominal, referensi hasil dan rekonsiliasi. Kanal tiket tunggal memerlukan semua skenario refund tiket tunggal, termasuk sebagian nominal. Kanal yang hanya mendukung satu refund dapat dipakai untuk satu tiket jika lulus. Untuk rombongan, buktikan beberapa refund terpisah terhadap transaksi yang sama pada hari berbeda hingga seluruh jumlah tiket yang hendak ditawarkan. Perubahan jumlah tiket memperbarui opsi dan diperiksa lagi sebelum instruksi dibuka. O-10/O-16 mencakup kapabilitas, versi dan kontrak aktual. [§13.2](../../KEMXTRI.md#132-ticket-marketplace) · [§16](../../KEMXTRI.md#16-external-integrations) · [§23.2](../../KEMXTRI.md#232-daftar-keputusan-terbuka)

**Kelayakan kanal POS.** Sebelum menawarkan kanal digital di outlet, buktikan pembayaran, pengembalian penuh dan beberapa retur sebagian atas baris berbeda ataupun unit dari baris yang sama pada transaksi asal. Uji hasil yang tertunda dan konfirmasi berulang. Cocokkan jumlah serta referensi penjualan dan refund dengan laporan kanal, termasuk refund yang selesai sesudah sesi ditutup. Catat produk, kanal, lingkungan, tanggal dan bukti uji pada O-16. [Uji pembayaran dan retur POS](TEST-AND-UAT-PLAN.md#pembayaran-retur-dan-kas-per-sesi-pos)

**Setoran kekurangan dana refund.** Sebelum pilot, uji bahwa sistem dapat menautkan setiap transfer terverifikasi secara otomatis ke referensi tagihan KEMXTRI, termasuk jika satu tagihan dibayar melalui beberapa transfer. Gunakan referensi transaksi tersendiri untuk tiap transfer. Cocokkan nominal, mata uang, waktu transfer berhasil dan waktu dana tersedia dengan laporan penyedia. Uji konfirmasi berulang, konfirmasi terlambat dan transfer yang referensi tagihannya belum cocok. Produk penyedia serta dukungan kanal ini masih perlu dibuktikan pada O-10/O-16. [Aturan setoran](../business/BUSINESS-RULES.md#pencocokan-setoran-per-tagihan)

### Kanal verifikasi identitas penerbit

Daftar kanal pilot memuat penerbit, negara penerbit jika relevan, jenis dokumen, aplikasi atau portal resmi, tujuan yang dapat diperiksa, serta tanggal dan hasil uji. Bedakan pemeriksaan keaslian identitas digital dari pemeriksaan bukti resmi yang menghubungkan nomor paspor lama dan baru. Petugas menggunakan kanal yang sudah lulus uji untuk tujuan terkait.

Sebelum pemakaian, uji bukti yang valid, bukti yang gagal diverifikasi, dan layanan yang tidak tersedia. Untuk bukti pembaruan paspor, uji juga hasil yang tidak menghubungkan kedua nomor. Daftar kanal aktual dan hasil ujinya masih diperlukan pada O-11. [Aturan loket](../business/BUSINESS-RULES.md#verifikasi-identitas-dan-eskalasi-di-loket)

## Webhook, event dan pemulihan

1. Endpoint webhook usulan adalah `/webhooks/xendit`, `/webhooks/biteship` dan `/webhooks/resend`. Autentikasi mengikuti produk provider yang tervalidasi. Pertahankan byte mentah bila verifikasi membutuhkannya.
2. Validasi identitas event, transaksi dan transisi. Simpan event atau fingerprint stabil secara durable, kemudian kirim acknowledgement sesuai kontrak provider. Satu transaksi provider dapat memicu pengiriman notifikasi berulang. Dua transaksi berreferensi berbeda yang sah sama-sama dicatat.
3. Worker memproses pekerjaan dengan lease dan deduplikasi. Gunakan outbox pada commit keputusan, inbox untuk consumer, dan korelasi antaroperasi. Lakukan panggilan eksternal setelah transaksi database berakhir. Gunakan referensi asal untuk merekonsiliasi timeout.
4. Event umum membawa `event_id`, `event_type` berversi, `occurred_at`, `aggregate_id`, `organizer_id` bila relevan, `correlation_id`, `causation_id` dan `data` minimum. Contoh sumber `commerce.order_confirmed.v1` membawa `order_id`. Identitas pribadi, OTP, nomor rekening dan dataset QR disimpan terpisah.
5. Untuk replay, pertahankan identitas event/operasi. Periksa order/item masih dapat diproduksi sebelum mengonsumsi cadangan UID. Catat refund sekali dan pertahankan hasil yang masih menunggu konfirmasi provider. Pekerjaan gagal dapat ditinjau dan diproses kembali dengan bukti.

[Pengujian kontrak dan UAT](TEST-AND-UAT-PLAN.md) · [§16.4](../../KEMXTRI.md#164-webhooks) · [§17](../../KEMXTRI.md#17-events-workflows-and-reliability)

[Indeks dokumen](../README.md) · [Sumber KEMXTRI 1.1.0-draft.78](../../KEMXTRI.md)
