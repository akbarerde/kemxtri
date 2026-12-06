# Usulan plafon anggaran pilot Fase 01–06

**F01-01 / O-15 · Usulan v4, 5 Desember 2026 · Menunggu pemeriksaan Keuangan dan persetujuan pimpinan.**

Ajukan **satu plafon Rp110.000.000 untuk enam bulan berturut-turut** sejak tanggal mulai anggaran yang dicatat dalam keputusan. Skenario mencakup satu Activity pada bulan kelima dan penyelesaian refund, pencairan, rekonsiliasi serta penutupan pilot pada bulan keenam. [Kebijakan anggaran](BRD.md#anggaran-pilot) · [Lingkup fase](ROADMAP-AND-DECISIONS.md#fase-dan-bukti-keluar) · [Keputusan wawancara 15](ROADMAP-AND-DECISIONS.md#wawancara-kesiapan-implementasi)

## Asumsi volume dan lingkup biaya

- Satu Activity dengan 1.500 peserta. Uji loket dan gate bersamaan selama 30 menit, masing-masing 50 operasi per menit. Ukur hasil pada perangkat petugas. Sedikitnya 1.425 dari 1.500 hasil gate tampil dalam 1 detik dan 1.425 konfirmasi loket dalam 2 detik. Anggarkan simulasi gangguan serta pemulihan maksimal 5 menit dengan nol kehilangan penukaran atau check-in terkonfirmasi. Siapkan empat perangkat loket dan empat perangkat gate sebagai asumsi biaya. [Pengukuran di perangkat](../architecture/TEST-AND-UAT-PLAN.md#pengukuran-di-perangkat)
- Proyeksi pembayaran selama pilot mencakup 750 pesanan tiket dengan rata-rata dua tiket per pesanan, 30 pesanan gelang dan 20 transaksi untuk verifikasi kanal yang diizinkan pada layanan nyata. Gunakan rata-rata Rp200.000 per pembayaran berhasil untuk memperkirakan bruto Rp160.000.000, ditambah 80 percobaan kartu gagal setelah autentikasi/otorisasi, hingga 40 refund dan 20 pencairan dengan bruto pencairan Rp120.000.000. Anggaran memasukkan biaya provider secara bruto. Harga tiket, saldo organizer dan pokok refund dicatat pada rekonsiliasi Activity. Jika KEMXTRI menanggung selisih yang menjadi beban perusahaan, masukkan selisih tersebut dalam proyeksi biaya. [Rekonsiliasi alur pembayaran](../architecture/API-AND-INTEGRATIONS.md#adapter-provider)
- Staging dan produksi memakai database, storage dan kredensial terpisah. Harga infrastruktur menjadi acuan untuk enam bulan penuh. Ukuran server, wilayah data dan konfigurasi akhir mengikuti hasil pengujian serta pemeriksaan Platform dan privasi. Pekerjaan F01-02 dapat memakai lingkungan lokal dan fixture sintetis yang sudah tersedia. Harga Rp1.650 per gelang dalam pembanding tersebut adalah tarif fixture. [Arsitektur deployment](../architecture/ARCHITECTURE.md#penyimpanan-deployment-dan-operasi) · [Pembanding F01-02](TASKS.md#hasil-pembanding-f01-02)
- Proyeksi menggunakan staf tetap, printer, PC Windows, venue dan jaringan dasar yang tersedia bagi pilot. Keuangan dan Operasi perlu memastikan ketersediaan serta alokasi biaya tersebut. Biaya tambahan yang ditanggung KEMXTRI seperti sewa, kontraktor, lembur di luar asumsi dan penggantian gelang atau ongkir dimasukkan saat diketahui.

## Rincian estimasi

Tarif publik diperiksa 5 Desember 2026 sebagai dasar estimasi. Kurs perencanaan **Rp18.000/USD** adalah asumsi dan diganti dengan kurs tagihan atau penawaran yang diperiksa Keuangan. Nominal pada tabel adalah estimasi dari tarif publik atau asumsi internal. Gunakan cadangan untuk pajak yang belum tercakup, selisih kurs, perbedaan tarif kontrak dan kebutuhan tambahan yang telah dihitung ulang.

| Kode · Komponen | Dasar perhitungan dan jenis sumber | Estimasi (Rp) |
| --- | --- | ---: |
| A1 · Penyiapan awal | Satu alokasi internal Rp1.500.000 untuk penyiapan DNS/TLS, migrasi uji dan artefak rilis. | 1.500.000 |
| A2 · Perangkat lapangan | 8 perangkat × 2 hari × Rp200.000. Asumsi sewa perangkat pemindai/PWA dan daya cadangan. | 3.200.000 |
| A3 · Bahan dan cetak gelang | 1.650 unit (1.500 + 10% uji/cadangan) × Rp3.000. Asumsi biaya internal termasuk bahan, cetak dan kemasan bahan uji. | 4.950.000 |
| A4 · Ongkir pilot | 30 pengiriman × Rp60.000. Asumsi untuk pengiriman yang ditanggung KEMXTRI, termasuk jatah pengiriman uji dan penggantian. Ongkir aktual mengikuti rute/paket. | 1.800.000 |
| A5 · Latihan dan uji teknis | 3 sesi × Rp1.000.000. Satu latihan lapangan dan dua sesi beban/gangguan/pemulihan menggunakan generator beban, lingkungan pemulihan sementara dan koneksi cadangan. | 3.000.000 |
| A6 · Petugas tambahan | 12 giliran kerja × Rp350.000, asumsi honor/lembur loket, gate, pemenuhan dan koordinator. | 4.200.000 |
| A7 · Penandatanganan Windows | Satu alokasi Rp2.000.000 untuk sertifikat atau layanan penandatanganan rilis Console dan Studio. Cocokkan dengan hak pakai yang ada. | 2.000.000 |
| **Subtotal awal dan pelaksanaan satu kali** | | **20.650.000** |
| B1 · Komputasi produksi | 6 × (2 node web/Core API USD48 + worker USD24 + load balancer USD12) × kurs. [Droplets](https://www.digitalocean.com/pricing/droplets) · [Load balancer](https://www.digitalocean.com/pricing/load-balancers) | 14.256.000 |
| B2 · PostgreSQL produksi | 6 × (primer Advanced USD130 + standby USD130) × kurs. Acuan Advanced mengikuti ketersediaan standby untuk klaster baru. [Tarif PostgreSQL](https://docs.digitalocean.com/products/databases/postgresql/details/pricing/) | 28.080.000 |
| B3 · Komputasi dan PostgreSQL staging | 6 × (1 node web/API/worker USD48 + PostgreSQL single-node dibulatkan ke USD16) × kurs. [Droplets](https://www.digitalocean.com/pricing/droplets) · [Tarif PostgreSQL](https://docs.digitalocean.com/products/databases/postgresql/details/pricing/) | 6.912.000 |
| B4 · Object storage privat dan backup | 6 × USD10 × kurs. Acuan R2 Standard 300 GB-bulan × USD0,015, ditambah jatah 1 juta operasi tulis (USD4,50) dan 1 juta baca (USD0,36) per bulan. Pembulatan tanpa mengandalkan kuota gratis. [Tarif R2](https://developers.cloudflare.com/r2/pricing/) | 1.080.000 |
| B5 · Email transaksional | 6 × USD20 × kurs. Resend Pro sampai 50.000 email/bulan tanpa batas harian, dengan proyeksi hingga 5.000 email pada bulan puncak. [Tarif Resend](https://resend.com/pricing?product=transactional) | 2.160.000 |
| B6 · Langganan Biteship | 6 × Rp149.000 untuk Grow. Asumsi produksi pada bulan puncak sampai 1.000 permintaan tarif, 300 tracking dan 300 peta. [Tarif Biteship](https://biteship.com/id/harga) | 894.000 |
| B7 · Identitas | 6 × Rp500.000. Alokasi internal sementara untuk penyedia OIDC/MFA atau biaya kanal pembuktian identitas untuk pilot. | 3.000.000 |
| B8 · Perangkat lunak operasi | 6 × Rp500.000. Asumsi untuk log, pemantauan, CI dan perpanjangan domain yang jatuh tempo. Cocokkan dengan langganan dan kuota yang dapat dipakai. | 3.000.000 |
| **Subtotal berjalan tetap** | **Rp9.897.000/bulan × 6** | **59.382.000** |
| C1 · Biaya transaksi Xendit | Kartu domestik Visa/Mastercard/JCB, 800 × (Rp4.000 + Rp2.000) + 2,90% × Rp160.000.000 + 80 × Rp4.000 untuk percobaan gagal setelah autentikasi/otorisasi. [Tarif Xendit](https://www.xendit.co/id/biaya/) · [Kebijakan biaya Xendit](https://help.xendit.co/hc/en-us/articles/59516240127129-Xendit-Pricing-Policy) | 9.760.000 |
| C2 · Pencairan Xendit | 20 × (Rp4.000 + maksimum Rp2.500 atau 1% dari Rp6.000.000). Acuan menghitung 20 pencairan sama besar. [Tarif Xendit](https://www.xendit.co/id/biaya/) | 1.280.000 |
| C3 · Biaya refund | 40 × Rp10.000 sebagai alokasi sementara untuk pemrosesan refund. Biaya pembayaran asal yang ditahan sudah masuk C1. | 400.000 |
| C4 · Selisih minimum Xendit | Rp758.000 pada bulan uji pertama, Rp382.000 saat uji/pembayaran gelang dan Rp210.000 pada penutupan. Perincian per bulan di bawah. [Kebijakan biaya Xendit](https://help.xendit.co/hc/en-us/articles/59516240127129-Xendit-Pricing-Policy) | 1.350.000 |
| **Subtotal berjalan variabel** | | **12.790.000** |
| **Estimasi dasar** | Awal + berjalan tetap + berjalan variabel. | **92.822.000** |
| **Cadangan dalam plafon** | Untuk pajak/kurs, biaya pilot yang baru terverifikasi dan perubahan pemakaian. | **17.178.000** |
| **Plafon yang diusulkan** | **Fase 01–06, enam bulan.** | **110.000.000** |

Xendit mendokumentasikan refund kartu domestik sampai 365 hari, termasuk beberapa refund sebagian atas pembayaran yang sama. QRIS memiliki batas acuan tujuh hari dan dukungan refund sebagian bergantung penerbit, sehingga estimasi dasar menggunakan harga kartu domestik. Sebelum kanal ditawarkan, O-10/O-16 masih perlu membuktikan produk yang dipakai, ukuran pesanan, refund sebagian berulang pada hari berbeda, tenggat dan rekonsiliasi. [Kartu Indonesia](https://docs.xendit.co/id-credit-cards) · [Ketentuan refund QRIS](https://docs.xendit.co/docs/qris) · [Kelayakan kanal tiket](../architecture/API-AND-INTEGRATIONS.md#adapter-provider)

Untuk estimasi saja, C1–C4 mengasumsikan Xendit Payments/Payouts standar dengan satu akun penampung yang diizinkan untuk model ini. Organizer tercantum sebagai penjual. Core mencatat bagian organizer, bagian KEMXTRI serta dana refund per Activity, lalu mengajukan pencairan dari dana tersedia ke rekening terverifikasi organizer sesuai aturan bisnis. Skenario ini belum memiliki konfirmasi kontrak untuk penampungan dana, rekening atau sub-account, split, refund, setoran bertahap dan pencairan. Keuangan dan Integrasi perlu mengonfirmasi produk, alur dana yang diizinkan, serta tarif tertulis yang berlaku untuk akun sebagai dasar persetujuan anggaran. Jika kontrak memerlukan XenPlatform, tarif publik mulai 1 Februari 2027 memuat biaya Rp135.000.000 per bulan per akun induk dan biaya penyiapan Rp180.000.000 jika berlaku. Dalam kasus itu, atau jika diperlukan produk lain, hitung ulang estimasi dan ajukan plafon yang telah diperbarui sebelum persetujuan. [Alur dana dan kemampuan provider](../../KEMXTRI.md#132-ticket-marketplace) · [O-10/O-16](ROADMAP-AND-DECISIONS.md#tindak-lanjut-yang-masih-terbuka) · [Kebijakan tarif XenPlatform](https://help.xendit.co/hc/en-us/articles/62671958518297-XenPlatform-Pricing-Policy)

Minimum publik Xendit adalah Rp900.000 per bulan dengan aktivitas tertagih, dihitung atas biaya yang memenuhi syarat sebelum PPN dan tanpa biaya sengketa. Skenario mengasumsikan akun sudah pernah bertransaksi sebelum pilot. Terapkan pengecualian bulan transaksi pertama jika Keuangan mengonfirmasi akun memenuhi syarat. Skenario mengasumsikan API Payments/Payouts terkini. Jika akun masih menggunakan API lama, cocokkan biaya pemeliharaan Rp4.500.000/bulan yang berlaku dan perbarui proyeksi. Biaya sengketa kartu Rp450.000/kasus memakai cadangan jika terjadi. [Kebijakan biaya Xendit](https://help.xendit.co/hc/en-us/articles/59516240127129-Xendit-Pricing-Policy)

| Bulan · aktivitas | Bayar berhasil / gagal tertagih / refund / pencairan | C1–C3 (Rp) | Selisih minimum (Rp) | Total (Rp) |
| --- | --- | ---: | ---: | ---: |
| 1–2 · persiapan dan sandbox | 0 / 0 / 0 / 0 | 0 | 0 | 0 |
| 3 · uji berbayar | 10 / 1 / 2 / 0 | 142.000 | 758.000 | 900.000 |
| 4 · uji berbayar dan pesanan gelang | 40 / 4 / 3 / 0 | 518.000 | 382.000 | 900.000 |
| 5 · penjualan tiket dan Activity | 750 / 75 / 30 / 10 | 10.090.000 | 0 | 10.090.000 |
| 6 · penyelesaian dan penutupan | 0 / 0 / 5 / 10 | 690.000 | 210.000 | 900.000 |
| **Total** | **800 / 80 / 40 / 20** | **11.440.000** | **1.350.000** | **12.790.000** |

Satu bulan tambahan pada pemakaian tetap yang sama memerlukan Rp9.897.000 sebelum biaya variabel dan pajak. Kenaikan asumsi kurs sebesar Rp1.000/USD menambah Rp2.916.000 selama enam bulan. Simulasi pajak 12% atas seluruh estimasi dasar menambah Rp11.138.640 dan menyisakan Rp6.039.360 dalam plafon. Ini asumsi sensitivitas, sedangkan pajak tiap komponen mengikuti tagihan atau penawaran yang diperiksa Keuangan.

### Biaya permintaan Biteship Testing Mode untuk F03-04

Kebijakan Biteship yang diperbarui 3 Desember 2026 mencantumkan **Rp5 per permintaan Rates API** di Testing Mode. Jika diperlukan, Maps API Rp2 dan Public Tracking API Rp10 per permintaan. Pembuatan order simulasi dan pengambilan tracking dengan ID Biteship bertarif Rp0 di Testing Mode. Biaya per permintaan dicatat terpisah dari langganan Grow (B6) dan ongkir kiriman nyata (A4). [Kebijakan biaya Testing Mode](https://help.biteship.com/hc/id/articles/58286997471513-Kebijakan-Biaya-Mode-Testing) · [F03-04](TASKS.md#f03-04)

**Tambahan biaya uji = (permintaan Rates tertagih × Rp5) + (permintaan Maps tertagih × Rp2) + (permintaan Public Tracking tertagih × Rp10)**, dengan tarif publik sebagai acuan. Contoh sintetis 200 permintaan Rates tertagih tanpa Maps atau Public Tracking menghasilkan Rp1.000. Sebelum uji aktual, Integrasi mencatat jumlah permintaan menurut endpoint, termasuk jatah pengulangan. Keuangan mencocokkan tarif, kuota atau kredit yang berlaku untuk Testing Mode di akun tersebut. Hitung hanya pemakaian yang menambah biaya setelah cakupan akun dikonfirmasi, gunakan tarif akun jika berbeda, dan perhitungkan pajak yang berlaku. Setelah uji disetujui dan dijalankan, cocokkan jumlah tertagih dengan riwayat pemakaian serta debit saldo atau faktur. Jika debit memakai saldo dari top-up yang sudah tercatat dalam anggaran, alokasikan biaya ke uji tanpa mencatat pengeluaran yang sama dua kali.

Akses, jumlah permintaan dan biaya akun belum dikonfirmasi. Saat ini estimasi dasar Rp92.822.000 dan cadangan Rp17.178.000 tetap berlaku sebagai usulan. Sebelum pengeluaran, tambahkan biaya uji yang telah dihitung ke proyeksi dan kurangi cadangan yang tersedia jika total masih muat. Jika total komitmen akan melampaui plafon yang disetujui, ajukan kenaikan dan tunggu persetujuan sebelum membuat komitmen.

## Komitmen berjalan dan penggantian estimasi

Baseline memperlihatkan jalur Hub di VPS dan penggunaan domain, email transaksional serta PC produksi. Dokumen yang tersedia belum memuat faktur, daftar pesanan pembelian, saldo komitmen atau alokasi biaya pilot. Gunakan status **belum diverifikasi** untuk semua komitmen berikut hingga ada bukti. [Baseline deployment Hub](../runbooks/PRODUCTION-DEPLOYMENT.md) · [Lingkungan pilot](../architecture/ARCHITECTURE.md#penyimpanan-deployment-dan-operasi)

| Yang perlu dikonfirmasi | Bukti yang diperlukan dan kaitan dengan estimasi |
| --- | --- |
| VPS Hub, database, backup, DNS dan domain yang sudah berjalan | Tagihan/kontrak, pemilik, tanggal perpanjangan, biaya yang dibebankan ke pilot dan masa Hub/Core berjalan bersamaan. Cocokkan dengan A1, B1–B4, B8. Tambahkan biaya paralel yang masih perlu dibayar. |
| Kontrak penyedia dan alat | Konfirmasi tertulis produk, alur dana dan tarif akun Xendit sesuai O-10/O-16, termasuk pembayaran/refund/payout/setoran, minimum dan riwayat tagihan, penggunaan API lama serta pajak. Cocokkan juga paket/kuota Biteship/Resend, kontrak identitas, biaya pemantauan/CI dan hak pakai penandatanganan dengan A7, B5–B8, C1–C4. |
| Perangkat, cetak, pengiriman, tenaga, dan lokasi | Daftar aset yang dapat digunakan, penawaran atau pesanan pembelian terbuka, alokasi staf/layanan, pihak penanggung biaya, invoice serta nilai belum dibayar. Cocokkan dengan A2–A6 dan catat kebutuhan tambahan. |

Untuk setiap biaya, catat kode tabel atau komponen baru, periode, penyedia/pemilik, pengeluaran yang sudah dibayar, sisa komitmen, estimasi biaya yang masih belum terikat, dan referensi invoice/kontrak/penawaran. Ganti porsi estimasi yang sudah tercakup di pengeluaran atau komitmen dengan angka terverifikasi. Saat pembayaran mengurangi komitmen yang sama, tambah nilai dibayar dan kurangi sisa terikat sebesar pembayaran itu. Proyeksi akhir = dibayar + sisa komitmen + estimasi biaya belum terikat. Keuangan mencocokkan total dan mencatat selisih terhadap usulan.

## Catatan keputusan dan kendali komitmen

| Bukti | Isian saat keputusan diterima |
| --- | --- |
| Pemeriksaan Keuangan | Nama pemeriksa, tanggal/jam WIB, hasil rekonsiliasi biaya dan komitmen, serta tautan atau nomor dokumen pemeriksaan. **Menunggu.** |
| Keputusan pemilik anggaran | Nama/jabatan pimpinan yang ditunjuk, referensi penunjukan, nominal IDR yang disetujui, versi usulan, tanggal mulai dan akhir, tanggal/jam keputusan WIB serta tautan atau nomor keputusan yang dapat diperiksa. **Menunggu.** |
| Pengeluaran dan komitmen baru pertama | Referensi dan tanggal/jam WIB yang direncanakan, kemudian bukti waktu aktual, agar bisa dicocokkan dengan waktu persetujuan. **Menunggu konfirmasi Keuangan.** |
| Revisi bila diperlukan | Alasan, nominal dan periode sebelum serta sesudah revisi, hasil pemeriksaan Keuangan, serta tanggal/jam persetujuan WIB dan referensi keputusan. Catat referensi komitmen pemicu beserta tanggal/jam aktual WIB secara terpisah setelah komitmen dibuat. **Diisi saat ada revisi.** |

Tunggu persetujuan sebelum pengeluaran pertama atau membuat komitmen pilot baru. Sebelum setiap komitmen baru, jumlahkan pengeluaran yang sudah dibayar, sisa komitmen belum dibayar dan usulan baru. Jika total akan melampaui plafon yang disetujui, Operasi dan Platform mengajukan kenaikan melalui Keuangan dan menunggu keputusan pemilik anggaran sebelum membuat komitmen itu. Perpanjangan periode juga memerlukan keputusan pemilik anggaran sebelum komitmen untuk periode tambahan, meski nominal plafon tetap. Gunakan referensi keputusan serta bukti waktu dari catatan di atas untuk UAT. [Prosedur anggaran](../runbooks/STANDARD-OPERATING-PROCEDURES.md#persetujuan-anggaran-pilot) · [Pemeriksaan anggaran pilot](../architecture/TEST-AND-UAT-PLAN.md#pemeriksaan-anggaran-pilot)
