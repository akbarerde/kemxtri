# Keamanan, otorisasi dan privasi KEMXTRI

Panduan ini menentukan siapa yang dapat mengambil tindakan sensitif, data apa yang dibutuhkan di lapangan, dan kapan data operasional identitas harus dihapus. Tindak lanjut untuk penyedia identitas, pemeriksaan loket, privasi dan kontrak integrasi tercatat pada O-05, O-11, O-14 dan O-16.

## Identitas, sesi dan hak akses

Core memeriksa autentikasi, izin efektif, kepemilikan, organizer, Activity dan assignment sebelum memberi akses. Satu User dapat berperan berbeda untuk organizer berbeda. Persetujuan organizer bersifat per tenant. Hak lintas tenant memerlukan tujuan dan audit. [§9.1](../../KEMXTRI.md#91-identity-model) · [§9.2](../../KEMXTRI.md#92-authorization)

| Role (proposed) | Scope | Default app |
| --- | --- | --- |
| Platform Admin | Platform administration | Console |
| Verification Officer | Organizer verification | Console |
| Finance Staff | Finance and reconciliation | Console |
| Production Staff | Order production, authorized assets | Console / Studio |
| Design Staff | Authorized projects and artwork | Studio |
| Organizer Owner | Own organizer and policy | Organizer / Team |
| Organizer Admin | Delegated organizer permissions | Organizer / Team |
| Activity Manager | Assigned activity | Organizer / Team |
| Cashier | Assigned outlet/terminal | Team |
| Ticket Exchange Officer | Penukaran di loket untuk Activity yang ditugaskan. Dengan izin penggantian, petugas dapat menangani gelang hilang dan melaksanakan penggantian gelang rusak setelah Supervisor Activity menyetujuinya. | Team |
| Supervisor Activity | Menyetujui penggantian gelang rusak yang dibawa peserta ke loket sebelum masuk atau ke loket di dalam venue setelah check-in, pada Activity yang ditugaskan. | Team |
| Gate Officer | Assigned gate/activity | Team |
| Gate Supervisor | Verifikasi dan koreksi check-in keliru untuk gate dan Activity yang ditugaskan | Team |
| Redemption Officer | Assigned redemption point/activity | Team |
| Customer | Own purchases and account | Main |

MFA diwajibkan bagi seluruh staf internal yang memakai Console/Studio dan pengguna organizer yang dapat mengubah rekening tujuan atau mengajukan pencairan, termasuk melalui delegasi. Web memakai cookie sesi host-only, `HttpOnly`, `Secure`, proteksi CSRF, rotasi dan pencabutan sesi. Native memakai browser sistem, Authorization Code with PKCE dan penyimpanan rahasia OS. Cocokkan callback dengan allowlist serta validasi state, nonce bila berlaku, issuer, audience dan expiry. [§9.2](../../KEMXTRI.md#92-authorization) · [§9.3](../../KEMXTRI.md#93-login-and-sso)

Pilot memakai layanan OIDC yang di-host sendiri pada VPS dengan data di Indonesia. Sesi pembeli di Main memerlukan login ulang setelah 7 hari. Di Organizer, Team, Console dan Studio, minta login ulang setelah 8 jam sejak login atau 30 menit tanpa aktivitas pengguna, mana yang tercapai lebih dahulu. [Keputusan sesi pilot](../adr/0006-identity-sso.md#keputusan-implementasi)

## MFA dan pemulihan akses

| Situasi | Aturan pilot |
| --- | --- |
| Pendaftaran dan penggunaan | Staf internal Console/Studio dan pengguna organizer yang dapat mengubah rekening tujuan atau mengajukan pencairan mengonfirmasi login dengan passkey melalui PIN atau biometrik perangkat. Saat pendaftaran, siapkan passkey kedua di perangkat lain atau pada kunci keamanan. |
| Perangkat utama hilang | Gunakan passkey cadangan yang telah didaftarkan untuk mengakses akun. Izin tetap mengikuti peran dan penugasan pengguna. |
| Seluruh faktor hilang | Petugas KEMXTRI yang berwenang memverifikasi pemilik akun. Setelah verifikasi berhasil, cabut seluruh sesi dan faktor lama. Pengguna harus mendaftarkan kembali MFA beserta cadangannya sebelum memperoleh akses sensitif. |

[Keputusan wawancara nomor 3](../business/ROADMAP-AND-DECISIONS.md#wawancara-kesiapan-implementasi) · [Uji MFA dan pemulihan](../architecture/TEST-AND-UAT-PLAN.md#mfa-dan-pemulihan-akun-pilot)

## Matriks akses berdasarkan tujuan

| Data/kegiatan | Akses dan tujuan | Bukti yang dapat disimpan |
| --- | --- | --- |
| Akun pembeli | Pengguna mengelola akun dan pembeliannya. Penambahan identitas usaha, pajak dan bank terjadi saat pengajuan organizer. | Referensi akun, transaksi dan status yang diperlukan. |
| Dokumen verifikasi organizer | Pengaju serta petugas pemeriksa yang memiliki scope terkait. Petugas lain menangani banding penolakan. | Bukti identitas, rekening dan NPWP sesuai jenis organizer, ditambah NIB untuk Organization. Lampiran disimpan privat dengan akses sesuai tujuan. Catat alasan, putaran, waktu dan keputusan. [FR-02](../business/PRD.md#fr-02) |
| Tiket dan identitas peserta | Petugas loket yang ditugaskan mencocokkan nama lengkap, jenis identitas, NIK atau paspor dan negara penerbit. | Referensi e-ticket, jenis bukti, hasil, petugas dan waktu. Terapkan juga pada verifikasi gagal, penggantian, pembaruan paspor dan eskalasi. |
| Bukti fisik/digital peserta | Dokumen fisik asli diperlihatkan. Untuk identitas digital atau bukti resmi penghubung nomor paspor, petugas loket berwenang menggunakan kanal resmi yang sudah diuji untuk penerbit, dokumen dan tujuan tersebut. | Tidak menyimpan salinan dokumen, foto, hasil pindai atau tangkapan layar di tiket, catatan maupun kasus. |
| Eskalasi pemeriksaan loket | Petugas KEMXTRI yang ditugaskan pada kasus memeriksa bukti yang belum terverifikasi atau perbedaan data di luar prosedur koreksi. Tindakan yang memerlukan verifikasi dilanjutkan setelah syarat buktinya terpenuhi. | Gunakan referensi e-ticket, jenis bukti, hasil, petugas dan waktu. Untuk koreksi yang sah, catat juga alasan serta referensi perubahan. [Aturan verifikasi dan eskalasi](../business/BUSINESS-RULES.md#verifikasi-identitas-dan-eskalasi-di-loket) |
| Gate | Petugas mendapat keputusan akses gelang, scope dan alasan. Supervisor yang ditugaskan pada gate/Activity dapat mengoreksi check-in yang keliru. | Catatan scan dan koreksi terkait. Nomor identitas lengkap dikecualikan. |
| Kasus sengketa identitas | Hanya petugas KEMXTRI yang ditugaskan pada kasus dan e-ticket terkait boleh menyetujui penundaan penghapusan. | Kasus, e-ticket, jenis data, alasan, petugas, waktu persetujuan dan akhir penundaan. |
| Ekspor produksi dan artwork | Studio/petugas berwenang memperoleh aset atau data batch yang diperlukan melalui akses terbatas waktu. | Checksum, versi, petugas dan audit unduhan. Dataset QR dilindungi. |
| Kelulusan QC batch | Di Studio, hanya petugas dengan izin QC yang dapat meluluskan batch yang dicetak orang lain. Core memeriksa identitas pelulus terhadap operator pada batch itu, termasuk ketika pengguna memegang kedua izin. | Referensi batch, operator cetak, petugas QC, waktu dan hasil pemeriksaan. Tim pemenuhan membaca hasil di Console. |
| Keuangan | Pemilik izin terkait mengelola rekening/payout. Tim keuangan merekonsiliasi pembayaran dan setoran per Activity. | Ref transaksi, nominal, status, pelaku dan alasan yang diperlukan. Masking diterapkan pada nomor rekening. |
| Produk dan stok POS Fase 08 | Organizer berizin mengelola katalog, harga menu dan promo barang pada Activity miliknya. Petugas dengan izin stok mengelola saldo pada outlet yang ditugaskan. Kasir menjual melalui sesi dan terminal sesuai penugasan. | Referensi organizer, Activity, outlet, produk, operasi dan petugas untuk menelusuri perubahan serta penjualan. [Aturan POS](../business/BUSINESS-RULES.md#katalog-harga-dasar-dan-stok-pos) |
| Retur dan kas POS Fase 08 | Kasir memproses retur pada sesi aktif di outlet asal serta mencatat kas dan hitungan fisik sesinya. Supervisor dengan izin pada outlet tersebut menyetujui retur dan memeriksa selisih kas. Core memeriksa izin dan lingkup outlet untuk setiap tindakan. | Tautkan struk asal, baris barang, jumlah, nilai, kondisi barang, persetujuan, sesi pelaksana, referensi refund, hitungan fisik serta pemeriksaan selisih ke petugas dan waktunya. [Aturan retur dan kas](../business/BUSINESS-RULES.md#pembayaran-retur-dan-kas-per-sesi-pos) |

[§10.1](../../KEMXTRI.md#101-pendaftaran-pembeli-dan-pengajuan-organizer) · [§12.5](../../KEMXTRI.md#125-production-package-and-csv) · [§13.2](../../KEMXTRI.md#132-ticket-marketplace) · [§19](../../KEMXTRI.md#19-security-and-privacy)

## Akses perangkat offline Fase 09

1. Sebelum kehilangan koneksi, Core memverifikasi registrasi perangkat, sesi petugas dan penugasan pada Activity serta titik tugas. PWA menyimpan referensi perangkat dan penugasan, versi kebijakan dan batas berlakunya. Batasi data lokal pada katalog yang ditugaskan, draf dan referensi operasi yang diperlukan. Nomor identitas lengkap dan salinan bukti peserta tidak diperlukan untuk persiapan.
2. Kunci akses lokal saat sesi, penugasan atau kebijakan kedaluwarsa. Saat logout, bersihkan data lokal milik sesi sejauh memungkinkan. Pencabutan di Core berlaku di server sejak dicatat. Perangkat yang sedang terputus menerapkan pencabutan saat kembali tersambung, lalu menutup akses dan membersihkan data terkait. Pengguna berikutnya tidak dapat membuka draf atau antrean petugas sebelumnya.
3. Sebelum memberikan hasil operasi atau melanjutkan draf, Core memeriksa kembali registrasi, izin petugas dan titik tugas. Catatan audit mengaitkan referensi perangkat, operasi, petugas, Activity, titik tugas dan hasil. [Aturan operasi offline](../business/BUSINESS-RULES.md#operasi-saat-koneksi-terputus-pada-fase-09) · [§18](../../KEMXTRI.md#18-offline-operations)
4. Supervisor setempat memeriksa sengketa yang masuk dalam penugasannya. Untuk koreksi check-in, Core memeriksa izin koreksi, Activity dan gate tempat check-in asal tercatat. Simpan referensi operasi, petugas pemeriksa, waktu, alasan, keputusan dan referensi koreksi bila ada. Petugas gate melihat hasil dan alasan yang diperlukan untuk melayani peserta. Nomor identitas lengkap tetap dibatasi pada tujuan pemeriksaan loket atau kasus yang berwenang. [Rekonsiliasi dan sengketa](../business/BUSINESS-RULES.md#rekonsiliasi-dan-sengketa-setelah-koneksi-pulih)

## Tampilan data dan pemberitahuan pilot

Setelah pembelian, nama Ticket Holder, referensi e-ticket dan status penukaran dapat dilihat pembeli pada pesanannya sendiri serta organizer berizin pada daftar peserta Activity terkait. Nomor identitas mengikuti tujuan tampilan.

| Tampilan | Data yang dapat dilihat |
| --- | --- |
| Pesanan pembeli | Maksimal empat karakter terakhir NIK atau paspor tiap peserta dalam pesanan. Sebagian nomor selalu disembunyikan, termasuk untuk nomor pendek. Bila nomor sudah dihapus, gunakan referensi e-ticket. |
| Daftar peserta organizer | Nama, referensi e-ticket dan status penukaran. Seluruh nomor identitas disembunyikan, termasuk empat karakter terakhir. |
| Loket, kasus dan gate | Petugas loket yang ditugaskan dapat mencocokkan nomor lengkap pada tiket saat verifikasi. Petugas KEMXTRI yang ditugaskan pada kasus mendapat akses sesuai bukti yang perlu diperiksa. Gate menerima keputusan akses, cakupan dan alasan. |
| Ringkasan organizer | Nomor rekening dan NPWP disamarkan. Akses ke isian dan bukti lengkap mengikuti izin serta tujuan verifikasi pengajuan atau pengelolaan rekening. |

Terapkan batas tersebut saat Core membentuk respons untuk setiap tampilan. QR, email, CSV produksi, analitik dan log mengecualikan nomor identitas lengkap. Tautan pemberitahuan pada e-ticket dapat dibuka tanpa akun dan hanya memuat informasi umum.

| Siapa dan kapan | Isi pemberitahuan |
| --- | --- |
| Organizer saat mengajukan profil | Jelaskan penggunaan identitas dan dokumen pajak untuk verifikasi usaha serta rekening untuk verifikasi dan pencairan. Sebutkan pihak berwenang sesuai fungsi dan cara mengajukan perbaikan pada pengajuan terkait. |
| Pembeli sebelum mengisi data peserta di checkout | Jelaskan bahwa nama, jenis dan nomor identitas mengikat satu tiket kepada satu pemegang, mencegah pemesanan ganda dalam Activity dan memungkinkan pemeriksaan di loket. Jelaskan tampilan pembeli dan organizer, siapa yang boleh memeriksa nomor lengkap, serta cara meminta koreksi untuk orang yang sama. |
| Ticket Holder melalui tautan pada e-ticket, termasuk peserta tanpa akun | Jelaskan tujuan pencocokan identitas, data yang dapat dilihat pembeli, organizer, loket dan gate, serta cara meminta koreksi kepada petugas berwenang dengan referensi e-ticket. |

[Aturan verifikasi dan koreksi](../business/BUSINESS-RULES.md#verifikasi-identitas-dan-eskalasi-di-loket) · [Uji tampilan dan pemberitahuan](../architecture/TEST-AND-UAT-PLAN.md#tampilan-data-dan-pemberitahuan-pilot)

## Retensi nomor lengkap dan catatan loket

| Objek | Pemicu/waktu penghapusan | Cakupan pengecualian |
| --- | --- | --- |
| NIK atau nomor paspor lengkap dari data operasional e-ticket | Hapus segera setelah Activity resmi selesai atau dibatalkan **dan** seluruh layanan loket Activity berakhir. | Penundaan sah yang secara spesifik mencakup data tersebut pada tiket itu. |
| Nomor lengkap paspor lama dan baru | Terapkan pemicu di atas pada masing-masing nomor yang masih disimpan. | Periksa persetujuan untuk nomor yang bersangkutan. |
| Catatan pemeriksaan loket | Hapus setelah 30 hari kalender, dihitung dari yang lebih akhir antara penutupan resmi Activity dan akhir layanan loket, dalam zona waktu Activity. | Penundaan khusus catatan itu. Pembacaan catatan dan retry penutupan mempertahankan tenggat semula. |

**Contoh waktu.** Jika Activity resmi selesai 7 Desember pukul 21.00 dan loket terakhir tutup 8 Desember pukul 01.00 dalam zona Activity, pemicu penghapusan nomor lengkap adalah 8 Desember pukul 01.00. Catatan pemeriksaan mencapai 30 hari kalender pada 7 Januari pukul 01.00 dalam zona yang sama, dengan asumsi tidak ada penundaan sah. [§19](../../KEMXTRI.md#19-security-and-privacy)

## Masa simpan data operasional pilot

Hapus data operasional berikut ketika masa simpannya tercapai. Hitung dalam hari kalender dari peristiwa pada baris masing-masing.

| Data | Awal perhitungan | Masa simpan |
| --- | --- | ---: |
| Salinan kerja dokumen verifikasi organizer | Pengajuan sudah tuntas, termasuk penyelesaian banding apabila diajukan. | 90 hari |
| Profil pembeli yang akunnya ditutup | Waktu yang lebih akhir antara penutupan akun dan penyelesaian transaksi terkait, termasuk refund yang masih berjalan. | 30 hari |
| Data rekening organizer yang dinonaktifkan | Waktu yang lebih akhir antara penonaktifan rekening dan penyelesaian transaksi terkait, termasuk pencairan yang masih berjalan. | 30 hari |
| Berkas ekspor produksi yang dapat dibuat ulang | Berkas dibuat. Unduhan ulang memakai waktu pembuatan yang sama. | 7 hari |
| Log teknis yang sudah disamarkan | Peristiwa dalam log terjadi. | 30 hari |
| Cadangan terenkripsi | Salinan cadangan dibuat. | 30 hari |

Pada penghapusan berkas ekspor, pertahankan referensi batch dan revisi yang diperlukan untuk membuat ulang berkas sesuai persetujuan cetak. Tim Keuangan dan Privasi mengonfirmasi jadwal tersendiri untuk arsip transaksi dan pajak sebelum pilot, sesuai kewajiban yang berlaku dan kontrak penyedia.

Saat memulihkan cadangan, pulihkan juga transaksi terkonfirmasi serta keputusan penghapusan, penundaan dan pelepasan yang terjadi setelah cadangan dibuat. Sebelum data hasil pemulihan kembali digunakan, terapkan penghapusan yang sudah dilakukan atau jatuh tempo. Untuk identitas dan catatan loket, periksa penundaan yang masih sah per tiket dan jenis data. Verifikasi bahwa ikatan gelang serta check-in terkonfirmasi tetap dapat dipulihkan. [Uji masa simpan dan pemulihan](../architecture/TEST-AND-UAT-PLAN.md#masa-simpan-data-operasional-pilot) · [Target pemulihan](../business/PRD.md#nfr-02)

## Penundaan karena sengketa

1. Saat data masih tersedia, validasi penugasan petugas KEMXTRI pada kasus dan tiket terkait. Pilih jenis data yang memang masih diperlukan, misalnya nomor paspor lama atau catatan pemeriksaan.
2. Catat alasan dan waktu, lalu tautkan keputusan ke tiket dan kasus tanpa menyalin nomor lengkap. Tiket lain dalam pesanan mengikuti tenggatnya sendiri.
3. Ketika pemeriksaan selesai menggunakan suatu data, catat akhir penundaan untuk data itu walau kasus masih berjalan. Cek apakah masih ada penundaan sah lain untuk data dan tiket yang sama.
4. Jika tidak ada lagi penundaan, hapus segera bila tenggat asal terlewati, atau pertahankan tenggat asal bila masih akan datang. Retry dapat mengembalikan catatan keputusan tanpa memulihkan data yang telah dihapus.

## Kendali teknis dan pemeriksaan

| Permukaan | Kendali dan bukti |
| --- | --- |
| QR, CSV, email, analitik dan log | QR hanya pengenal untuk resolusi server. Jaga nomor lengkap, OTP, token, rekening dan dataset privat dari saluran umum. Sanitasi serta uji field CSV terhadap formula spreadsheet. |
| Upload dan unduhan | Validasi ukuran/tipe dan format aktif, gunakan storage privat, malware scanning bila sesuai, batasi URL unduhan dan catat akses sensitif. |
| Challenge penerimaan | Enam digit, verifier terproteksi seperti keyed HMAC, maksimal lima percobaan per challenge plus rate limit kumulatif. Uji penerima lain, resend dan alokasi yang berubah. Perubahan yang hanya menyangkut [unit pengganti kerusakan penyimpanan](../business/BUSINESS-RULES.md#ongkir-penggantian-stok-rusak) tidak membatalkan kode. |
| Webhook dan pembayaran | Secret store backend, validasi notifikasi sesuai produk, durable acceptance, idempotensi dan rekonsiliasi sebelum menampilkan status final. |
| Audit | Catat aktor, aksi, target, tenant, Activity, waktu, hasil dan alasan. Lindungi catatan append-oriented, batasi pencarian/ekspor dan uji masking. |
| Isolasi dan operasi | Uji akses lintas tenant dan scope penugasan, pemulihan backup terenkripsi, pencabutan sesi dan akses administratif. Jika RLS dipakai, uji koneksi pool serta konteks transaksi. |

Gunakan data sintetis untuk menguji tampilan per peran, penghapusan, pelepasan penundaan dan akses gate. Daftar layanan penerbit beserta bukti uji masih diperlukan pada O-11. Konfirmasi jadwal arsip transaksi dan pajak serta validasi kewajiban terkait tercatat pada O-14. [§12.7](../../KEMXTRI.md#127-receipt-confirmation-and-batch-activation) · [§14.3](../../KEMXTRI.md#143-data-isolation-and-read-models) · [§19](../../KEMXTRI.md#19-security-and-privacy) · [§21.2](../../KEMXTRI.md#212-testing-strategy) · [§23.2](../../KEMXTRI.md#232-daftar-keputusan-terbuka) · [Katalog UAT](../architecture/TEST-AND-UAT-PLAN.md)

[Indeks dokumen](../README.md) · [Sumber KEMXTRI 1.1.0-draft.78](../../KEMXTRI.md)
