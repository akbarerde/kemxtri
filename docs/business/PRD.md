# PRD KEMXTRI

Product Requirements Document untuk tim produk, desain, engineering, operasi dan QA. Kebutuhan berikut menerjemahkan keputusan rilis pertama ke perilaku yang dapat diamati pembeli, pemegang tiket, organizer dan petugas.

## Batas produk

Pilot online berakhir di Fase 06. Pembeli memakai Main dan Auth, organizer mengelola Activity dan pesanan lewat Organizer, petugas loket/gate memakai Team, dan staf internal bekerja melalui Console atau Studio. Fase 07–09 mempunyai kriteria keluar tersendiri. [§1](../../KEMXTRI.md#1-vision-and-scope) · [§3](../../KEMXTRI.md#3-application-ecosystem) · [§22](../../KEMXTRI.md#22-implementation-roadmap-and-acceptance-criteria)

## Perjalanan pengguna

| Perjalanan | Apa yang perlu ditampilkan atau dilakukan | Kondisi yang harus terlihat |
| --- | --- | --- |
| Organizer memulai penjualan | Buat profil dan Activity privat, ajukan verifikasi, lalu tinjau dan publikasikan Activity. | Status, tenggat putaran, alasan perbaikan/penolakan, hasil banding. |
| Organizer memesan gelang | Tampilkan pratinjau per item, harga, ongkir dan total. Setelah lunas, tampilkan produksi dan tiap kiriman. | Selisih tarif, kapasitas UID, pembatalan, kekurangan, penerima yang ditunjuk dan kesiapan aktivasi. |
| Pembeli memesan tiket | Tampilkan organizer sebagai penjual, syarat yang dibeli, masukkan satu peserta per tiket dan pilih kanal yang layak. | Tenggat pembayaran, menunggu penerbitan, tiket terbit atau refund per pesanan/tiket sesuai sebab. |
| Peserta datang | Tunjukkan e-ticket dan identitas di loket. Terima gelang dan gunakan di gate masuk atau zona. | Stok, verifikasi, penahanan, alasan penolakan dan status menunggu konfirmasi online. |
| Organizer menyelesaikan Activity | Catat mulai dan selesai aktual, atau pembatalan/penghentian. | Kewajiban refund per tiket, saldo tersedia, plafon pencairan dan setoran yang belum terpenuhi. |

## Kebutuhan dan penerimaan

Nomor FR dan NFR digunakan untuk penelusuran di paket ini. Rincian perhitungan dan cabang keputusan tersedia dalam [aturan bisnis](BUSINESS-RULES.md). Seluruh contoh uji memiliki ID dan tautan kembali ke kebutuhan utama di [rencana UAT](../architecture/TEST-AND-UAT-PLAN.md).

<a id="fr-01"></a>

### FR-01 · Akun, tenant dan izin

Pembeli masuk melalui Main. Pengguna yang mengelola beberapa organizer memilih konteks kerja dan peran yang sesuai.

**Penerimaan.** Core memeriksa membership, kepemilikan resource dan assignment pada setiap tindakan. Persetujuan sebuah organizer hanya membuka akses tenant itu. MFA berlaku bagi seluruh staf Console/Studio dan pengguna organizer yang dapat mengubah rekening tujuan atau mengajukan pencairan.

Pada pilot, pengguna login melalui layanan OIDC yang di-host sendiri oleh KEMXTRI di Indonesia. Pembeli di Main diminta login ulang setelah 7 hari. Di Organizer, Team, Console dan Studio, sesi kerja memerlukan login ulang ketika batas 8 jam atau 30 menit tanpa aktivitas pengguna tercapai lebih dahulu. [Uji batas sesi pilot](../architecture/TEST-AND-UAT-PLAN.md#batas-sesi-pilot)

Pengguna yang wajib MFA mendaftarkan passkey dengan PIN atau biometrik perangkat dan passkey cadangan pada perangkat lain atau kunci keamanan. Jika seluruh faktor hilang, akses sensitif baru dapat digunakan setelah petugas KEMXTRI memverifikasi pemilik akun, mencabut sesi dan faktor lama, serta pengguna mendaftarkan kembali MFA. [Uji MFA dan pemulihan akun](../architecture/TEST-AND-UAT-PLAN.md#mfa-dan-pemulihan-akun-pilot)

Fase 01–02 · [BR-01](BRD.md#br-01) · [§9.1](../../KEMXTRI.md#91-identity-model) · [§9.2](../../KEMXTRI.md#92-authorization) · [§9.3](../../KEMXTRI.md#93-login-and-sso)

**Skenario UAT (2).** [UAT-001](../architecture/TEST-AND-UAT-PLAN.md#uat-001) · [UAT-004](../architecture/TEST-AND-UAT-PLAN.md#uat-004)

<a id="fr-02"></a>

### FR-02 · Verifikasi organizer dan banding

Pemilik mengajukan profil Personal atau Organization, melihat status, tenggat dan alasan, kemudian dapat memperbaiki berkas atau mengajukan banding.

Saat pengajuan, jelaskan tujuan penggunaan data usaha, pajak dan rekening, pihak yang dapat mengaksesnya, serta cara mengajukan perbaikan. Ringkasan organizer menyamarkan nomor rekening dan NPWP. [Tampilan dan pemberitahuan pilot](../security/SECURITY-AND-PRIVACY.md#tampilan-data-dan-pemberitahuan-pilot)

| Jenis organizer | Isian wajib saat pengajuan | Lampiran wajib sejak pengajuan |
| --- | --- | --- |
| Personal | Nama lengkap, email, jenis dan nomor identitas, alamat lengkap, NPWP pribadi dan rekening bank. | Bukti identitas pemohon, bukti rekening atas nama pemohon dan bukti NPWP pribadi. |
| Organization | Nama perusahaan, email, NIB, alamat lengkap, nomor telepon perusahaan, NPWP badan, identitas penanggung jawab dan rekening bank. | Dokumen NIB, bukti identitas penanggung jawab, bukti rekening atas nama perusahaan dan bukti NPWP badan. |

Email akun terverifikasi dapat digunakan kembali. “Nomor telepon perusahaan” memperjelas label “Nomor Perusahaan” pada blueprint. Jika isian atau lampiran wajib masih kurang, pengajuan tetap dalam draf. Core mencatat waktu pengajuan lengkap saat dikirim dan memulai tenggat peninjauan. Petugas kemudian memeriksa kesesuaian bukti. [Uji kelengkapan pengajuan](../architecture/TEST-AND-UAT-PLAN.md#kelengkapan-pengajuan-organizer)

**Penerimaan.** Setiap pengajuan/perbaikan lengkap mendapat tenggat hari kerja ketiga berikutnya pada jam pengiriman dalam WIB, termasuk untuk pengiriman di luar jam layanan. Lewat tenggat memicu alert. Satu banding lengkap per pengajuan ditangani petugas berbeda dalam tiga hari kerja dengan kalender yang sama. Selama ditinjau, pemilik hanya menyiapkan draf privat untuk organizer itu. [Kalender kerja pilot](BUSINESS-RULES.md#kalender-kerja-pilot)

Fase 02 · [BR-01](BRD.md#br-01) · [§10.1](../../KEMXTRI.md#101-pendaftaran-pembeli-dan-pengajuan-organizer) · [§10.2](../../KEMXTRI.md#102-state-machine-and-sla)

**Skenario UAT (2).** [UAT-002](../architecture/TEST-AND-UAT-PLAN.md#uat-002) · [UAT-003](../architecture/TEST-AND-UAT-PLAN.md#uat-003)

<a id="fr-03"></a>

### FR-03 · Publikasi dan waktu aktual Activity

Organizer yang disetujui memublikasikan Activity. Petugas yang ditugaskan mencatat saat kegiatan benar-benar dimulai dan selesai.

**Penerimaan.** Sebelum tiket dijual, waktu mulai terjadwal dan zona waktu tersedia. Tindakan mulai/selesai tercatat satu kali dengan petugas dan waktu. Waktu aktual membedakan pembatalan sebelum mulai dari penghentian setelah mulai. Plafon pencairan normal berubah setelah konfirmasi selesai.

Fase 02, 05 · [BR-01](BRD.md#br-01) · [§11](../../KEMXTRI.md#11-activity-management) · [§13.2](../../KEMXTRI.md#132-ticket-marketplace) · [§16.1](../../KEMXTRI.md#161-xendit)

**Skenario UAT (4).** [UAT-109](../architecture/TEST-AND-UAT-PLAN.md#uat-109) · [UAT-110](../architecture/TEST-AND-UAT-PLAN.md#uat-110) · [UAT-113](../architecture/TEST-AND-UAT-PLAN.md#uat-113) · [UAT-115](../architecture/TEST-AND-UAT-PLAN.md#uat-115)

<a id="fr-04"></a>

### FR-04 · Konfigurasi dan persetujuan desain gelang

Organizer memilih gelang kertas (Art Paper, LMO atau Tyvek) atau kain (Polyester, Satin atau Tissue), lalu mengatur fitur sesuai varian. Prefix opsional menerima hingga empat karakter alfanumerik ASCII. Huruf kecil menjadi kapital sebelum organizer menyetujui pratinjau. Bagian angka memakai nol di depan sesuai lebar yang dipilih, maksimal enam digit untuk nomor cetak dan sepuluh digit untuk UID QR. [Aturan penomoran](BUSINESS-RULES.md#penomoran-gelang)

**Penerimaan.** Checkout menyimpan harga, revisi template/desain, dan hash aset. Uji batas digit serta kapasitas sebelum tagihan. Perubahan tampilan untuk produksi membutuhkan pratinjau dan persetujuan baru. Ekspor dan cetak ulang merujuk revisi yang disetujui.

Fase 03–04 · [BR-02](BRD.md#br-02) · [§12.1](../../KEMXTRI.md#121-product-catalog) · [§12.3](../../KEMXTRI.md#123-design-editor-document-model) · [§12.5](../../KEMXTRI.md#125-production-package-and-csv)

**Skenario UAT (1).** [UAT-023](../architecture/TEST-AND-UAT-PLAN.md#uat-023)

<a id="fr-05"></a>

### FR-05 · Checkout gelang, tarif dan kapasitas UID

Organizer membayar pesanan multivariannya setelah melihat harga dan ongkir yang berlaku. Sistem menilai waktu keberhasilan bayar menurut penyedia.

**Penerimaan.** Sebelum tagihan diterbitkan, seluruh kapasitas UID yang diperlukan harus tersedia. Jika sudah lunas tepat waktu dan notifikasi terlambat, gunakan harga/ongkir asal lalu pulihkan seluruh cadangan yang sudah dilepas. Setelah pelunasan lewat tenggat, periksa kapasitas QR lebih dahulu. Kekurangan satu ruang saat pemeriksaan setelah pembayaran menutup pesanan dengan nol UID dan satu refund penuh termasuk ongkir. Untuk pesanan tanpa QR atau ketika seluruh kapasitas cukup, terapkan perbandingan tarif per komponen yang berlaku untuk waktu pelunasan.

Fase 03 · [BR-02](BRD.md#br-02) · [§12.2](../../KEMXTRI.md#122-order-flow) · [§12.4](../../KEMXTRI.md#124-number-and-uid-generation)

**Skenario UAT (17).** [UAT-005](../architecture/TEST-AND-UAT-PLAN.md#uat-005) · [UAT-006](../architecture/TEST-AND-UAT-PLAN.md#uat-006) · [UAT-007](../architecture/TEST-AND-UAT-PLAN.md#uat-007) · [UAT-008](../architecture/TEST-AND-UAT-PLAN.md#uat-008) · [UAT-009](../architecture/TEST-AND-UAT-PLAN.md#uat-009) · [UAT-010](../architecture/TEST-AND-UAT-PLAN.md#uat-010) · [UAT-011](../architecture/TEST-AND-UAT-PLAN.md#uat-011) · [UAT-012](../architecture/TEST-AND-UAT-PLAN.md#uat-012) · [UAT-013](../architecture/TEST-AND-UAT-PLAN.md#uat-013) · [UAT-014](../architecture/TEST-AND-UAT-PLAN.md#uat-014) · [UAT-016](../architecture/TEST-AND-UAT-PLAN.md#uat-016) · [UAT-017](../architecture/TEST-AND-UAT-PLAN.md#uat-017) · [UAT-018](../architecture/TEST-AND-UAT-PLAN.md#uat-018) · [UAT-019](../architecture/TEST-AND-UAT-PLAN.md#uat-019) · [UAT-020](../architecture/TEST-AND-UAT-PLAN.md#uat-020) · [UAT-021](../architecture/TEST-AND-UAT-PLAN.md#uat-021) · [UAT-022](../architecture/TEST-AND-UAT-PLAN.md#uat-022)

<a id="fr-06"></a>

### FR-06 · Pembatalan pesanan atau item gelang

Organizer dapat membatalkan pesanan sebelum pekerjaan fisik pertama dimulai, atau kuantitas penuh satu item yang belum mulai diproduksi.

**Penerimaan.** Periksa transisi IN_PRODUCTION dan pembatalan dalam kendali konkurensi yang sama. Refund penuh seluruh pesanan termasuk ongkir. Untuk item, hitung sisa harga item dan penurunan ongkir yang masih terutang setelah alokasi sebelumnya. Worker yang terlambat melewati item batal.

Fase 03–04 · [BR-02](BRD.md#br-02) · [§12.2](../../KEMXTRI.md#122-order-flow) · [§12.6](../../KEMXTRI.md#126-independent-state-machines)

**Skenario UAT (11).** [UAT-015](../architecture/TEST-AND-UAT-PLAN.md#uat-015) · [UAT-024](../architecture/TEST-AND-UAT-PLAN.md#uat-024) · [UAT-025](../architecture/TEST-AND-UAT-PLAN.md#uat-025) · [UAT-026](../architecture/TEST-AND-UAT-PLAN.md#uat-026) · [UAT-027](../architecture/TEST-AND-UAT-PLAN.md#uat-027) · [UAT-028](../architecture/TEST-AND-UAT-PLAN.md#uat-028) · [UAT-029](../architecture/TEST-AND-UAT-PLAN.md#uat-029) · [UAT-030](../architecture/TEST-AND-UAT-PLAN.md#uat-030) · [UAT-031](../architecture/TEST-AND-UAT-PLAN.md#uat-031) · [UAT-032](../architecture/TEST-AND-UAT-PLAN.md#uat-032) · [UAT-033](../architecture/TEST-AND-UAT-PLAN.md#uat-033)

<a id="fr-07"></a>

### FR-07 · Batch, cetak dan kendali mutu

Tim produksi menyiapkan paket cetak yang cocok dengan persetujuan dan menelusuri setiap unit sampai hasil QC.

Nomor cetak unik dalam satu item pesanan. Pemecahan item ke beberapa batch meneruskan urutan. Item lain boleh menggunakan rentang yang sama. Untuk gelang ber-QR, kode pindai lengkap hanya merujuk ke satu unit di seluruh KEMXTRI. [Uji penomoran per item](../architecture/TEST-AND-UAT-PLAN.md#penomoran-gelang-per-item)

Console digunakan untuk meninjau pesanan dan memantau pengiriman. Di Studio, operator mencetak batch dan petugas lain yang memiliki izin QC memeriksa gelang fisik serta mencatat keputusan untuk batch itu. Core memeriksa izin dan identitas pelulus terhadap operator cetak batch. Setelah lulus, hasil tersedia di Console dan tim pemenuhan dapat mengalokasikan batch ke kiriman. [Uji kewenangan QC](../architecture/TEST-AND-UAT-PLAN.md#kelulusan-qc-batch)

**Penerimaan.** Jumlah baris CSV sama dengan jumlah unit batch. Ekspor ulang mempertahankan nomor, UID dan urutan. Pada cacat sebelum pengiriman, UID yang sama boleh dicetak ulang setelah unit cacat dimusnahkan dan dicatat. Jika keberadaan unit belum pasti, cabut UID dan terbitkan pengganti baru.

Fase 04 · [BR-02](BRD.md#br-02) · [§12.3](../../KEMXTRI.md#123-design-editor-document-model) · [§12.4](../../KEMXTRI.md#124-number-and-uid-generation) · [§12.5](../../KEMXTRI.md#125-production-package-and-csv) · [§12.6](../../KEMXTRI.md#126-independent-state-machines)

**Skenario UAT (1).** [UAT-034](../architecture/TEST-AND-UAT-PLAN.md#uat-034)

<a id="fr-08"></a>

### FR-08 · Pengiriman, penerimaan dan selisih

Penerima memeriksa setiap kiriman per item. Tim pemenuhan menyelidiki kekurangan atau kerusakan dan menyetujui jumlah susulan.

**Penerimaan.** Catat kuantitas fisik dan layak. Cocokkan hasil pindai UID unik dengan manifest kiriman. Kurangi unit pengganti yang sudah dijadwalkan atau dalam perjalanan. Saat penggantian unit yang hilang atau rusak dalam pengiriman disetujui, cabut UID lama. KEMXTRI menanggung biaya gelang dan ongkir untuk kasus sebelum penerimaan tersebut.

Jika stok yang sudah diterima layak rusak saat disimpan organizer sebelum terikat ke e-ticket, keluarkan unit dari stok siap tukar. Organizer menanggung harga gelang pengganti serta seluruh ongkir tambahan aktual. Jika pengganti ikut kiriman terjadwal, hitung kenaikan ongkir saja, dengan batas bawah Rp0. [Aturan dan contoh perhitungan](BUSINESS-RULES.md#ongkir-penggantian-stok-rusak)

Fase 04 · [BR-02](BRD.md#br-02) · [§12.7](../../KEMXTRI.md#127-receipt-confirmation-and-batch-activation) · [§16.2](../../KEMXTRI.md#162-biteship)

**Skenario UAT (10).** [UAT-036](../architecture/TEST-AND-UAT-PLAN.md#uat-036) · [UAT-037](../architecture/TEST-AND-UAT-PLAN.md#uat-037) · [UAT-038](../architecture/TEST-AND-UAT-PLAN.md#uat-038) · [UAT-039](../architecture/TEST-AND-UAT-PLAN.md#uat-039) · [UAT-040](../architecture/TEST-AND-UAT-PLAN.md#uat-040) · [UAT-041](../architecture/TEST-AND-UAT-PLAN.md#uat-041) · [UAT-042](../architecture/TEST-AND-UAT-PLAN.md#uat-042) · [UAT-043](../architecture/TEST-AND-UAT-PLAN.md#uat-043) · [UAT-044](../architecture/TEST-AND-UAT-PLAN.md#uat-044) · [UAT-045](../architecture/TEST-AND-UAT-PLAN.md#uat-045)

<a id="fr-09"></a>

### FR-09 · Konfirmasi pesanan dan aktivasi batch

Satu penerima yang ditunjuk mengonfirmasi setelah seluruh unit yang masih dipesan diterima layak.

**Penerimaan.** Hanya penerima berizin pada Activity yang sama menerima kode enam digit di email terverifikasi. Masa berlaku 15 menit, maksimal lima percobaan per kode, jeda kirim ulang 60 detik. Pergantian penerima atau alokasi membatalkan kode lama, kecuali perubahan yang hanya menyangkut [unit pengganti kerusakan penyimpanan](BUSINESS-RULES.md#ongkir-penggantian-stok-rusak). Satu konfirmasi mengaktifkan semua batch yang layak.

Fase 04 · [BR-02](BRD.md#br-02) · [§12.7](../../KEMXTRI.md#127-receipt-confirmation-and-batch-activation)

**Skenario UAT (4).** [UAT-035](../architecture/TEST-AND-UAT-PLAN.md#uat-035) · [UAT-046](../architecture/TEST-AND-UAT-PLAN.md#uat-046) · [UAT-047](../architecture/TEST-AND-UAT-PLAN.md#uat-047) · [UAT-048](../architecture/TEST-AND-UAT-PLAN.md#uat-048)

<a id="fr-10"></a>

### FR-10 · Penawaran dan kanal ticketing

Pembeli melihat organizer sebagai penjual, kuota, harga setelah diskon, biaya layanan, syarat refund, program, zona/periode/batas kunjungan dan tarif gelang hilang.

Sebelum mengisi data peserta di checkout, pembeli melihat pemberitahuan tentang tujuan penggunaan identitas, akses per peran dan cara meminta koreksi. E-ticket memuat tautan ke pemberitahuan bagi Ticket Holder yang dapat dibaca tanpa akun. [Isi pemberitahuan](../security/SECURITY-AND-PRIVACY.md#tampilan-data-dan-pemberitahuan-pilot)

**Penerimaan.** Simpan hak dan rincian yang dibeli per item. Kuota penjualan dan stok gelang merupakan dua besaran tersendiri. Tampilkan dan periksa kembali kanal sesuai jumlah tiket. Kanal satu-refund hanya boleh untuk satu tiket setelah semua uji tiket tunggal lulus. Rombongan perlu dukungan beberapa refund dari satu pembayaran.

Fase 05 · [BR-03](BRD.md#br-03) · [§11](../../KEMXTRI.md#11-activity-management) · [§13.2](../../KEMXTRI.md#132-ticket-marketplace) · [§16.1](../../KEMXTRI.md#161-xendit)

**Skenario UAT (4).** [UAT-049](../architecture/TEST-AND-UAT-PLAN.md#uat-049) · [UAT-064](../architecture/TEST-AND-UAT-PLAN.md#uat-064) · [UAT-132](../architecture/TEST-AND-UAT-PLAN.md#uat-132) · [UAT-133](../architecture/TEST-AND-UAT-PLAN.md#uat-133)

<a id="fr-11"></a>

### FR-11 · Reservasi dan penerbitan rombongan

Pembeli yang sudah login memasukkan satu peserta berbeda per tiket. Sistem mencadangkan identitas dan kuota seluruh pesanan bersama-sama.

**Penerimaan.** Reservasi 15 menit dimulai saat instruksi bayar tersedia. Satu pemegang hanya dapat mengisi satu tempat pada Activity yang sama, lintas akun dan jenis tiket. Saat pembayaran tepat waktu baru terkonfirmasi setelah reservasi asal lepas, tunggu jika satu-satunya penghalang adalah reservasi identitas lain yang masih aktif. Untuk pembayaran yang benar-benar terlambat, coba alokasikan kembali seluruh pesanan segera. Terbitkan seluruh tiket satu kali atau kembalikan pembayaran yang gagal dipenuhi secara penuh termasuk biaya layanan.

Fase 05 · [BR-03](BRD.md#br-03) · [§13.2](../../KEMXTRI.md#132-ticket-marketplace) · [§14.1](../../KEMXTRI.md#141-database-ownership)

**Skenario UAT (9).** [UAT-065](../architecture/TEST-AND-UAT-PLAN.md#uat-065) · [UAT-071](../architecture/TEST-AND-UAT-PLAN.md#uat-071) · [UAT-072](../architecture/TEST-AND-UAT-PLAN.md#uat-072) · [UAT-073](../architecture/TEST-AND-UAT-PLAN.md#uat-073) · [UAT-074](../architecture/TEST-AND-UAT-PLAN.md#uat-074) · [UAT-075](../architecture/TEST-AND-UAT-PLAN.md#uat-075) · [UAT-076](../architecture/TEST-AND-UAT-PLAN.md#uat-076) · [UAT-077](../architecture/TEST-AND-UAT-PLAN.md#uat-077) · [UAT-078](../architecture/TEST-AND-UAT-PLAN.md#uat-078)

<a id="fr-12"></a>

### FR-12 · Identitas pemegang dan pembaruan paspor

Satu e-ticket memiliki satu Ticket Holder bernama lengkap, jenis dan nomor identitas. Pemegang NIK memakai NIK. Untuk peserta tanpa NIK gunakan negara penerbit dan nomor paspor.

**Penerimaan.** Tolak pemindahtanganan. Koreksi salah ketik untuk orang yang sama tercatat. Terima paspor baru bersama paspor lama yang cocok atau bukti resmi penerbit yang terverifikasi dan menghubungkan kedua nomor. Uji konflik klaim baru, acuan lama/baru dan bukti digital yang gagal diverifikasi.

Petugas loket berwenang memverifikasi identitas digital dan bukti penghubung paspor melalui daftar kanal resmi yang telah diuji per penerbit, jenis dokumen dan tujuan pemeriksaan. Jika bukti belum terverifikasi atau perbedaan data di luar prosedur koreksi, teruskan ke petugas KEMXTRI yang ditugaskan pada kasus. Tindakan terkait menunggu bukti yang memenuhi syarat. [Aturan verifikasi identitas](BUSINESS-RULES.md#verifikasi-identitas-dan-eskalasi-di-loket) · [Uji verifikasi dan eskalasi](../architecture/TEST-AND-UAT-PLAN.md#verifikasi-identitas-dan-eskalasi-di-loket)

Fase 05–06 · [BR-03](BRD.md#br-03) · [§13.2](../../KEMXTRI.md#132-ticket-marketplace) · [§14.1](../../KEMXTRI.md#141-database-ownership) · [§19](../../KEMXTRI.md#19-security-and-privacy)

**Skenario UAT (8).** [UAT-066](../architecture/TEST-AND-UAT-PLAN.md#uat-066) · [UAT-067](../architecture/TEST-AND-UAT-PLAN.md#uat-067) · [UAT-068](../architecture/TEST-AND-UAT-PLAN.md#uat-068) · [UAT-069](../architecture/TEST-AND-UAT-PLAN.md#uat-069) · [UAT-070](../architecture/TEST-AND-UAT-PLAN.md#uat-070) · [UAT-081](../architecture/TEST-AND-UAT-PLAN.md#uat-081) · [UAT-088](../architecture/TEST-AND-UAT-PLAN.md#uat-088) · [UAT-089](../architecture/TEST-AND-UAT-PLAN.md#uat-089)

<a id="fr-13"></a>

### FR-13 · Penukaran awal dan stok loket

Petugas loket memindai e-ticket, memeriksa identitas pemegang, menjelaskan akibat penukaran pada refund dan menyerahkan gelang QR.

**Penerimaan.** Gelang fisik harus layak, aktif, belum terikat, dari Activity yang tepat. Uji dua loket pada gelang terakhir. Operasi berhasil menghasilkan satu penukaran dan satu ikatan. Jika stok nol, tiket yang belum ditukar dapat dipakai lagi selama masih berlaku. Loket menampilkan stok, tiket belum ditukar dan selisihnya.

Fase 06 · [BR-04](BRD.md#br-04) · [§12.7](../../KEMXTRI.md#127-receipt-confirmation-and-batch-activation) · [§13.1](../../KEMXTRI.md#131-common-credential-and-entitlement-model) · [§13.2](../../KEMXTRI.md#132-ticket-marketplace)

**Skenario UAT (3).** [UAT-050](../architecture/TEST-AND-UAT-PLAN.md#uat-050) · [UAT-051](../architecture/TEST-AND-UAT-PLAN.md#uat-051) · [UAT-080](../architecture/TEST-AND-UAT-PLAN.md#uat-080)

<a id="fr-14"></a>

### FR-14 · Penggantian gelang peserta

Loket menindaklanjuti gelang rusak atau hilang dengan mempertahankan tiket, riwayat, dan hak yang tersisa.

**Penerimaan.** Untuk gelang rusak sebelum masuk atau ketika peserta sudah di dalam venue, blokir QR lama saat laporan terverifikasi. Setelah check-in, seluruh gate zona menolaknya selama menunggu keputusan Supervisor Activity dan, jika disetujui, sampai serah terima pengganti. Penolakan pengajuan hanya melepas blokir laporan terkait. Pemakaian kembali mensyaratkan ikatan ke tiket semula, QR yang masih berlaku, hak zona tersisa dan tidak ada blokir lain. [Aturan QR gelang rusak setelah check-in](BUSINESS-RULES.md#qr-gelang-rusak-setelah-check-in)

Saat penggantian yang disetujui, peserta menyerahkan gelang rusak dan membayar Rp0. Cabut QR lama secara permanen dan ikat pengganti ke e-ticket semula. Penggantian di dalam venue mempertahankan check-in dan pemakaian zona. Untuk kehilangan terverifikasi, cabut QR lama secara permanen meski stok kosong. Tarif kehilangan sesuai checkout dipungut sekali saat pengganti siap. [Uji penggantian di dalam venue](../architecture/TEST-AND-UAT-PLAN.md#qr-gelang-rusak-setelah-check-in)

Fase 06 · [BR-04](BRD.md#br-04) · [§13.2](../../KEMXTRI.md#132-ticket-marketplace) · [§13.5](../../KEMXTRI.md#135-gate-access)

**Skenario UAT (13).** [UAT-052](../architecture/TEST-AND-UAT-PLAN.md#uat-052) · [UAT-053](../architecture/TEST-AND-UAT-PLAN.md#uat-053) · [UAT-054](../architecture/TEST-AND-UAT-PLAN.md#uat-054) · [UAT-055](../architecture/TEST-AND-UAT-PLAN.md#uat-055) · [UAT-056](../architecture/TEST-AND-UAT-PLAN.md#uat-056) · [UAT-057](../architecture/TEST-AND-UAT-PLAN.md#uat-057) · [UAT-058](../architecture/TEST-AND-UAT-PLAN.md#uat-058) · [UAT-059](../architecture/TEST-AND-UAT-PLAN.md#uat-059) · [UAT-060](../architecture/TEST-AND-UAT-PLAN.md#uat-060) · [UAT-061](../architecture/TEST-AND-UAT-PLAN.md#uat-061) · [UAT-062](../architecture/TEST-AND-UAT-PLAN.md#uat-062) · [UAT-063](../architecture/TEST-AND-UAT-PLAN.md#uat-063) · [UAT-105](../architecture/TEST-AND-UAT-PLAN.md#uat-105)

<a id="fr-15"></a>

### FR-15 · Gate masuk, zona dan koreksi

Petugas gate memindai gelang. Peserta memperoleh satu kali masuk venue dan hak zona sesuai tiket.

**Penerimaan.** Dua pintu berbagi satu hak masuk. Untuk zona, periksa check-in dan hak yang dibeli, lalu konsumsi jatah berhasil secara atomik lintas pintu. Hanya supervisor gate yang ditugaskan dapat mengoreksi check-in keliru setelah memastikan peserta belum melewati pintu. Koreksi berulang memulihkan tepat satu hak.

Fase 06 · [BR-04](BRD.md#br-04) · [§13.1](../../KEMXTRI.md#131-common-credential-and-entitlement-model) · [§13.5](../../KEMXTRI.md#135-gate-access)

**Skenario UAT (5).** [UAT-098](../architecture/TEST-AND-UAT-PLAN.md#uat-098) · [UAT-102](../architecture/TEST-AND-UAT-PLAN.md#uat-102) · [UAT-103](../architecture/TEST-AND-UAT-PLAN.md#uat-103) · [UAT-104](../architecture/TEST-AND-UAT-PLAN.md#uat-104) · [UAT-107](../architecture/TEST-AND-UAT-PLAN.md#uat-107)

<a id="fr-16"></a>

### FR-16 · Refund sukarela dan pemesanan ulang

Pembeli memilih tiket yang ingin dibatalkan dan dapat melihat status tiap pengembalian.

**Penerimaan.** Terima pengajuan sampai dan termasuk 48 jam sebelum jadwal mulai untuk tiket yang belum ditukar. Kembalikan harga setelah diskon. Biaya layanan terpisah tetap dikenakan. Selama pemeriksaan tahan penukaran tiket terkait. Beli ulang memerlukan pembatalan disetujui, refund selesai, tiket lama belum ditukar dan QR dicabut, serta penjualan masih terbuka.

Fase 05–06 · [BR-05](BRD.md#br-05) · [§13.2](../../KEMXTRI.md#132-ticket-marketplace) · [§16.1](../../KEMXTRI.md#161-xendit)

**Skenario UAT (8).** [UAT-090](../architecture/TEST-AND-UAT-PLAN.md#uat-090) · [UAT-091](../architecture/TEST-AND-UAT-PLAN.md#uat-091) · [UAT-092](../architecture/TEST-AND-UAT-PLAN.md#uat-092) · [UAT-093](../architecture/TEST-AND-UAT-PLAN.md#uat-093) · [UAT-094](../architecture/TEST-AND-UAT-PLAN.md#uat-094) · [UAT-095](../architecture/TEST-AND-UAT-PLAN.md#uat-095) · [UAT-096](../architecture/TEST-AND-UAT-PLAN.md#uat-096) · [UAT-097](../architecture/TEST-AND-UAT-PLAN.md#uat-097)

<a id="fr-17"></a>

### FR-17 · Pembatalan dan penghentian Activity

Pembeli menerima pemberitahuan per e-ticket saat organizer membatalkan sebelum mulai atau KEMXTRI menyelesaikan peninjauan atas acara yang dihentikan.

**Penerimaan.** Pembatalan sebelum waktu mulai aktual memicu refund otomatis tiket lunas, termasuk peserta yang masuk lebih dulu. Setelah kegiatan dimulai, tinjau bagian program yang terpenuhi. Hak program sama mendapat persentase 0–100% yang sama atas harga setelah diskon. Persetujuan berulang merujuk refund semula.

Fase 05–06 · [BR-05](BRD.md#br-05) · [§11](../../KEMXTRI.md#11-activity-management) · [§13.2](../../KEMXTRI.md#132-ticket-marketplace) · [§16.1](../../KEMXTRI.md#161-xendit)

**Skenario UAT (9).** [UAT-114](../architecture/TEST-AND-UAT-PLAN.md#uat-114) · [UAT-116](../architecture/TEST-AND-UAT-PLAN.md#uat-116) · [UAT-117](../architecture/TEST-AND-UAT-PLAN.md#uat-117) · [UAT-118](../architecture/TEST-AND-UAT-PLAN.md#uat-118) · [UAT-119](../architecture/TEST-AND-UAT-PLAN.md#uat-119) · [UAT-120](../architecture/TEST-AND-UAT-PLAN.md#uat-120) · [UAT-121](../architecture/TEST-AND-UAT-PLAN.md#uat-121) · [UAT-122](../architecture/TEST-AND-UAT-PLAN.md#uat-122) · [UAT-123](../architecture/TEST-AND-UAT-PLAN.md#uat-123)

<a id="fr-18"></a>

### FR-18 · Saldo, pencairan dan antrean pendanaan

Organizer melihat saldo per Activity dan mengajukan pencairan sesuai batas. Keuangan menelusuri kewajiban yang menunggu dana.

Untuk setiap pembayaran yang melunasi tiket terbit, jumlahkan harga tiket setelah diskon dan bulatkan bagian organizer sekali ke rupiah terdekat, dengan Rp0,50 dibulatkan ke atas. KEMXTRI menerima sisa dana neto dan menanggung seluruh biaya pemrosesan, termasuk jika bagiannya negatif. Laporan Activity menjumlahkan bagian yang tercatat untuk tiap transaksi. [Aturan pembagian hasil](BUSINESS-RULES.md#bagian-penjualan-tiket-per-transaksi) · [Uji pembulatan dan rekonsiliasi](../architecture/TEST-AND-UAT-PLAN.md#bagian-penjualan-tiket-per-transaksi)

**Penerimaan.** Sebelum selesai, plafon kumulatif 30% dari bagian organizer yang tersedia setelah penyesuaian. Periksa saldo aktual dan pencairan dalam proses. Saat saldo refund kurang, biayai tiket lunas paling awal, lalu nomor penerbitan terkecil jika seri. Tiket terdepan harus terdanai penuh. Organizer menyetor kekurangan paling lambat pada jam yang sama di hari kerja berikutnya, dihitung dari pemberitahuan pertama yang berhasil dikirim dalam WIB. [Kalender kerja pilot](BUSINESS-RULES.md#kalender-kerja-pilot)

Organizer melihat referensi pembayaran unik, tenggat dan sisa pada tiap tagihan kekurangan dana refund. Beberapa transfer terverifikasi dapat melunasi satu tagihan. Setiap transfer mengurangi sisa satu kali dan mendanai refund sejak dananya tersedia. Tim Keuangan KEMXTRI merekonsiliasi setiap hari dan saat tenggat terlewati serta menangani selisih atau sengketa. [Aturan setoran](BUSINESS-RULES.md#pencocokan-setoran-per-tagihan) · [Uji setoran bertahap](../architecture/TEST-AND-UAT-PLAN.md#pencocokan-setoran-per-tagihan)

Fase 05 · [BR-05](BRD.md#br-05) · [§11](../../KEMXTRI.md#11-activity-management) · [§16.1](../../KEMXTRI.md#161-xendit)

**Skenario UAT (12).** [UAT-108](../architecture/TEST-AND-UAT-PLAN.md#uat-108) · [UAT-111](../architecture/TEST-AND-UAT-PLAN.md#uat-111) · [UAT-112](../architecture/TEST-AND-UAT-PLAN.md#uat-112) · [UAT-124](../architecture/TEST-AND-UAT-PLAN.md#uat-124) · [UAT-125](../architecture/TEST-AND-UAT-PLAN.md#uat-125) · [UAT-126](../architecture/TEST-AND-UAT-PLAN.md#uat-126) · [UAT-127](../architecture/TEST-AND-UAT-PLAN.md#uat-127) · [UAT-128](../architecture/TEST-AND-UAT-PLAN.md#uat-128) · [UAT-129](../architecture/TEST-AND-UAT-PLAN.md#uat-129) · [UAT-130](../architecture/TEST-AND-UAT-PLAN.md#uat-130) · [UAT-131](../architecture/TEST-AND-UAT-PLAN.md#uat-131) · [UAT-134](../architecture/TEST-AND-UAT-PLAN.md#uat-134)

<a id="fr-19"></a>

### FR-19 · Pembayaran ganda dan rekonsiliasi

Keuangan dapat membedakan dua penerimaan dana dari pengiriman ulang notifikasi atas pembayaran yang sama.

**Penerimaan.** Verifikasi referensi, nominal, mata uang, status dan waktu yang berwenang. Catat tiap transaksi penyedia. Hanya satu pembayaran memenuhi order. Refund otomatis untuk transaksi surplus. Hasil tidak pasti direkonsiliasi dengan referensi semula. Tampilkan dana dikembalikan setelah konfirmasi penyedia.

Fase 03–05 · [BR-05](BRD.md#br-05) · [§12.2](../../KEMXTRI.md#122-order-flow) · [§13.2](../../KEMXTRI.md#132-ticket-marketplace) · [§16.1](../../KEMXTRI.md#161-xendit) · [§16.4](../../KEMXTRI.md#164-webhooks) · [§17](../../KEMXTRI.md#17-events-workflows-and-reliability)

**Skenario UAT (1).** [UAT-079](../architecture/TEST-AND-UAT-PLAN.md#uat-079)

<a id="fr-20"></a>

### FR-20 · Catatan identitas, penghapusan dan sengketa

Loket menyimpan hasil pemeriksaan melalui referensi tiket dan petugas sengketa dapat menelusuri alasan penundaan yang masih sah.

Sesudah pembelian, pesanan pembeli menampilkan nama, referensi e-ticket, status penukaran dan maksimal empat karakter terakhir NIK atau paspor. Pada daftar peserta organizer berizin, tampilkan nama, referensi dan status. Sembunyikan seluruh nomor identitas pada daftar itu. Petugas loket tetap dapat mencocokkan nomor lengkap pada tiket saat verifikasi, sementara gate menerima keputusan akses. [Tampilan per peran](../security/SECURITY-AND-PRIVACY.md#tampilan-data-dan-pemberitahuan-pilot) · [Uji tampilan dan pemberitahuan](../architecture/TEST-AND-UAT-PLAN.md#tampilan-data-dan-pemberitahuan-pilot)

**Penerimaan.** Catat referensi tiket, jenis bukti, hasil, petugas dan waktu, tanpa salinan dokumen. Hapus nomor lengkap setelah Activity resmi selesai/dibatalkan dan loket berakhir. Hapus catatan pemeriksaan pada tenggat 30 hari kalender sesudah waktu yang lebih akhir. Penundaan spesifik per tiket dan jenis data hanya atas persetujuan petugas KEMXTRI yang ditugaskan.

Untuk data operasional lain, picu penghapusan menurut kategori dan peristiwa asal. Penutupan akun atau penonaktifan rekening memulai hitungan 30 hari setelah seluruh transaksi terkait juga selesai. Keuangan dan Privasi mengonfirmasi jadwal arsip transaksi dan pajak sebelum pilot. [Masa simpan data operasional](../security/SECURITY-AND-PRIVACY.md#masa-simpan-data-operasional-pilot) · [Uji penghapusan](../architecture/TEST-AND-UAT-PLAN.md#masa-simpan-data-operasional-pilot)

Fase 05–06 · [BR-06](BRD.md#br-06) · [§13.2](../../KEMXTRI.md#132-ticket-marketplace) · [§19](../../KEMXTRI.md#19-security-and-privacy)

**Skenario UAT (6).** [UAT-082](../architecture/TEST-AND-UAT-PLAN.md#uat-082) · [UAT-083](../architecture/TEST-AND-UAT-PLAN.md#uat-083) · [UAT-084](../architecture/TEST-AND-UAT-PLAN.md#uat-084) · [UAT-085](../architecture/TEST-AND-UAT-PLAN.md#uat-085) · [UAT-086](../architecture/TEST-AND-UAT-PLAN.md#uat-086) · [UAT-087](../architecture/TEST-AND-UAT-PLAN.md#uat-087)

<a id="fr-21"></a>

### FR-21 · Penukaran benefit

Petugas titik redemption menukar voucher atau benefit yang menjadi hak tiket dan masih berlaku.

**Penerimaan.** Periksa assignment, kelayakan dan sisa penggunaan. Dua permintaan pada jatah terakhir hanya menghasilkan satu konsumsi. Penggantian gelang mempertahankan sisa manfaat. Reversal memerlukan izin, alasan dan audit. Setelah periode benefit berakhir, peran berwenang tetap dapat membalik pemakaian yang sah dengan audit yang sama, sedangkan pemakaian baru ditolak.

Fase 07 · [BR-08](BRD.md#br-08) · [§13.1](../../KEMXTRI.md#131-common-credential-and-entitlement-model) · [§13.4](../../KEMXTRI.md#134-redemption) · [§22](../../KEMXTRI.md#22-implementation-roadmap-and-acceptance-criteria)

**Skenario UAT (1).** [UAT-106](../architecture/TEST-AND-UAT-PLAN.md#uat-106)

<a id="fr-22"></a>

### FR-22 · Penjualan POS

Kasir yang ditugaskan membuka sesi outlet/terminal, mencatat item dan pembayaran, memberi bukti, lalu menutup dan merekonsiliasi sesi.

Organizer mengelola katalog barang POS dan menetapkan satu harga dasar per produk untuk seluruh outlet dalam Activity. Petugas berizin mengelola stok fisik pada outlet yang ditugaskan. Semua terminal di outlet tersebut menggunakan stok yang sama. [Aturan katalog dan stok](BUSINESS-RULES.md#katalog-harga-dasar-dan-stok-pos)

Harga menu mencakup pajak dan biaya layanan wajib. Jika beberapa promo organizer berlaku pada barang yang sama, Core menerapkan satu potongan nominal atau persentase yang memberi diskon terbesar per unit. Sebelum pembayaran, tampilkan total akhir. Struk merinci diskon serta pajak dan biaya layanan yang terkandung dalam total tersebut. [Aturan harga dan promo](BUSINESS-RULES.md#harga-menu-promo-dan-struk-pos) · [Uji struk](../architecture/TEST-AND-UAT-PLAN.md#harga-menu-promo-dan-struk-pos)

Pelanggan memakai satu metode per struk, tunai atau satu kanal digital Xendit yang sudah lulus uji POS. Kasir memproses retur per barang di outlet asal setelah supervisor outlet berizin menyetujuinya. Refund mengikuti metode dan nilai pada struk asal. Sesi yang memproses retur mencatat pengembalian uang dan kondisi barang. Saat tutup sesi, kasir menghitung uang fisik dan mencocokkan transaksi digital dengan laporan kanal. Supervisor meninjau setiap selisih kas. [Aturan pembayaran, retur dan kas](BUSINESS-RULES.md#pembayaran-retur-dan-kas-per-sesi-pos)

**Penerimaan.** Dua terminal yang memperebutkan unit terakhir hanya dapat menghasilkan satu penjualan. Core menyimpan rincian asli setiap baris untuk cetak ulang, referensi pembayaran dan audit. Pengulangan konfirmasi atau retur memakai hasil operasi semula. Stok turun sekali saat barang terjual dan bertambah sekali untuk setiap unit retur yang diterima dalam kondisi layak jual. Setiap perpindahan uang tercatat satu kali. Retur lintas sesi tetap tertaut ke struk asal. Laporan sesi membedakan uang fisik, hasil digital terverifikasi dan transaksi yang masih menunggu konfirmasi. [Uji harga dan stok outlet](../architecture/TEST-AND-UAT-PLAN.md#katalog-harga-dan-stok-pos) · [Uji retur dan tutup sesi](../architecture/TEST-AND-UAT-PLAN.md#pembayaran-retur-dan-kas-per-sesi-pos)

Fase 08 · [BR-08](BRD.md#br-08) · [§13.3](../../KEMXTRI.md#133-point-of-sale) · [§22](../../KEMXTRI.md#22-implementation-roadmap-and-acceptance-criteria) · [§23.2](../../KEMXTRI.md#232-daftar-keputusan-terbuka)

Bukti penerimaan mengikuti kriteria keluar Fase 08. [Roadmap](ROADMAP-AND-DECISIONS.md#fase-dan-bukti-keluar)

<a id="fr-23"></a>

### FR-23 · Operasi offline dan pelaporan lanjutan

Saat koneksi terputus, PWA Team mengizinkan persiapan pada perangkat terdaftar sesuai penugasan petugas, Activity dan titik tugas yang masih berlaku. Kasir dapat menyimpan draf keranjang. Penyerahan gelang, akses venue dan zona, pemakaian benefit, pembayaran tunai atau digital, serta retur menunggu konfirmasi online Core. Tampilkan kondisi jaringan dan bedakan draf yang belum dikirim dari permintaan terkirim yang hasilnya masih ditunggu. [Aturan operasi offline](BUSINESS-RULES.md#operasi-saat-koneksi-terputus-pada-fase-09)

Saat koneksi pulih, Core mencocokkan ID operasi semula dan perangkat otomatis menampilkan hasil terkonfirmasi yang sesuai. Petugas dapat meneruskan hasil yang disengketakan ke supervisor berizin pada Activity dan titik tindakan terkait. Supervisor mencatat temuan dan alasan. Koreksi dilakukan melalui proses sesuai izin dan merujuk ke operasi asal. Pelaporan menggunakan proyeksi sesuai izin. [Aturan rekonsiliasi dan sengketa](BUSINESS-RULES.md#rekonsiliasi-dan-sengketa-setelah-koneksi-pulih)

**Penerimaan.** Dua perangkat terputus yang membaca gelang yang sama menahan akses. Draf POS tidak mengurangi stok atau menghasilkan pembayaran. Kasir melihat ketersediaan dan harga terkini sebelum melanjutkan draf. Respons yang terlambat dan permintaan berulang menghasilkan satu pencatatan. Jika gelang sudah digunakan di gate lain, Core menolak akses kedua. Hanya supervisor pada gate dan Activity check-in asal yang dapat mengoreksinya setelah memastikan peserta belum lewat. [Uji putus koneksi](../architecture/TEST-AND-UAT-PLAN.md#operasi-saat-koneksi-terputus-pada-fase-09) · [Uji rekonsiliasi dan sengketa](../architecture/TEST-AND-UAT-PLAN.md#rekonsiliasi-dan-sengketa-setelah-koneksi-pulih)

Fase 09 · [BR-08](BRD.md#br-08) · [§14.3](../../KEMXTRI.md#143-data-isolation-and-read-models) · [§18](../../KEMXTRI.md#18-offline-operations) · [§22](../../KEMXTRI.md#22-implementation-roadmap-and-acceptance-criteria) · [§23.2](../../KEMXTRI.md#232-daftar-keputusan-terbuka)

Bukti penerimaan mengikuti kriteria keluar Fase 09. [Roadmap](ROADMAP-AND-DECISIONS.md#fase-dan-bukti-keluar)

<a id="nfr-01"></a>

### NFR-01 · Beban puncak dan respons

Loket dan gate melayani satu Activity dengan 1.500 peserta selama 30 menit pada 50 penukaran dan 50 pemindaian per menit secara bersamaan.

**Penerimaan.** Ukur dari permintaan dikirim sampai hasil Core tampil. Paling sedikit 95% hasil gate dalam 1 detik dan 95% konfirmasi loket dalam 2 detik. Denominator dihitung terpisah per alur. Untuk 1.500 operasi per alur, masing-masing perlu sedikitnya 1.425 memenuhi sasaran.

Fase 06 · [BR-07](BRD.md#br-07) · [§20](../../KEMXTRI.md#20-infrastructure-and-deployment) · [§21.2](../../KEMXTRI.md#212-testing-strategy)

**Skenario UAT (1).** [UAT-099](../architecture/TEST-AND-UAT-PLAN.md#uat-099)

<a id="nfr-02"></a>

### NFR-02 · Pemulihan operasi online

Petugas menunggu konfirmasi Core saat layanan pilot terputus, lalu mengulang permintaan dengan ID operasi semula.

**Penerimaan.** Kedua alur harus pulih dalam 5 menit dari awal gangguan layanan KEMXTRI pada jam puncak. RPO nol untuk penukaran dan check-in yang sudah dikonfirmasi. Validasi transaksi sesudah cadangan terakhir, ikatan gelang dan konsumsi hak. Permintaan yang pernah diproses mengembalikan hasil lama.

Sebelum membuka layanan dari cadangan, terapkan kembali penghapusan yang jatuh tempo dengan memperhitungkan keputusan penundaan dan pelepasan terbaru. Verifikasi privasi dan hasil operasi terkonfirmasi dalam uji pemulihan yang sama. [Uji masa simpan dan pemulihan](../architecture/TEST-AND-UAT-PLAN.md#masa-simpan-data-operasional-pilot)

Fase 06 · [BR-07](BRD.md#br-07) · [§18](../../KEMXTRI.md#18-offline-operations) · [§20](../../KEMXTRI.md#20-infrastructure-and-deployment) · [§21.2](../../KEMXTRI.md#212-testing-strategy)

**Skenario UAT (2).** [UAT-100](../architecture/TEST-AND-UAT-PLAN.md#uat-100) · [UAT-101](../architecture/TEST-AND-UAT-PLAN.md#uat-101)

[Indeks dokumen](../README.md) · [Sumber KEMXTRI 1.1.0-draft.78](../../KEMXTRI.md)
