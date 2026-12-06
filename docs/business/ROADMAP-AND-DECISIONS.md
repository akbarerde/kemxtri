# Roadmap, keputusan dan kesiapan rilis

Gunakan dokumen ini untuk menilai kesiapan setiap fase dengan bukti dari lapangan, QA, keuangan atau integrasi. Batas pilot online adalah Fase 06. Fase merupakan urutan dependensi. Tanggal peluncuran dan hasil kelulusan aktual belum tercatat pada blueprint.

## Fase dan bukti keluar

| Fase | Lingkup | Dependensi utama | Bukti yang dicari |
| --- | --- | --- | --- |
| 01 - Foundation | Workspaces, Core API/Worker, PostgreSQL, UI/SDK, identity, audit | Fondasi lingkungan dan identitas | Sesi lintas organizer, MFA dan audit. |
| 02 - Organizer & Activities | Akun pembeli, pengajuan organizer, Console dasar, draf Activity | Membership dan isolasi tenant | Putaran verifikasi, banding, hak draf dan publikasi. |
| 03 - Wristband Commerce | Catalog, checkout, editor, quote Biteship, pembayaran Xendit | Organizer disetujui, Activity, harga dan template | Kuitansi, perhitungan tarif, uji kapasitas dan refund gelang. |
| 04 - Production & Fulfillment | Batch/UID, registry minimum, CSV, Studio, review, booking/tracking Biteship, challenge Resend | Pesanan, pembayaran dan desain yang disetujui | Cetakan fixture, CSV, manifest, laporan penerimaan dan aktivasi. |
| 05 - Ticket Marketplace | Main, penjual organizer, reservasi dan Ticket Holder, e-ticket dan registry, pembayaran, refund dan saldo/pencairan per Activity | Organizer, Activity, registry, alur pembayaran | Kelayakan per kanal/jumlah tiket, rekonsiliasi pembayaran dan saldo. |
| 06 - Loket & Gate Access | Team, assignment loket dan gate, verifikasi identitas, ikatan tiket dengan gelang, aturan akses | Tiket bernama dan unit gelang aktif yang siap ditukar | Log uji peak/restore di perangkat, bukti penukaran dan check-in. |
| 07 - Redemption | Benefit/voucher, redemption points, consume/reversal | Tiket, registry dan kebijakan benefit | Catatan konsumsi/reversal benefit dan uji konflik. |
| 08 - POS | Katalog organizer, harga dasar per Activity, stok per outlet, terminal, sesi kasir, penjualan dan pembayaran/refund | Identitas, penugasan, pembayaran dan kebijakan transaksi POS | Penjualan dan rekonsiliasi terikat sesi kasir, harga saat transaksi dan saldo stok outlet. |
| 09 - Advanced Operations | Persiapan pada perangkat terdaftar saat offline, sinkronisasi, reporting lanjutan, otomasi settlement lanjutan, scale | Penugasan perangkat, izin supervisor dan target operasi | Uji draf saat putus koneksi, pencocokan otomatis oleh Core dan peninjauan sengketa di titik asal. [Uji rekonsiliasi](../architecture/TEST-AND-UAT-PLAN.md#rekonsiliasi-dan-sengketa-setelah-koneksi-pulih) |

Kriteria normatif lengkap, termasuk seluruh cabang penanganan pembayaran dan penggantian gelang, tercantum per fase di sumber. ID pengujian tersedia di katalog. [Kriteria keluar Fase 01–09](../../KEMXTRI.md#22-implementation-roadmap-and-acceptance-criteria) · [Katalog UAT](../architecture/TEST-AND-UAT-PLAN.md)

## Keputusan wawancara lanjutan yang telah masuk baseline

| Pertanyaan | Keputusan produk | Kebutuhan |
| --- | --- | --- |
| 1 | Dua tiket lunas pada waktu yang sama didanai menurut nomor urut penerbitan terkecil dalam Activity. | [FR-18](PRD.md#fr-18) |
| 2 | Pembayaran gelang tanpa QR setelah tenggat membandingkan harga tiap item dan ongkir. Satu kenaikan memicu refund penuh, sedangkan penurunan saja menghasilkan refund selisih. | [FR-05](PRD.md#fr-05) |
| 3 | Paspor baru memerlukan paspor lama yang cocok atau bukti resmi penerbit yang menghubungkan kedua nomor. | [FR-12](PRD.md#fr-12) |
| 4 | Loket menyimpan catatan pemeriksaan. Dokumen peserta hanya diperlihatkan. | [FR-20](PRD.md#fr-20) |
| 5 | Nomor identitas lengkap dihapus ketika Activity dan seluruh layanan loketnya telah berakhir, kecuali data spesifik yang sedang ditunda secara sah. | [FR-20](PRD.md#fr-20) |
| 6 | Catatan pemeriksaan loket disimpan 30 hari kalender dari titik akhir yang berlaku. | [FR-20](PRD.md#fr-20) |
| 7 | Hanya petugas KEMXTRI yang ditugaskan pada sengketa yang dapat menyetujui penundaan. | [FR-20](PRD.md#fr-20) |
| 8 | Kanal untuk rombongan harus mendukung beberapa refund terpisah dari satu pembayaran hingga jumlah tiket yang ditawarkan. | [FR-10](PRD.md#fr-10) |
| 9 | Kekurangan kapasitas di satu ruang UID setelah pelunasan lewat tenggat menghentikan seluruh pesanan gelang, dengan nol UID dan refund penuh termasuk ongkir. | [FR-05](PRD.md#fr-05) |
| 10 | Uji 1.500 peserta dalam 30 menit. Target terpisah untuk 95% permintaan gate dan loket adalah satu dan dua detik. | [NFR-01](PRD.md#nfr-01) |
| 11 | Kedua alur pulih dalam lima menit. Tidak ada kehilangan penukaran/check-in yang dikonfirmasi Core. | [NFR-02](PRD.md#nfr-02) |

[§23.1](../../KEMXTRI.md#231-ringkasan-audit)

## Tindak lanjut yang masih terbuka

Blueprint mencatat 15 tindak lanjut. Wawancara kesiapan implementasi menutup O-01, O-03, O-04, O-08, O-12 dan O-13. **Sembilan tindak lanjut** di bawah memerlukan keputusan bersyarat, persetujuan atau bukti pada fase masing-masing. Penanggung jawab dan batas waktu merupakan usulan dalam sumber. O-09 sudah diselesaikan dalam blueprint dan verifikasi penerimaan kirimannya masuk Fase 04. [§12.7](../../KEMXTRI.md#127-receipt-confirmation-and-batch-activation) · [§23.2](../../KEMXTRI.md#232-daftar-keputusan-terbuka)

| ID | Keputusan yang diperlukan | Penanggung jawab usulan | Paling lambat sebelum |
| --- | --- | --- | --- |
| O-02 | Evaluasi domain branding hanya bila ada kebutuhan migrasi dari host awal. | Produk dan platform | Perubahan domain |
| O-05 | Kebijakan login, batas sesi, MFA dengan passkey dan pemulihan sudah disetujui. Pada 5 Desember 2026 pengguna memilih IdP self-hosted pada Hostinger VPS KVM 2 dengan data di Indonesia. Tim Identity masih perlu memastikan lokasi pada saat setup, memasang IdP, serta menguji login, verifikasi email, reset, Google tanpa pencocokan email, pendaftaran cadangan, pencabutan sesi/faktor lama, pemulihan akses dan restore database IdP. [Rancangan](../reference/f01-06/SELF-HOSTED-IDP.md) | Identity dan keamanan | Akses internal pertama |
| O-06 | Validasi dimensi/bleed, font, toleransi cetak, QR minimum dan format upload dengan fixture printer. | Studio dan produksi | Persetujuan template Fase 03 |
| O-07 | Format, kelanjutan nomor cetak per item dan keunikan kode QR gelang secara global disetujui pada pertanyaan 7. Bukti teknis yang masih diperlukan adalah hasil uji benturan kode akhir dan batas kapasitas, termasuk reservasi serentak. | Wristbands dan pembayaran | Pembayaran gelang Fase 03 |
| O-10 | Kalender setoran, biaya dan pembulatan, serta pencocokan dan penanganan sengketa setoran telah diputuskan pada pertanyaan 5, 10 dan 11. Tim masih perlu memvalidasi kontrak, tarif aktual, rekening/sub-account, waktu dana tersedia, dukungan beberapa transfer teridentifikasi per tagihan dan laporan rekonsiliasi. Buktikan kemampuan refund tiket tunggal per kanal serta beberapa refund terpisah dari satu pembayaran jika rombongan ditawarkan (§13.2 dan §16.1). | Keuangan dan integrasi | Penjualan tiket riil Fase 05 |
| O-11 | Pertanyaan 12 menetapkan kanal resmi teruji dan pembagian tugas antara loket dan petugas KEMXTRI yang ditugaskan pada kasus. Tim masih perlu mencatat nama aplikasi atau portal per penerbit dan jenis dokumen serta membuktikan kemampuan masing-masing untuk verifikasi identitas digital atau bukti resmi penghubung nomor paspor. | Ticketing, produk dan privasi | Reservasi tiket riil Fase 05 |
| O-14 | Akses, penyamaran dan pemberitahuan diputuskan pada pertanyaan 13. Masa simpan data operasional dan penghapusan saat pemulihan diputuskan pada pertanyaan 14. Tim Keuangan dan Privasi masih perlu mengonfirmasi jadwal arsip transaksi dan pajak sebelum pilot serta memvalidasi kewajiban yurisdiksi dan kontrak penyedia yang berlaku. Tenggat untuk nomor identitas dan catatan loket serta penundaan per tiket mengikuti §19. | Privasi dan keamanan bersama Keuangan untuk arsip transaksi dan pajak | Pengumpulan data nyata terkait |
| O-15 | Pertanyaan 15 menetapkan satu plafon total Fase 01–06 dan alur persetujuannya. Nominal rupiah dan bukti persetujuan aktual masih diperlukan. Catat juga hasil uji beban puncak dan waktu respons, simulasi gangguan serta pemulihan dari cadangan dalam maksimal 5 menit dengan nol kehilangan penukaran dan check-in terkonfirmasi. [Anggaran pilot](BRD.md#anggaran-pilot) · [Pengukuran di perangkat](../architecture/TEST-AND-UAT-PLAN.md#pengukuran-di-perangkat) | Operasi dan Platform menyusun estimasi dan bukti uji, Keuangan memeriksa estimasi, pimpinan KEMXTRI yang ditunjuk menyetujui plafon | Plafon sebelum pengeluaran pertama, bukti teknis sebelum pilot terkait |
| O-16 | Konfirmasi versi, kontrak, kapabilitas produksi dan sandbox untuk setiap provider yang dipakai. Untuk POS, buktikan pembayaran, retur sebagian dan berulang pada transaksi yang sama, serta rekonsiliasi pada setiap kanal digital yang ditawarkan. | Tim integrasi | Rilis integrasi terkait |

**F05-15 · Persiapan sintetis.** O-10, O-11 dan bagian ticketing pada O-16 masih terbuka. Gunakan [prosedur dan fixture rekonsiliasi](../evidence/F05-15.md) untuk menyiapkan pelaksanaan. Isi referensi bukti aktual dan keputusan per kanal/jumlah tiket atau per penerbit/dokumen/tujuan di bagian bukti F05-15 yang ditautkan di sana. Kelayakan penjualan riil menunggu prasyarat dan otorisasi uji serta hasil yang dapat direkonsiliasi.

## Wawancara kesiapan implementasi

**20 dari 20 pertanyaan sudah dijawab. Wawancara selesai.** Keputusan berikut menjadi acuan implementasi pilot online Fase 01–06, POS Fase 08 serta persiapan offline dan rekonsiliasi Fase 09. Tim mencatat bukti aktual sesuai tenggat tiap fase. [Tindak lanjut yang masih terbuka](#tindak-lanjut-yang-masih-terbuka)

| No. | Topik dan keputusan wawancara | Register |
| --- | --- | --- |
| 1 | **A disetujui.** Nama internal aplikasi publik adalah `main`, dengan direktori `apps/web/main`. | O-01 ditutup · [ADR 0003](../adr/0003-app-naming.md) |
| 2 | **A disetujui**, penyedia diubah 5 Desember 2026 dari layanan OIDC terkelola menjadi IdP OIDC self-hosted di Hostinger VPS dengan data di Indonesia. Sesi pembeli di Main maksimal 7 hari. Sesi kerja di Organizer, Team, Console dan Studio maksimal 8 jam atau 30 menit tanpa aktivitas, mana yang tercapai lebih dahulu. | O-05 · [ADR 0006](../adr/0006-identity-sso.md#keputusan-implementasi) |
| 3 | **A disetujui.** Peran wajib MFA memakai passkey dengan PIN atau biometrik dan mendaftarkan cadangan di perangkat lain atau pada kunci keamanan. Jika semua faktor hilang, petugas KEMXTRI memverifikasi pemilik akun, mencabut sesi dan faktor lama, lalu mewajibkan pendaftaran MFA baru sebelum akses sensitif dibuka. | O-05 · [Kebijakan MFA dan pemulihan](../security/SECURITY-AND-PRIVACY.md#mfa-dan-pemulihan-akses) |
| 4 | **B disetujui.** Personal melampirkan identitas pemohon, bukti rekening atas namanya dan bukti NPWP pribadi. Organization melampirkan NIB, identitas penanggung jawab, bukti rekening atas nama perusahaan dan bukti NPWP badan. “Nomor telepon perusahaan” menjadi kolom tersendiri dari NIB. | O-04 · [FR-02](PRD.md#fr-02) |
| 5 | **A disetujui.** Verifikasi dan setoran memakai WIB, Senin–Jumat, kecuali libur nasional dan cuti bersama. Jam petugas 09.00–17.00. Penerimaan daring 24 jam. Tenggat memakai jam kejadian sebenarnya pada hari kerja ketiga untuk verifikasi atau hari kerja berikutnya untuk setoran. | O-04 ditutup · O-10 sebagian diputuskan · [Aturan kalender](BUSINESS-RULES.md#kalender-kerja-pilot) |
| 6 | **A disetujui.** Petugas QC berizin yang berbeda dari operator cetak memeriksa gelang fisik dan meluluskan batch di Studio. Hasilnya terlihat di Console agar tim pemenuhan dapat menyiapkan pengiriman. | O-03 ditutup · [FR-07](PRD.md#fr-07) |
| 7 | **A disetujui.** Nomor cetak unik per item pesanan dan berlanjut antarbatch. Item lain boleh memakai rentang yang sama. Kode QR gelang lengkap unik di seluruh KEMXTRI. Prefix opsional hingga 4 karakter alfanumerik ASCII, dinormalisasi ke huruf kapital sebelum pratinjau. Bagian angka memakai nol di depan sesuai lebar pilihan, maksimal 6 digit untuk nomor cetak dan 10 untuk UID QR. | O-07 · [Aturan penomoran](BUSINESS-RULES.md#penomoran-gelang) |
| 8 | **A disetujui.** Jika stok yang sudah diterima layak rusak saat disimpan organizer sebelum terikat ke e-ticket, organizer membayar gelang pengganti dan 100% ongkir tambahan aktual. Untuk kiriman gabungan, tagih hanya kenaikan ongkir. Jika ongkir tidak bertambah, biaya tambahan Rp0. | O-08 · [Aturan ongkir pengganti](BUSINESS-RULES.md#ongkir-penggantian-stok-rusak) |
| 9 | **A disetujui.** Setelah verifikasi di dalam venue, QR gelang rusak diblokir di seluruh gate zona sampai Supervisor Activity memutuskan. Jika disetujui, blokir berlanjut hingga serah terima, lalu QR lama dicabut permanen. Jika ditolak, hanya blokir laporan itu yang dilepas. Gate tetap memeriksa ikatan, status QR dan sisa hak. | O-08 ditutup · [Aturan QR setelah check-in](BUSINESS-RULES.md#qr-gelang-rusak-setelah-check-in) |
| 10 | **A disetujui.** KEMXTRI menanggung biaya pemrosesan pembayaran tiket. Organizer memperoleh harga tiket setelah diskon, dibulatkan sekali per transaksi ke rupiah terdekat dengan Rp0,50 dibulatkan ke atas. KEMXTRI membukukan sisa dana neto, termasuk selisih negatif. | O-10 sebagian diputuskan · [Aturan pembagian hasil](BUSINESS-RULES.md#bagian-penjualan-tiket-per-transaksi) |
| 11 | **A disetujui.** Setiap tagihan kekurangan dana refund memiliki referensi pembayaran unik. Tiap transfer terverifikasi mengurangi sisa tagihan satu kali. Tim Keuangan KEMXTRI menangani selisih dan sengketa serta melakukan rekonsiliasi setiap hari dan saat tenggat terlewati. Waktu berhasil menentukan ketepatan setoran dan waktu tersedia menentukan pendanaan refund. | O-10 menunggu validasi penyedia · [Aturan setoran](BUSINESS-RULES.md#pencocokan-setoran-per-tagihan) |
| 12 | **A disetujui.** Petugas loket berwenang memeriksa bukti melalui daftar aplikasi atau portal resmi yang telah diuji per penerbit dan jenis dokumen. Bukti yang belum terverifikasi atau perbedaan data di luar prosedur koreksi diteruskan ke petugas KEMXTRI yang ditugaskan pada kasus. | O-11 menunggu daftar dan hasil uji kanal · [Aturan verifikasi identitas](BUSINESS-RULES.md#verifikasi-identitas-dan-eskalasi-di-loket) |
| 13 | **A disetujui.** Pesanan pembeli menampilkan maksimal empat karakter terakhir NIK atau paspor. Daftar peserta organizer menyembunyikan seluruh nomor. Ringkasan organizer menyamarkan rekening dan NPWP. Pemberitahuan tujuan, akses dan cara koreksi tersedia saat pengajuan organizer, sebelum pengisian data peserta di checkout, dan melalui tautan e-ticket yang dapat dibaca tanpa akun. | O-14 sebagian diputuskan · [Tampilan data dan pemberitahuan](../security/SECURITY-AND-PRIVACY.md#tampilan-data-dan-pemberitahuan-pilot) |
| 14 | **A disetujui.** Salinan kerja verifikasi organizer disimpan 90 hari kalender setelah pengajuan dan banding tuntas. Profil pembeli yang ditutup serta rekening nonaktif disimpan 30 hari setelah penutupan atau penonaktifan dan penyelesaian transaksi terkait. Ekspor yang dapat dibuat ulang disimpan 7 hari sejak dibuat, log teknis tersamar 30 hari sejak kejadian, dan cadangan terenkripsi 30 hari sejak dibuat. Terapkan kembali penghapusan saat pemulihan sebelum data digunakan. | O-14 menunggu konfirmasi jadwal arsip transaksi dan pajak · [Masa simpan data operasional](../security/SECURITY-AND-PRIVACY.md#masa-simpan-data-operasional-pilot) |
| 15 | **A disetujui.** Satu plafon total untuk Fase 01–06. Operasi dan Platform menyusun estimasi, Keuangan memeriksa, dan pimpinan KEMXTRI yang ditunjuk menyetujui nominal sebelum pengeluaran pertama. Kenaikan perlu disetujui sebelum tim membuat komitmen yang melampaui plafon. | O-15 menunggu nominal, persetujuan aktual dan bukti uji · [Anggaran pilot](BRD.md#anggaran-pilot) |
| 16 | **A disetujui.** Organizer mengelola katalog dan menetapkan satu harga dasar per produk untuk semua outlet dalam Activity. Petugas berizin mengelola stok per outlet. Seluruh terminal outlet menggunakan saldo yang sama. | O-12 · [Aturan katalog dan stok POS](BUSINESS-RULES.md#katalog-harga-dasar-dan-stok-pos) |
| 17 | **A disetujui.** Harga menu sudah mencakup pajak dan biaya layanan wajib. Core menerapkan satu promo organizer dengan potongan nominal atau persentase terbesar per barang. Struk merinci diskon, pajak, biaya layanan dan total yang dibayar. | O-12 · [Harga menu, promo dan struk POS](BUSINESS-RULES.md#harga-menu-promo-dan-struk-pos) |
| 18 | **A disetujui.** Satu metode per struk, tunai atau satu kanal digital Xendit yang lulus uji POS. Retur per barang di outlet asal perlu persetujuan supervisor berizin. Refund mengikuti nilai dan metode pembayaran asal, pada sesi yang memproses retur. Kasir menghitung uang fisik, merekonsiliasi transaksi digital dan menyerahkan selisih kas untuk pemeriksaan supervisor. | O-12 ditutup · O-16 menunggu bukti kanal · [Pembayaran, retur dan kas per sesi](BUSINESS-RULES.md#pembayaran-retur-dan-kas-per-sesi-pos) |
| 19 | **A disetujui.** Saat offline, perangkat terdaftar dengan penugasan petugas, Activity dan titik tugas yang masih berlaku hanya mendukung persiapan, termasuk draf keranjang. Penyerahan gelang, akses venue dan zona, pemakaian benefit, pembayaran dan retur menunggu konfirmasi online Core. | O-13 · [Aturan operasi offline](BUSINESS-RULES.md#operasi-saat-koneksi-terputus-pada-fase-09) |
| 20 | **A disetujui.** Saat tersambung kembali, Core mencocokkan hasil secara otomatis lewat ID operasi asal. Sengketa ditangani supervisor setempat yang berwenang pada Activity dan titik tindakan terkait. Koreksi memerlukan izin sesuai jenis operasi dan tercatat bersama referensi asal. | O-13 ditutup · [Rekonsiliasi dan sengketa](BUSINESS-RULES.md#rekonsiliasi-dan-sengketa-setelah-koneksi-pulih) |

O-02 baru memerlukan keputusan jika ada rencana migrasi domain. O-06 memerlukan sampel cetak dan data printer dari tim produksi. O-16 memerlukan kontrak dan hasil uji versi produk provider. Hasil uji batas UID, refund per kanal, layanan penerbit identitas, beban dan pemulihan juga tetap perlu dicatat oleh tim terkait. Kebijakan penerimaan kiriman O-09 sudah diputuskan.

## Keputusan produk saat implementasi

| Tanggal dan tugas | Keputusan produk | Acuan |
| --- | --- | --- |
| 5 Desember 2026 | **A disetujui.** Setelah periode benefit berakhir, peran berwenang tetap boleh membalik pemakaian yang sah. Setiap koreksi tercatat di audit. Pemakaian baru tetap ditolak. | [FR-21](PRD.md#fr-21) · [F07-03](TASKS.md#f07-03) |
| 5 Desember 2026 · [F04-08](TASKS.md#f04-08), [F04-07](TASKS.md#f04-07) | **A disetujui.** Penerimaan pesanan tetap dicatat lengkap walaupun ada gelang yang sudah diterima layak lalu rusak di penyimpanan sebelum konfirmasi. Pesanan tidak ditahan. Penggantian diproses sebagai kejadian atau tagihan terpisah. | [Aturan stok rusak](BUSINESS-RULES.md#ongkir-penggantian-stok-rusak) |
| 6 Desember 2026 · [F04-08](TASKS.md#f04-08) | **A disetujui.** Gelang pengganti kerusakan penyimpanan yang tiba sesudah pesanan asal dikonfirmasi langsung aktif begitu petugas berizin pada Activity mencatatnya diterima layak. Tanpa kode enam digit baru, dan setiap aktivasi tercatat di audit. | [ADR 0010](../adr/0010-batch-activation.md) · [Aturan stok rusak](BUSINESS-RULES.md#ongkir-penggantian-stok-rusak) |

Salinan acuan [§13.4](../../KEMXTRI.md#134-redemption) versi 1.1.0-draft.78 belum memuat keputusan 5 Desember 2026 di atas. Masukkan saat versi acuan berikutnya diterbitkan.

Salinan acuan [§12.7](../../KEMXTRI.md#127-receipt-confirmation-and-batch-activation) versi 1.1.0-draft.78 belum memuat kedua keputusan di atas, termasuk penanda unit pengganti kerusakan penyimpanan. Salinan itu juga belum memuat pengecualian dari koordinator rilis (6 Desember 2026): perubahan yang hanya menyangkut unit pengganti tersebut, termasuk pencabutan batch atau UID-nya, tidak membatalkan kode konfirmasi pesanan asal yang sudah terbit. Sampai versi acuan berikutnya diterbitkan beserta SHA-256 barunya, ikuti [aturan stok rusak](BUSINESS-RULES.md#ongkir-penggantian-stok-rusak) dan [ADR 0010](../adr/0010-batch-activation.md).

## Keputusan arsitektur

| ADR | Topik | Status dalam sumber |
| --- | --- | --- |
| [0001](../adr/0001-monorepo.md) | Monorepo, separate web/native apps | Accepted direction |
| [0002](../adr/0002-modular-monolith.md) | Multi-Crate Modular Monolith | Accepted direction |
| [0003](../adr/0003-app-naming.md) | Main/Auth/Organizer/Team/Console/Studio/Core | Proposed baseline |
| [0004](../adr/0004-domain-boundaries.md) | Module ownership and layering | Proposed |
| [0005](../adr/0005-database-tenancy.md) | PostgreSQL, schema ownership, tenant isolation | Proposed |
| [0006](../adr/0006-identity-sso.md) | SSO, native login and authorization | Proposed |
| [0007](../adr/0007-api-contracts.md) | REST/OpenAPI and generated SDK | Proposed |
| [0008](../adr/0008-outbox-worker.md) | Durable events, jobs and idempotency | Proposed |
| [0009](../adr/0009-wristband-production.md) | Immutable design, UID, CSV, production | Proposed |
| [0010](../adr/0010-batch-activation.md) | Receipt confirmation and six-digit challenge | Proposed |
| [0011](../adr/0011-credential-entitlements.md) | Ticket/wristband registry and rights | Proposed |
| [0012](../adr/0012-offline-policy.md) | Team online-first and future offline constraints | Proposed |
| [0013](../adr/0013-provider-integrations.md) | Xendit, Biteship, Resend adapters and contracts | Proposed |
| [0014](../adr/0014-repository-layout-erp-and-studio-crates.md) | Repository layout (R-01): ERP as Core modules, Studio crates in Core, crate renames | Accepted |

## Membaca hasil pilot

| Risiko dari blueprint | Bukti penilaian |
| --- | --- |
| Pembayaran berulang atau saldo dipakai dua kali | Rekonsiliasi referensi asli/surplus, refund, pencairan serentak dan perbedaan waktu pelunasan/ketersediaan dana. |
| Klaim identitas atau hak venue terpakai dua kali | Dua checkout dan dua gate serentak. Rekam satu hasil pemenuhan per identitas dan satu check-in. |
| Unit fisik hilang, UID ganda atau stok loket habis | Fixture printer, manifest per kiriman, revokasi UID, serah terima parsial dan pengujian stok nol. |
| Data identitas disimpan melebihi kebutuhan | Uji per tiket serta per jenis data untuk penghapusan, sengketa dan pelepasan penundaan. |
| Antrean perangkat terhenti saat acara | Simulasi gangguan pada jam puncak serta pemulihan cadangan dengan RTO/RPO terukur. |

Untuk setiap fase, catat tanggal evaluasi, pemilik bukti, ID UAT, hasil aktual, isu terbuka dan keputusan rilis. Daftar ini memberi format evaluasi. Hasil lapangan diisi ketika pengujian berlangsung.

[Indeks dokumen](../README.md) · [Sumber KEMXTRI 1.1.0-draft.78](../../KEMXTRI.md)
