# BRD KEMXTRI

Business Requirements Document untuk pemilik produk, organizer, keuangan, produksi dan operasi venue. Keputusan bisnis yang perlu didukung pilot adalah apakah penjualan tiket berbayar dapat dibuka sampai peserta benar-benar dapat masuk dan dana dapat dipertanggungjawabkan per Activity.

## Masalah dan hasil yang diharapkan

Satu pembelian dapat melibatkan pembeli, beberapa peserta, organizer sebagai penjual, KEMXTRI sebagai penyedia layanan, dan petugas berbeda pada produksi, loket serta gate. Mereka memerlukan jawaban yang konsisten tentang siapa yang berhak menerima gelang, siapa yang boleh masuk, dan kepada siapa dana harus dikembalikan. Bukti berpindah dari pesanan dan pembayaran ke manifest produksi, penerimaan, penukaran dan catatan gate. [§1](../../KEMXTRI.md#1-vision-and-scope) · [§13.1](../../KEMXTRI.md#131-common-credential-and-entitlement-model) · [§13.2](../../KEMXTRI.md#132-ticket-marketplace)

## Cakupan dan batas rilis

| Cakupan | Hasil yang harus dapat digunakan |
| --- | --- |
| Pilot online, Fase 01–02 | Akun pembeli, konteks organizer, verifikasi, banding dan publikasi Activity yang disetujui. |
| Pilot online, Fase 03–04 | Organizer dapat memesan, menyetujui cetak, menerima seluruh item layak dan mengaktifkan gelang. |
| Pilot online, Fase 05–06 | Pembeli memperoleh tiket bernama. Pemegang terverifikasi menukar tiket dan masuk. Organizer dan keuangan dapat merekonsiliasi penjualan, refund, setoran dan pencairan. |
| Sesudah pilot | Benefit pada Fase 07, POS pada Fase 08, operasi offline, reporting dan otomasi lanjutan pada Fase 09. |

Urutan fase, dependensi dan bukti kelulusan dirinci dalam [roadmap dan keputusan](ROADMAP-AND-DECISIONS.md#fase-dan-bukti-keluar).

## Pihak yang berkepentingan

| Pihak | Tanggung jawab dan kepentingan bisnis |
| --- | --- |
| Pembeli | Memilih penawaran, memberi data setiap peserta, membayar, menerima tiket dan pemberitahuan refund. |
| Ticket Holder | Satu orang teridentifikasi per tiket. Membuktikan identitas di loket dan memakai gelang yang masih terikat untuk hak miliknya. |
| Pemilik dan tim organizer | Menjadi penjual tiket, mengelola kuota, persiapan stok dan penerima pesanan, menunjuk petugas, mencatat waktu aktual, serta mendanai kewajiban per Activity. |
| Verifikasi dan petugas sengketa KEMXTRI | Menilai pengajuan dan banding, menelusuri masalah serta memutus penundaan penghapusan sesuai penugasan. |
| Produksi dan pemenuhan KEMXTRI | Menjaga kesesuaian pratinjau dengan cetakan, ketertelusuran UID, bukti kiriman dan penggantian. |
| Petugas loket, gate dan supervisor | Menjaga stok siap tukar, menjalankan verifikasi dan mencatat konsumsi hak pada scope penugasan. |
| Tim keuangan dan integrasi | Merekonsiliasi transaksi dan surplus, ketersediaan dana, kewajiban refund, pencairan, dan setoran. |
| Operasi platform | Membuktikan layanan online tetap memenuhi sasaran respons, durabilitas dan pemulihan. |

## Kebutuhan bisnis dan ukuran penerimaan

<a id="br-01"></a>

### BR-01 · Organizer yang dapat dipercaya

Pengguna dapat membeli dengan akun yang sama dan mengelola beberapa organizer secara terisolasi. Publikasi, penjualan dan pembayaran gelang terbuka setelah persetujuan.

**Bukti penerimaan.** Verifikasi setiap putaran dalam tiga hari kerja. Banding sekali, dengan petugas lain. Reproduksi dua organizer dengan status berbeda pada akun yang sama.

[FR-01](PRD.md#fr-01) · [FR-02](PRD.md#fr-02) · [FR-03](PRD.md#fr-03)

<a id="br-02"></a>

### BR-02 · Pesanan gelang sampai stok layak

Organizer mengetahui revisi yang akan dicetak, biaya yang disetujui dan unit yang benar-benar siap digunakan. Tim produksi dapat menelusuri unit serta mengganti unit bermasalah.

**Bukti penerimaan.** Cocokkan pratinjau, manifest, unit, kiriman dan penerimaan lengkap. Setiap pesanan dikonfirmasi sekali dan setiap kekurangan atau penggantian dapat ditelusuri.

[FR-04](PRD.md#fr-04) · [FR-05](PRD.md#fr-05) · [FR-06](PRD.md#fr-06) · [FR-07](PRD.md#fr-07) · [FR-08](PRD.md#fr-08) · [FR-09](PRD.md#fr-09)

<a id="br-03"></a>

### BR-03 · Tiket atas nama dan penjualan rombongan

Pembeli rombongan dapat membayar bagi beberapa peserta. Penjual dan penggunaan kuota jelas. Satu peserta hanya memiliki satu klaim aktif dalam Activity yang sama.

**Bukti penerimaan.** Reservasi kuota dan identitas serentak hanya berhasil sekali per identitas. Terbit seluruh pesanan atau selesaikan refund sesuai kondisi. Setiap e-ticket mempunyai nomor penerbitan unik dalam Activity.

[FR-10](PRD.md#fr-10) · [FR-11](PRD.md#fr-11) · [FR-12](PRD.md#fr-12)

<a id="br-04"></a>

### BR-04 · Akses venue yang dapat dipertanggungjawabkan

Orang yang sama menukar satu tiket dengan satu gelang aktif. Hak masuk dan zona mengikuti tiket meskipun gelang diganti.

**Bukti penerimaan.** Check-in serentak di dua gate memakai satu hak. Koreksi hanya oleh supervisor gate yang tepat saat peserta belum lewat. Rekam penggantian tanpa menggandakan akses.

[FR-13](PRD.md#fr-13) · [FR-14](PRD.md#fr-14) · [FR-15](PRD.md#fr-15)

<a id="br-05"></a>

### BR-05 · Dana organizer dan hak pengembalian

Pembeli dapat mengetahui nominal serta status refund. Organizer memperoleh harga tiket setelah diskon per Activity dan menutup kekurangan dana refund. KEMXTRI menanggung biaya pemrosesan pembayaran, termasuk jika biaya tersebut melebihi biaya layanan yang diterima. [Aturan pembagian hasil](BUSINESS-RULES.md#bagian-penjualan-tiket-per-transaksi)

**Bukti penerimaan.** Rekonsiliasi pembayaran, surplus, dana tersedia, refund dan pencairan. Periksa plafon 30%, antrean refund dan tenggat setoran satu hari kerja. Organizer dapat melunasi satu tagihan kekurangan dengan beberapa transfer dan melihat sisa yang masih harus disetor. Tim Keuangan KEMXTRI menangani selisih serta sengketa setoran. [Aturan setoran](BUSINESS-RULES.md#pencocokan-setoran-per-tagihan)

[FR-16](PRD.md#fr-16) · [FR-17](PRD.md#fr-17) · [FR-18](PRD.md#fr-18) · [FR-19](PRD.md#fr-19)

<a id="br-06"></a>

### BR-06 · Privasi dan audit identitas

Petugas melihat data minimum untuk tugasnya. Peserta dapat membuktikan identitas atau memperbarui paspor tanpa menyerahkan salinan ke loket.

Pembeli dapat membedakan peserta dalam pesanannya menggunakan nama dan maksimal empat karakter terakhir nomor identitas. Organizer dapat menemukan peserta melalui referensi e-ticket pada daftar Activity. Organizer, pembeli dan Ticket Holder memperoleh penjelasan tentang tujuan pemrosesan, akses dan cara meminta koreksi. [Tampilan data dan pemberitahuan](../security/SECURITY-AND-PRIVACY.md#tampilan-data-dan-pemberitahuan-pilot)

**Bukti penerimaan.** Petugas loket menyelesaikan pemeriksaan standar melalui dokumen asli atau kanal resmi yang telah diuji. Petugas KEMXTRI yang ditugaskan menindaklanjuti bukti yang belum terverifikasi atau perbedaan data di luar prosedur koreksi. Uji penghapusan nomor lengkap dan retensi catatan 30 hari. Penundaan harus memiliki kasus, tiket, jenis data, petugas dan alasan. [Aturan pemeriksaan di loket](BUSINESS-RULES.md#verifikasi-identitas-dan-eskalasi-di-loket)

Pada pilot, gunakan masa simpan per kategori untuk salinan kerja verifikasi, profil pembeli yang akunnya ditutup, rekening yang dinonaktifkan, ekspor produksi yang dapat dibuat ulang, log teknis tersamar dan cadangan terenkripsi. Tim Keuangan dan Privasi mengonfirmasi jadwal arsip transaksi dan pajak sebelum pilot. [Masa simpan data operasional](../security/SECURITY-AND-PRIVACY.md#masa-simpan-data-operasional-pilot)

[FR-20](PRD.md#fr-20)

<a id="br-07"></a>

### BR-07 · Keandalan saat pintu dibuka

Loket serta gate memperoleh keputusan Core dengan kecepatan yang dapat diukur dan dapat melanjutkan layanan setelah gangguan.

**Bukti penerimaan.** 1.500 peserta dalam 30 menit per Activity, dengan sasaran respons terpisah. Pulih maksimal 5 menit dan nol kehilangan penukaran/check-in yang dikonfirmasi.

[NFR-01](PRD.md#nfr-01) · [NFR-02](PRD.md#nfr-02)

<a id="br-08"></a>

### BR-08 · Pengembangan sesudah pilot

Hak tiket dan registry dapat digunakan untuk benefit, POS, serta operasi lanjutan ketika kebijakan masing-masing siap.

Pada Fase 08, organizer memiliki katalog barang POS dan menetapkan harga dasar yang sama untuk produk yang sama di seluruh outlet suatu Activity. Harga menu mencakup pajak dan biaya layanan wajib. Pelanggan mendapat satu promo terbesar yang berlaku per barang dan dapat mencocokkan diskon, pajak, biaya serta total pada struk. Setiap outlet bertanggung jawab atas stok fisiknya. Penjualan mengurangi stok di lokasi tempat barang dijual. [Aturan katalog dan stok](BUSINESS-RULES.md#katalog-harga-dasar-dan-stok-pos) · [Harga menu dan struk](BUSINESS-RULES.md#harga-menu-promo-dan-struk-pos)

Pelanggan membayar dengan satu metode per struk dan dapat mengembalikan barang di outlet asal senilai pembayaran sebenarnya. Supervisor outlet menyetujui retur. Kasir mempertanggungjawabkan uang fisik tiap sesi dan mencocokkan transaksi digital dengan laporan kanal. [Pembayaran, retur dan kas outlet](BUSINESS-RULES.md#pembayaran-retur-dan-kas-per-sesi-pos)

Pada Fase 09, kasir di outlet yang ditugaskan dapat menyiapkan keranjang selama koneksi terputus. Penyerahan gelang, akses, pemakaian benefit, pembayaran dan retur menunggu konfirmasi online Core agar dua perangkat yang terputus tidak dapat memakai hak atau menjual stok yang sama. [Aturan saat koneksi terputus](BUSINESS-RULES.md#operasi-saat-koneksi-terputus-pada-fase-09)

Saat perangkat tersambung, peserta dapat langsung memperoleh hasil yang sudah tercatat di Core. Jika peserta menyanggah hasilnya, supervisor berwenang di titik tempat tindakan asal terjadi memeriksa kejadian. [Rekonsiliasi dan sengketa](BUSINESS-RULES.md#rekonsiliasi-dan-sengketa-setelah-koneksi-pulih)

**Bukti penerimaan.** Uji konsumsi benefit, rekonsiliasi penjualan dan retur per sesi, serta pemulihan hasil Core tanpa pemakaian hak berulang. Pada sengketa gate, telusuri keputusan supervisor dan setiap koreksi sampai ke check-in asal.

[FR-21](PRD.md#fr-21) · [FR-22](PRD.md#fr-22) · [FR-23](PRD.md#fr-23)

## Keputusan komersial yang memengaruhi pilot

- Kuota penjualan mengikuti Activity dan jenis tiket. Stok fisik dipantau tersendiri. Loket dapat dibuka dengan stok lebih sedikit selama masih ada unit layak untuk ditukar. [§13.2](../../KEMXTRI.md#132-ticket-marketplace)
- KEMXTRI menanggung biaya gelang serta ongkir untuk kekurangan atau kerusakan sebelum penerimaan yang disetujui tim pemenuhan. Jika stok yang sudah diterima layak rusak saat disimpan sebelum ditautkan ke e-ticket, organizer menanggung gelang pengganti dan 100% ongkir tambahan aktual. Untuk kiriman gabungan, biayanya hanya kenaikan ongkir. [Aturan ongkir pengganti](BUSINESS-RULES.md#ongkir-penggantian-stok-rusak)
- Refund sukarela yang memenuhi syarat dan pembatalan sebelum mulai mengembalikan harga tiket setelah diskon. Biaya layanan tetap ditahan. Pembayaran pesanan yang gagal dipenuhi karena alokasi setelah pelunasan dilepas dikembalikan penuh termasuk biaya layanan sesuai alurnya. [§13.2](../../KEMXTRI.md#132-ticket-marketplace)
- Waktu aktual, saldo yang telah tersedia dan kewajiban refund menentukan pencairan per Activity. Selisih pendanaan tetap kewajiban organizer dan ditelusuri oleh keuangan. [§11](../../KEMXTRI.md#11-activity-management) · [§16.1](../../KEMXTRI.md#161-xendit)

## Anggaran pilot

Fase 01–06 menggunakan **satu plafon total dalam rupiah**. Operasi dan Platform menyusun estimasi biaya awal dan biaya berjalan selama pilot. Estimasi mencakup lingkungan uji dan produksi, layanan penyedia, uji beban 1.500 peserta dalam 30 menit serta uji pemulihan maksimal 5 menit.

Keuangan KEMXTRI memeriksa estimasi. Pimpinan KEMXTRI yang ditunjuk sebagai pemilik anggaran menyetujui nominal plafon sebelum pengeluaran pertama. Setelah itu tim dapat membuat komitmen biaya selama totalnya masih dalam plafon. Jika komitmen berikutnya akan melampaui plafon, Operasi dan Platform mengajukan kenaikan melalui Keuangan dan menunggu persetujuan pemilik anggaran sebelum membuat komitmen tersebut.

Usulan O-15 untuk Fase 01–06 adalah **Rp110.000.000 selama enam bulan**. Keuangan masih perlu memeriksa biaya dan komitmen aktual. Catat keputusan pimpinan yang ditunjuk pada lembar usulan sebelum pengeluaran pertama. [Usulan dan catatan keputusan](PILOT-BUDGET.md) · [Prosedur anggaran](../runbooks/STANDARD-OPERATING-PROCEDURES.md#persetujuan-anggaran-pilot) · [Bukti penerimaan](../architecture/TEST-AND-UAT-PLAN.md#pemeriksaan-anggaran-pilot)

## Dependensi dan ukuran keberhasilan

Pilot memerlukan hasil verifikasi kontrak kanal per ukuran pesanan, fixture cetak pada mesin yang dipakai, penyelesaian keputusan privasi sebelum pengumpulan data nyata, serta bukti uji perangkat saat loket dan gate sama-sama sibuk. Catat persetujuan nominal anggaran dan hasil uji beban serta pemulihan pada O-15. Sumber menetapkan ukuran layanan dan penerimaan operasional. Proyeksi pendapatan dan target adopsi memerlukan data bisnis tersendiri. [§20](../../KEMXTRI.md#20-infrastructure-and-deployment) · [§21.2](../../KEMXTRI.md#212-testing-strategy) · [§23.2](../../KEMXTRI.md#232-daftar-keputusan-terbuka)

[Indeks dokumen](../README.md) · [Sumber KEMXTRI 1.1.0-draft.78](../../KEMXTRI.md)
