# F05-02 · Bukti kanal pembayaran dan refund tiket

Status **persiapan sintetis**. O-10 dan O-16 untuk pembayaran tiket masih terbuka. Jumlah tiket yang sudah terbukti pada akun KEMXTRI adalah nol untuk semua kanal. Cakupan bukti ini adalah checkout tiket Activity. Bukti pembayaran gelang tercatat pada [F03-05](../business/TASKS.md#f03-05) dan bukti retur POS pada [F08-04](../business/TASKS.md#f08-04).

[F05-02](../business/TASKS.md#f05-02) · [FR-10](../business/PRD.md#fr-10) · [FR-19](../business/PRD.md#fr-19) · [Adapter provider](../architecture/API-AND-INTEGRATIONS.md#adapter-provider) · [O-10/O-16](../business/ROADMAP-AND-DECISIONS.md#tindak-lanjut-yang-masih-terbuka) · [UAT-132–133](../architecture/TEST-AND-UAT-PLAN.md#uat-132)

## Matriks dokumentasi Xendit Indonesia

Dokumentasi resmi diperiksa pada 5 Desember 2026 WIB. Di bawah ini adalah kanal yang ditinjau untuk menyusun skenario. Setiap baris masih memerlukan bukti produk, versi, rekening/sub-account, nominal, masa berlaku refund, dan settlement yang sesuai dengan konfigurasi KEMXTRI.

| Kanal | Refund penuh | Refund sebagian | Refund sebagian berulang | Jendela refund menurut Xendit | Bukti untuk checkout tiket |
| --- | --- | --- | --- | --- | --- |
| CARDS | Ya | Ya | Ya | 365 hari | Belum teruji. Xendit mencantumkan masa berlaku Payment Request 0,166 jam (sekitar 10 menit) dengan pengaturan kedaluwarsa yang tidak tersedia. Kelayakan memerlukan bukti bahwa pembeli mendapat 15 menit penuh sejak instruksi tersedia. [Kanal Cards](https://docs.xendit.co/id-credit-cards) |
| DANA | Ya | Ya | Ya | 30 hari | Belum teruji. Cocokkan alur pembayaran sekali, batas jumlah refund dan settlement aktual. [Kanal DANA](https://docs.xendit.co/docs/dana) |
| SHOPEEPAY | Ya | Ya | Ya | 365 hari | Belum teruji. Cocokkan batas jumlah refund dan settlement aktual. [Kanal ShopeePay](https://docs.xendit.co/docs/shopeepay-e-wallets-id) |
| INDODANA | Ya | Ya | Tidak didukung | 30 hari | Dokumentasi menyebut API lama dan penghentian pada 28 Februari 2027. Belum ada bukti untuk checkout tiket. [Kanal Indodana](https://docs.xendit.co/docs/indodana-paylater) |
| BCA_VIRTUAL_ACCOUNT | Tidak didukung | Tidak didukung | Tidak didukung | — | Kemampuan refund yang didokumentasikan gagal memenuhi skenario tiket tunggal. [Kanal BCA VA](https://docs.xendit.co/docs/bca-virtual-account) |
| QRIS | Bergantung penerbit dan waktu | Bergantung penerbit | Ya pada tingkat kanal, dengan batas penerbit | 7 hari pada tabel kanal | **Uji aktual ditunda.** Tabel penerbit antara lain mengecualikan refund sebagian untuk GoPay pada pembayaran QRIS. [Kanal QRIS](https://docs.xendit.co/docs/qris#limitations) |

Xendit mendokumentasikan calon kontrak Payments API v3 dengan versi `2024-11-11`. Pembuatan pembayaran memakai `POST /v3/payment_requests` dan menyediakan parameter sub-account serta split rule. Refund v3 memakai `POST /v3/refunds` dengan `payment_id` dari pembayaran asal. Setiap refund logis memiliki referensi sendiri. Hasil `PENDING` perlu konfirmasi webhook atau pembacaan berdasarkan `refund_id`. Ringkasan refund yang memakai `payment_request_id` mendeskripsikan kontrak berbeda. Cocokkan produk dan versi dengan adapter F03-05 sebelum memakai salah satu kontrak. [Payment Request](https://docs.xendit.co/apidocs/create-payment-request) · [Refund v3](https://docs.xendit.co/apidocs/create-a-refund) · [Status refund v3](https://docs.xendit.co/apidocs/get-a-refund) · [Ringkasan refund](https://docs.xendit.co/docs/refund-payment-request)

XenPlatform mendokumentasikan pengumpulan dan pengaliran dana antar-akun dengan saldo dan riwayat masing-masing. Halaman biaya memuat tarif standar publik. Transaction Report mencatat transaksi termasuk biaya dan pajak, sedangkan Balance Report menunjukkan pergerakan saldo yang sudah diselesaikan. Cocokkan model rekening penjual, skema split, tarif kontrak, perlakuan biaya refund, waktu dana tersedia dan laporan rekening dalam satu uji rekonsiliasi. [XenPlatform](https://docs.xendit.co/docs/xenplatform-overview) · [Tarif standar](https://www.xendit.co/id/biaya/) · [Laporan Xendit](https://docs.xendit.co/docs/reports-overview)

## Bukti sintetis

Build yang diuji adalah diff lokal berbasis `a4ed0c184d5f4029ad818efce51571356db0e7a8` pada `impl/f05-02`. Penguji Codex menjalankan fixture pada 5 Desember 2026 WIB di Windows 64-bit build 26300, Node.js v26.13.1.

```powershell
node --test docs/fixtures/f05-02-ticket-payments.test.mjs
```

Hasil aktual **18 lulus, 0 gagal**. Pemeriksaan menghitung opsi dari snapshot sintetis saat ditampilkan dan saat instruksi diminta, lalu memeriksa konsistensi skenario refund. Uji kanal, checkout, alokasi reservasi, webhook dan laporan Xendit masih menunggu bukti eksekusi di alur tersebut.

| Skenario | Bukti pada [fixture sintetis](../fixtures/f05-02-ticket-payments.json) |
| --- | --- |
| Penuh dan sebagian pada satu tiket | Untuk setiap kanal sintetis yang layak, pembayaran Rp200.000 dikembalikan penuh. Pembayaran lain Rp210.000 pada kanal yang sama mengembalikan Rp200.000 dan mempertahankan biaya layanan Rp10.000. Masing-masing memakai pembayaran dan refund tersendiri. |
| UAT-132 | Kanal satu refund tersedia untuk satu tiket setelah skenario penuh dan sebagian lulus. Kanal gagal sebagian dan kanal tanpa bukti dikeluarkan. Penambahan VIP menghapus pilihan lama, sehingga instruksi diharapkan tidak terbit. Penarikan kanal rombongan pada jumlah tetap dan jumlah di atas ukuran terbukti masing-masing mengharapkan instruksi tidak terbit, pemberitahuan bagi pembeli dan pelepasan alokasi persiapan. Penurunan ke satu tiket memulihkan pilihan yang layak. |
| UAT-133 | Untuk pembayaran Rp480.000, refund Rp100.000 dan Rp150.000 didanai pada 2 dan 3 Desember. Refund kedua awalnya `PENDING`, kemudian dikonfirmasi. Sebelum dan sesudah pengulangan, jumlah refund tercatat tetap dua, total tetap Rp250.000, dan tiket ketiga tetap sah. Pengulangan mengembalikan ID refund kedua. Kelanjutan pada 4 Desember menguji refund ketiga Rp200.000. Pembayaran rombongan dua tiket memiliki fixture tersendiri. |

## Bukti penerimaan yang tersisa

| Bukti | Data yang dicatat setelah F03-05 dan F05-01 tersedia serta uji terkait diotorisasi |
| --- | --- |
| Produk dan rekening | Kontrak KEMXTRI, versi endpoint dan webhook, lingkungan, kanal aktif, tipe dan referensi tersamar untuk rekening/sub-account, alur dana penjual, aturan split, batas transaksi, jendela refund serta ketersediaan dana. |
| Checkout | Build, tanggal, penguji dan perintah. Jumlah semua tiket dari semua jenis dihitung saat pilihan ditampilkan dan diperiksa lagi oleh Core sebelum instruksi. Buktikan penolakan pilihan kedaluwarsa, pemberitahuan saat opsi kosong dan pelepasan alokasi persiapan. Cocokkan masa berlaku instruksi provider dengan tenggat reservasi 15 menit. |
| Satu tiket | Pembayaran dan refund penuh, serta pembayaran lain dengan refund sebagian. Catat referensi pembayaran, nominal bruto, biaya layanan, mata uang, status dan waktu terverifikasi, hasil refund dan bukti tersamar. |
| Pembayaran surplus | Kirim ulang notifikasi pembayaran dan buktikan bahwa pemenuhan serta pencatatan pembayaran tersebut tetap satu kali. Verifikasi pembayaran sah kedua dengan referensi berbeda. Kedua transaksi tercatat, pesanan tetap dipenuhi sekali, dan pembayaran surplus dikembalikan sekali setelah penyedia mengonfirmasi hasil. [UAT-079](../architecture/TEST-AND-UAT-PLAN.md#uat-079) |
| Rombongan | Untuk setiap ukuran yang akan ditawarkan, siapkan pembayaran tersendiri dan refund per tiket yang didanai pada hari berbeda hingga tiket terakhir. Catat nominal, hubungan tiket dan pembayaran asal, status provider, dan hasil replay termasuk timeout yang belum pasti. Gunakan referensi yang tetap untuk refund yang sama dan rekonsiliasi hasil sebelum pengiriman ulang. |
| Rekonsiliasi aktual | Cocokkan ID internal dengan referensi tersamar pada Transaction Report dan Balance Report. Simpan waktu lunas, waktu dana tersedia, bruto, tarif dan biaya aktual termasuk pajak, dana neto, dan penyesuaian refund. Buktikan dana neto sama dengan bagian organizer ditambah bagian KEMXTRI. Bulatkan total harga tiket setelah diskon untuk bagian organizer sekali per transaksi ke rupiah terdekat, dengan Rp0,50 dibulatkan ke atas. Bebankan biaya pemrosesan ke KEMXTRI termasuk saat bagiannya negatif. Catat perbedaan hasil sandbox dan produksi beserta alasannya. [Aturan pembagian dana](../business/BUSINESS-RULES.md#bagian-penjualan-tiket-per-transaksi) |
