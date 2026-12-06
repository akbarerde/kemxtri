# Aturan bisnis dan perhitungan KEMXTRI

Gunakan matriks berikut ketika satu peristiwa dapat memberi hasil yang berbeda menurut waktu, status, kuota atau pendanaan. Sebutan “lunas” merujuk pada pembayaran yang cocok dengan referensi, nominal, mata uang dan waktu berhasil yang dikonfirmasi penyedia.

## Waktu yang dipakai untuk mengambil keputusan

| Keputusan | Waktu acuan | Batas |
| --- | --- | --- |
| Pengajuan, perbaikan, atau banding organizer lengkap | Waktu lengkap diterima, kalender dan zona proses | Jam yang sama pada hari kerja ketiga berikutnya. Perbaikan lengkap memulai putaran baru. Banding pada pengajuan ditolak hanya sekali dan diputus petugas lain. |
| Pembayaran gelang | Waktu berhasil provider dibandingkan dengan tenggat invoice gelang | Jika tepat pada tenggat, gunakan tarif tagihan asal. |
| Reservasi e-ticket | Waktu instruksi bayar tersedia bagi pembeli | 15 menit untuk seluruh metode. Kuota dan klaim semua peserta dipegang bersama. |
| Refund sukarela | Waktu pengajuan diterima terhadap waktu mulai terjadwal dalam zona Activity | Pengajuan tepat 48 jam sebelum mulai masih memenuhi syarat waktu. |
| Pembatalan atau penghentian Activity | Waktu mulai aktual yang dicatat petugas berwenang | Gate yang dibuka dini dan jam mulai terjadwal tidak menentukan acara sudah dimulai. |
| Pencairan sisa normal | Konfirmasi selesai aktual oleh petugas yang ditunjuk | Sebelum konfirmasi, plafon 30% masih berlaku meski jadwal akhir telah lewat. |
| Tenggat setoran | Pemberitahuan kekurangan pertama yang berhasil dikirim | Jam yang sama hari kerja berikutnya. Notifikasi ulang mempertahankan tenggat. |

[§10.2](../../KEMXTRI.md#102-state-machine-and-sla) · [§11](../../KEMXTRI.md#11-activity-management) · [§12.2](../../KEMXTRI.md#122-order-flow) · [§13.2](../../KEMXTRI.md#132-ticket-marketplace) · [§16.1](../../KEMXTRI.md#161-xendit)

### Kalender kerja pilot

Verifikasi organizer dan setoran kekurangan dana refund memakai satu kalender WIB (`Asia/Jakarta`). Hari kerja adalah Senin–Jumat, kecuali libur nasional Indonesia dan cuti bersama. Petugas melayani pukul 09.00–17.00 WIB pada hari kerja. Sistem menerima pengajuan dan mencatat kejadian daring selama 24 jam.

Untuk pengajuan, perbaikan, dan banding lengkap, hitung tiga hari kerja setelah tanggal penerimaan. Untuk setoran, hitung satu hari kerja setelah tanggal pemberitahuan kekurangan pertama yang berhasil dikirim. Gunakan jam kejadian sebenarnya dalam WIB, termasuk ketika terjadi di luar jam layanan atau pada hari libur. Pemberitahuan ulang merujuk pada tenggat setoran semula.

Contoh dengan Senin sebagai cuti bersama dan Selasa–Kamis sebagai hari kerja. Pengajuan lengkap pada Jumat pukul 20.00 WIB jatuh tempo Kamis pukul 20.00 WIB. Jika pemberitahuan setoran pertama berhasil dikirim pada Jumat pukul 20.00 WIB, tenggat setorannya Selasa pukul 20.00 WIB. [Uji kalender kerja](../architecture/TEST-AND-UAT-PLAN.md#kalender-verifikasi-dan-setoran)

## Penomoran gelang

| Bagian | Aturan pilot |
| --- | --- |
| Prefix pada nomor cetak atau UID QR | Boleh kosong atau berisi hingga 4 karakter ASCII dari A–Z dan 0–9. Ubah huruf a–z menjadi kapital sebelum pratinjau. Tolak karakter lain. |
| Bagian angka | Tambahkan nol di kiri hingga lebar yang dipilih. Lebar maksimal adalah 6 digit untuk nomor cetak dan 10 digit untuk UID QR, di luar prefix. Pertahankan nol di pratinjau, CSV dan hasil cetak. |
| Nomor urut cetak | Satu item pesanan memiliki satu rentang berurutan dari nomor awal yang disetujui. Alokasikan bagian rentang itu ke tiap batch. Item lain boleh memakai rentang cetak yang sama, termasuk pada Activity yang sama. |
| UID QR gelang | Kode lengkap yang dipindai, setelah prefix dan bagian angka digabungkan, hanya boleh merujuk ke satu unit di seluruh KEMXTRI. Periksa keunikan lintas item, batch, organizer dan Activity. |

Contoh untuk satu item berisi 1.000 gelang dengan prefix `vip`, nomor awal 1 dan lebar enam digit. Pratinjau menampilkan `VIP000001`. Jika diproduksi 600 lalu 400, batch pertama berakhir di `VIP000600`. Batch kedua dimulai di `VIP000601` dan berakhir di `VIP001000`. Ekspor ulang memakai nomor dan UID unit yang sudah tersimpan. [Uji penomoran gelang](../architecture/TEST-AND-UAT-PLAN.md#penomoran-gelang-per-item)

## Tarif dan kapasitas pesanan gelang

Sebelum invoice, cadangkan seluruh kuantitas di setiap ruang UID yang dibutuhkan. Jika satu ruang kurang, hentikan checkout sebelum pembayaran. Nomor urut cetak dan UID QR memiliki batas masing-masing. Barang tanpa QR tidak memakai reservasi UID. [§12.2](../../KEMXTRI.md#122-order-flow) · [§12.4](../../KEMXTRI.md#124-number-and-uid-generation)

| Waktu lunas | Kapasitas QR jika diperlukan | Harga satuan tiap item dan ongkir | Hasil seluruh pesanan |
| --- | --- | --- | --- |
| Tepat waktu, termasuk webhook terlambat | Cadangan ada atau bisa dipulihkan seluruhnya | Gunakan tagihan asal | Konfirmasi satu kali sesuai harga dan ongkir asal. |
| Tepat waktu, cadangan dilepas | Satu ruang kurang | Gunakan tagihan asal | Tutup, alokasi 0 UID dan satu refund penuh termasuk ongkir. |
| Lewat tenggat | Satu ruang kurang | Tarif apa pun | Tutup, 0 UID di semua ruang, satu refund penuh termasuk ongkir, tanpa produksi. |
| Lewat tenggat | Seluruhnya cukup atau tanpa QR | Setiap komponen tetap | Konfirmasi pesanan asal satu kali. |
| Lewat tenggat | Seluruhnya cukup atau tanpa QR | Sedikitnya satu komponen naik | Tutup, refund penuh termasuk ongkir, tawarkan checkout baru. Berlaku pula bila total tetap atau turun. |
| Lewat tenggat | Seluruhnya cukup atau tanpa QR | Ada penurunan dan setiap komponen lainnya tetap atau turun | Konfirmasi pesanan asal dengan tarif baru dan catat satu refund terinci atas selisih. |

Bandingkan harga satuan pada varian dan kuantitas yang sama serta ongkir pada alamat dan layanan yang sama. Untuk baris terakhir, selisih = jumlah dari `(harga satuan asal − harga satuan baru) × kuantitas` setiap item, ditambah `ongkir asal − ongkir baru` satu kali. Checkout baru memeriksa kembali harga, ongkir dan kuantitas yang dapat dipenuhi.

## Pembatalan gelang dan ongkir

| Tindakan | Syarat saat dicatat | Perhitungan |
| --- | --- | --- |
| Batalkan pesanan lunas | Belum ada item yang pernah masuk `IN_PRODUCTION`. Pemeriksaan/desain disetujui masih dapat dibatalkan. | Pembayaran asal termasuk ongkir dikurangi seluruh refund yang telah dialokasikan. Biaya peninjauan dan pembatalan Rp0. |
| Batalkan satu item | Seluruh kuantitas item dipilih, belum ada batch item itu pernah masuk produksi fisik. | Harga yang dibayar untuk item itu dikurangi alokasi refund harga item yang sama, ditambah selisih ongkir tambahan. |
| Hitung ongkir tambahan | Masih ada item yang dikirim | `max(0, ongkir pada pembayaran asal − ongkir baru untuk semua item tersisa − refund ongkir yang sudah dialokasikan)`. Gunakan alamat dan layanan asal. |
| Batalkan item terakhir yang memenuhi syarat | Seluruh item kini batal sebelum produksi | Tutup pesanan dan kembalikan seluruh sisa pembayaran termasuk sisa ongkir. |

Contoh perhitungan ilustratif. Item A dibayar Rp150.000 dan sudah memperoleh penyesuaian harga Rp10.000. Ongkir asal Rp30.000, sebelumnya telah dialokasikan refund ongkir Rp4.000, dan ongkir untuk item tersisa Rp20.000. Tambahan refund menjadi Rp140.000 untuk item dan Rp6.000 untuk ongkir, total Rp146.000.

Pembatalan bersaing secara atomik dengan mulai produksi. Cabut batch yang sudah terbentuk untuk item batal, hentikan pekerjaannya, dan keluarkan item dari alokasi kiriman. Pesanan lain serta item yang tetap dipesan melanjutkan siklus masing-masing. Catatan pembayaran asal tetap `PAID`. [§12.2](../../KEMXTRI.md#122-order-flow) · [§12.5](../../KEMXTRI.md#125-production-package-and-csv) · [§12.6](../../KEMXTRI.md#126-independent-state-machines)

## Ongkir penggantian stok rusak

Jika gelang sudah diterima layak, lalu rusak saat disimpan organizer sebelum ditautkan ke e-ticket, organizer menanggung harga gelang pengganti dan 100% ongkir tambahan yang benar-benar timbul.

| Cara mengirim pengganti | Ongkir tambahan bagi organizer |
| --- | --- |
| Kiriman khusus untuk unit pengganti | Seluruh ongkir aktual kiriman tersebut. Satu kiriman dengan dua gelang pengganti dan ongkir Rp40.000 dikenai total ongkir Rp40.000. |
| Digabung dengan kiriman terjadwal | Selisih positif antara ongkir kiriman dengan pengganti dan ongkir kiriman yang sama tanpa pengganti. Jika ongkir naik dari Rp25.000 menjadi Rp35.000, biaya tambahan Rp10.000. Jika ongkir tetap atau turun, biaya tambahan Rp0. |

Kerusakan di penyimpanan sebelum penerimaan pesanan dikonfirmasi tidak membatalkan kelengkapan penerimaan. Unit tetap dihitung sebagai sudah diterima layak, pesanan dapat dikonfirmasi, dan unit rusak tetap tidak bisa ditukar sesudah batch aktif. Penggantian diproses sebagai kejadian atau tagihan terpisah tanpa menahan pesanan. Unit pengganti kerusakan penyimpanan tidak menambah hitungan kelengkapan pesanan asal dan baru siap ditukar setelah diterima layak, lolos QC, dan konfirmasi pesanan asal tersimpan. Pengganti yang tiba sesudah konfirmasi langsung aktif begitu petugas berizin pada Activity mencatatnya diterima layak, tanpa kode enam digit baru, dan setiap aktivasi tercatat di audit. Perubahan yang hanya menyangkut unit pengganti ini, termasuk alokasi kirimannya serta pencabutan batch atau UID pengganti, tidak membatalkan kode konfirmasi pesanan asal yang sudah terbit. [ADR 0010](../adr/0010-batch-activation.md)

Tim pemenuhan mengaitkan ongkir dengan laporan dan kiriman agar pengulangan proses merujuk pada biaya yang sudah dicatat. Untuk kekurangan atau kerusakan sebelum penerimaan, KEMXTRI menanggung gelang dan ongkir penggantian yang disetujui. [Uji ongkir penggantian stok](../architecture/TEST-AND-UAT-PLAN.md#ongkir-penggantian-stok-rusak)

## Penerbitan tiket dan keunikan identitas

| Kondisi | Keputusan |
| --- | --- |
| Satu peserta muncul dua kali di rombongan atau sudah diklaim di Activity yang sama | Tolak alokasi yang bentrok sebelum pembayaran, lintas akun pembeli dan jenis tiket. Lindungi identitas pembeli lain. |
| Pembayaran terverifikasi dan seluruh alokasi masih dikuasai | Terbitkan seluruh tiket sekali. Satu tiket, satu Ticket Holder. Setiap e-ticket mendapat nomor urut permanen dalam Activity. |
| Tepat waktu, reservasi lama lepas, seluruh kuota dan identitas tersedia | Cadangkan kembali serta terbitkan seluruh pesanan dalam satu transaksi. |
| Tepat waktu, kuota cukup, identitas hanya terhalang reservasi aktif lain | Tunggu sisa masa reservasi yang menghalangi. Setelah semuanya lepas, coba seluruh alokasi sekali. Retry mempertahankan tenggat. |
| Tepat waktu tetapi identitas sudah bertiket, kuota terjual habis atau realokasi akhir gagal | Tutup pesanan dan mulai satu refund penuh termasuk biaya layanan. Tiket sah milik orang lain tetap dapat digunakan. |
| Pembayaran benar-benar lewat tenggat | Coba alokasikan kembali seluruh rombongan segera. Jika satu kuota atau identitas tidak tersedia, mulai satu refund penuh termasuk biaya layanan. |
| Data provider belum cocok | Tahan penerbitan untuk rekonsiliasi. Satu transaksi provider surplus ditangani sendiri. |

Gunakan NIK bagi yang memiliki NIK, termasuk pemegang paspor. Bagi peserta tanpa NIK gunakan nomor dan negara penerbit paspor. Pembaruan paspor harus membuktikan orang yang sama, memastikan acuan baru bebas, dan mempertahankan kedua alias selama klaim aktif. Pembetulan salah ketik perlu petugas, alasan, waktu dan riwayat. Pemindahtanganan ditolak. [§13.2](../../KEMXTRI.md#132-ticket-marketplace) · [§14.1](../../KEMXTRI.md#141-database-ownership)

### Verifikasi identitas dan eskalasi di loket

| Situasi | Keputusan |
| --- | --- |
| Nama, jenis dan nomor identitas cocok | Petugas loket berwenang pada Activity tersebut dapat menyelesaikan pemeriksaan dokumen fisik asli. Untuk identitas digital resmi, petugas memeriksa keasliannya melalui aplikasi atau portal resmi dalam daftar kanal yang telah diuji KEMXTRI untuk penerbit dan jenis dokumen tersebut. |
| Nomor paspor diperbarui | Periksa paspor baru bersama paspor lama yang cocok, atau paspor baru bersama bukti resmi penerbit yang menghubungkan kedua nomor. Pada jalur bukti penerbit, gunakan kanal dalam daftar yang telah diuji untuk memverifikasi bukti penghubung. Setelah orangnya cocok dan acuan baru bebas di Activity yang sama, petugas berizin dapat memperbarui e-ticket semula. |
| Bukti belum terverifikasi atau perbedaan data di luar prosedur koreksi | Teruskan kasus dengan referensi e-ticket ke petugas KEMXTRI yang ditugaskan. Tunda tindakan yang memerlukan bukti itu. Status tiket, klaim identitas, ikatan gelang dan pemakaian hak tetap tercatat. Bila kanal digital terganggu, peserta dapat memperlihatkan dokumen fisik asli yang memenuhi syarat atau kembali setelah kanal pulih. |

Eskalasi mengikuti syarat bukti dan pemeriksaan duplikasi yang sama. Untuk pemeriksaan loket maupun eskalasi, catat referensi e-ticket, jenis bukti, hasil, petugas dan waktu. Peserta cukup memperlihatkan dokumen. Foto, salinan dan nomor identitas lengkap tidak disertakan dalam catatan atau lampiran kasus. [Aturan akses](../security/SECURITY-AND-PRIVACY.md#matriks-akses-berdasarkan-tujuan) · [Uji verifikasi di loket](../architecture/TEST-AND-UAT-PLAN.md#verifikasi-identitas-dan-eskalasi-di-loket)

## Refund e-ticket menurut sebab

| Kejadian | Nominal pengembalian |
| --- | --- |
| Pembayaran terverifikasi dan seluruh pesanan gagal diterbitkan sesuai aturan alokasi di atas | Seluruh pembayaran untuk pesanan itu, termasuk biaya layanan yang dibayar. |
| Refund sukarela disetujui untuk e-ticket yang memenuhi syarat | Harga e-ticket setelah diskon. Biaya layanan yang ditagihkan terpisah tetap dikenakan. |
| Organizer membatalkan Activity sebelum waktu mulai aktual | Harga setelah diskon untuk setiap e-ticket lunas yang memenuhi syarat, termasuk milik peserta yang sudah masuk lebih awal. Biaya layanan terpisah tetap dikenakan. |
| Activity dihentikan permanen setelah waktu mulai aktual | Persentase hasil peninjauan KEMXTRI untuk hak program terkait, dari 0% sampai 100% atas harga e-ticket setelah diskon. |

Untuk refund sukarela, cocokkan pembayaran, tenggat dan status belum ditukar. Pilih tiket per individu. Bila terjadi ketidaksesuaian, tahan penukaran tiket itu dan pertahankan klaim selama pemeriksaan. Persetujuan mencabut QR tiket dan mencatat refund sekali. Penolakan hanya melepaskan penahanan kasus itu. Pembelian ulang mensyaratkan penjualan terbuka, pembatalan disetujui, refund selesai, QR lama dicabut, tiket lama belum pernah ditukar, dan kuota/klaim tersedia.

Pembatalan sebelum mulai aktual memulai refund otomatis untuk setiap tiket lunas, termasuk peserta yang sudah check-in dini. Untuk penghentian permanen setelah mulai, bandingkan program yang dijanjikan saat pembelian dengan pelaksanaannya. Hak program sama mendapat persentase sama. Beri tahu pembeli tentang dasar dan nominal meski 0%. Semua cabang memeriksa kewajiban yang sudah ada untuk menghindari refund ganda. [§11](../../KEMXTRI.md#11-activity-management) · [§13.2](../../KEMXTRI.md#132-ticket-marketplace) · [§16.1](../../KEMXTRI.md#161-xendit)

## Bagian penjualan tiket per transaksi

Untuk setiap pembayaran yang melunasi pesanan tiket yang berhasil diterbitkan, organizer memperoleh total harga tiket setelah diskon. Biaya layanan yang ditampilkan terpisah di checkout menjadi bagian KEMXTRI. KEMXTRI menanggung seluruh biaya pemrosesan pembayaran, termasuk selisih saat biaya penyedia melebihi biaya layanan.

1. Jumlahkan harga setelah diskon untuk seluruh tiket dalam transaksi. Bulatkan bagian organizer **sekali per transaksi** ke rupiah terdekat. Pecahan di bawah Rp0,50 dibulatkan ke bawah dan pecahan mulai Rp0,50 dibulatkan ke atas. Gunakan perhitungan eksak.
2. Hitung dana neto sebagai pembayaran bruto dikurangi biaya pemrosesan aktual satu kali. Bagian KEMXTRI adalah dana neto dikurangi bagian organizer yang sudah dibulatkan. Catat hasil negatif sebagai biaya yang ditanggung KEMXTRI.
3. Jumlahkan bagian yang sudah dibukukan per transaksi untuk laporan Activity. Gunakan referensi pembayaran asal agar pengiriman ulang konfirmasi tidak menambah penjualan. Dasar pencairan memperhitungkan dana yang sudah tersedia, penyesuaian dan kewajiban refund.

Dalam contoh ini, pembeli membayar Rp105.000 untuk tiket Rp100.000 dan biaya layanan Rp5.000. Jika biaya penyedia Rp3.000, bagian organizer Rp100.000 dan bagian KEMXTRI Rp2.000. Nominal refund pembeli mengikuti alasan refund dan harga yang tersimpan saat pembelian. [Aturan refund](#refund-e-ticket-menurut-sebab) · [Uji pembagian hasil](../architecture/TEST-AND-UAT-PLAN.md#bagian-penjualan-tiket-per-transaksi)

## Pencairan, setoran dan urutan pendanaan

1. Hitung dasar sebagai total kumulatif bagian organizer dari penjualan yang benar-benar tersedia per Activity setelah penyesuaian, sebelum pengurangan pencairan terdahulu. Pisahkan surplus dan dana yang sudah dialokasikan untuk refund.
2. Sebelum konfirmasi selesai normal, sisa plafon = `max(0, 30% × dasar − pencairan berhasil − pencairan dalam proses)`. Otorisasi maksimal sebesar nilai yang lebih kecil antara sisa plafon dan saldo bebas aktual. Contoh dasar Rp10 juta, pencairan berhasil Rp2 juta dan dalam proses Rp500.000 memberi sisa plafon Rp500.000.
3. Peninjauan penghentian permanen menahan pencairan baru hanya pada Activity terkait. Saat keputusan keluar, sisihkan tambahan untuk kewajiban yang belum dialokasikan sebelum melepas penahanan. Jika dana kurang, saldo bebas Rp0.
4. Catat seluruh refund disetujui. Danai tiket menurut waktu lunas provider paling awal, kemudian nomor urut penerbitan terkecil dalam Activity. Alokasikan nominal penuh beserta pekerjaan pengiriman dalam satu transaksi. Jika dana kurang untuk kepala antrean, tiket berikutnya ikut menunggu.
5. Beri tahu organizer jumlah kekurangan dan tenggat. Gunakan waktu berhasil transfer untuk ketepatan waktu, dan waktu dana tersedia untuk alokasi. Bila lewat tenggat, rekonsiliasi lalu teruskan sisa yang belum ditransfer ke keuangan. Setoran berhasil terverifikasi yang masih dalam perjalanan turut mengurangi sisa untuk eskalasi.
6. Pembayaran surplus dengan referensi provider berbeda dicatat dan direfund sekali per transaksi surplus. Pengulangan webhook/permintaan memakai referensi yang sama. Tampilkan “dana dikembalikan” setelah konfirmasi keberhasilan provider. [§16.1](../../KEMXTRI.md#161-xendit)

### Pencocokan setoran per tagihan

Setiap tagihan kekurangan dana refund memiliki satu referensi pembayaran unik dan terkait dengan satu Activity. Pemberitahuan pertama mencantumkan referensi, nominal dan tenggat. Pengingat menggunakan referensi dan tenggat yang sama. Organizer boleh memenuhi satu tagihan melalui beberapa transfer.

- **Saat transfer terverifikasi**, cocokkan referensi tagihan dengan catatan penyedia. Setiap transfer memiliki referensi transaksi penyedia sendiri. Kurangi sisa tagihan satu kali sebesar nominal transfer yang cocok dan tampilkan sisanya kepada organizer. Dua transfer dengan nominal sama tetap dihitung terpisah jika referensi transaksinya berbeda.
- **Saat dana tersedia**, tambahkan dana ke saldo refund Activity satu kali. Waktu transfer berhasil menentukan jumlah yang disetor tepat waktu. Waktu dana tersedia menentukan kapan refund dapat didanai. Transfer terverifikasi yang masih dalam perjalanan sudah mengurangi sisa tagihan.
- **Setiap hari dan saat tenggat terlewati**, Tim Keuangan KEMXTRI mencocokkan tagihan, transfer dan dana tersedia dengan catatan penyedia. Tim ini menangani selisih dan sengketa. Transfer yang belum dapat dipastikan tagihannya masuk pemeriksaan. Pembukuan ke Activity menunggu kecocokan terverifikasi.
- Setelah tenggat, beri tahu organizer dan buka satu kasus bila rekonsiliasi memastikan masih ada sisa yang belum disetor. Pengulangan hasil yang sama merujuk ke kasus dan pemberitahuan semula. Setoran berikutnya memperbarui sisa pada kasus tersebut. [Kalender kerja pilot](#kalender-kerja-pilot) · [Uji pencocokan setoran](../architecture/TEST-AND-UAT-PLAN.md#pencocokan-setoran-per-tagihan)

## Aturan gelang di loket dan gate

| Kejadian | Hak, biaya dan keputusan |
| --- | --- |
| Penukaran awal | Cocokkan bukti, periksa tiket dan unit fisik aktif, layak, belum terikat dalam Activity. Ingatkan bahwa penukaran mengakhiri hak refund sukarela. Catat binding sekali. Stok nol mempertahankan tiket belum ditukar. |
| Gelang rusak sebelum masuk | Setelah verifikasi blokir sementara. Supervisor Activity memutus. Jika disetujui, pertahankan blokir sampai penggantian, lalu cabut QR lama. Jika ditolak, lepas hanya blokir laporan itu ketika syarat masih berlaku. Peserta menyerahkan unit dan membayar Rp0. |
| Gelang rusak setelah check-in saat di venue | Setelah loket memverifikasi identitas, ikatan gelang dengan e-ticket dan check-in, blokir sementara QR lama di seluruh gate zona. Supervisor Activity memutus pengajuan. Peserta membayar Rp0 untuk penggantian yang disetujui dan organizer menanggung biaya gelang. |
| Gelang hilang sebelum masuk atau di dalam venue | Setelah verifikasi cabut QR dan akhiri binding segera, termasuk ketika stok kosong. Tarif tetap per Activity sesuai checkout, termasuk Rp0. Tagih satu kali ketika pengganti siap diserahkan. |
| Penggantian sesudah check-in | Gunakan e-ticket semula, riwayat dan sisa hak. Hak masuk venue tetap terpakai. |
| Gate venue | Setiap jenis tiket hanya satu kali masuk di seluruh pintu. Check-out tidak memulihkan hak. Supervisor gate yang ditugaskan dapat mengoreksi sekali jika peserta benar-benar belum melewati gate. |
| Gate zona | Memerlukan check-in venue. Kunjungan berulang secara default pada zona yang termasuk dalam tiket dan periode yang sah. Batas khusus per tiket/zona dipakai bersama seluruh pintu zona. Penolakan dan retry tidak mengurangi sisa tambahan. |

### QR gelang rusak setelah check-in

- **Menunggu keputusan.** Sejak laporan terverifikasi, setiap gate zona menolak QR lama, meskipun masih terbaca dan tiket masih memiliki jatah kunjungan. Pemindaian yang ditolak tidak memakai jatah.
- **Disetujui.** Blokir tetap berlaku selama menunggu stok atau serah terima. Saat peserta menyerahkan gelang rusak dan menerima pengganti, loket mencabut QR lama secara permanen, mengakhiri ikatannya dan menautkan satu gelang pengganti ke e-ticket semula dalam satu transaksi. Check-in venue dan jumlah kunjungan zona yang sudah dipakai tetap tercatat pada tiket.
- **Ditolak.** Penutupan laporan hanya melepas blokir milik laporan itu. Gate zona dapat menerima QR lama kembali hanya bila gelang masih terikat ke e-ticket yang sama, QR belum dicabut, tidak ada blokir lain, serta hak, periode dan sisa kunjungan zona masih mengizinkan. Hak masuk venue tetap terpakai.

[§13.2](../../KEMXTRI.md#132-ticket-marketplace) · [§13.5](../../KEMXTRI.md#135-gate-access) · [§18](../../KEMXTRI.md#18-offline-operations) · [§23.2](../../KEMXTRI.md#232-daftar-keputusan-terbuka)

## Katalog, harga dasar dan stok POS

Pada Fase 08, organizer mengelola katalog barang POS miliknya. Untuk setiap produk yang dijual pada suatu Activity, organizer menetapkan satu harga dasar yang berlaku di seluruh outlet Activity itu. Harga dasar ini adalah harga menu per unit, termasuk pajak dan biaya layanan wajib yang berlaku. Core mengambil harga dari pasangan Activity dan produk, lalu menyimpan harga satuan yang digunakan pada baris penjualan. Perubahan harga berlaku untuk penjualan baru. Struk penjualan terdahulu memakai harga yang tercatat saat transaksi.

| Kegiatan | Aturan outlet |
| --- | --- |
| Mengelola stok | Petugas dengan izin stok pada outlet mencatat jumlah fisik produk di outlet yang ditugaskan. Semua terminal outlet membaca saldo produk yang sama. Outlet lain memiliki saldo sendiri. |
| Memulai penjualan online | Core memeriksa penugasan kasir, sesi terminal, kepemilikan produk dan harga Activity. Jumlahkan kuantitas tiap produk pada transaksi dan alokasikan seluruh kebutuhan dari stok tersedia di outlet sebelum pembayaran. Jika ada satu produk yang kurang, penjualan tidak berlanjut ke pembayaran. |
| Menyelesaikan penjualan | Selama hasil pembayaran belum pasti, jumlah yang sudah dialokasikan tetap diperhitungkan saat terminal lain memeriksa stok tersedia. Ketika penjualan dikonfirmasi, catat penjualan dan pengurangan saldo fisik outlet satu kali serta selesaikan alokasinya dalam satu transaksi. Kegagalan yang sudah pasti sebelum penjualan selesai melepaskan alokasinya. Pengulangan operasi merujuk hasil semula. |

Contoh untuk produk air mineral pada satu Activity. Outlet Barat mempunyai 20 botol dan Outlet Timur 8 botol. Setelah satu botol terjual di Barat, semua terminal Barat melihat sisa 19 botol dan Timur tetap memiliki 8 botol. [FR-22](PRD.md#fr-22) · [Model data POS](../database/ERD.md#katalog-harga-dan-stok-pos) · [Uji POS](../architecture/TEST-AND-UAT-PLAN.md#katalog-harga-dan-stok-pos)

### Harga menu, promo dan struk POS

1. Tampilkan harga menu yang sudah mencakup pajak dan biaya layanan wajib. Satu minuman seharga Rp20.000 tanpa promo menghasilkan tagihan Rp20.000.
2. Organizer berwenang menetapkan promo nominal per unit atau persentase untuk barang yang memenuhi syarat. Core menghitung setiap kandidat terhadap harga menu yang sama dan memakai paling banyak satu promo per unit, yaitu potongan terbesar yang berlaku. Potongan efektif dibatasi sebesar harga barang. Jika nominal terbaik seri, catat satu promo dan nominal tersebut. Tanpa promo yang berlaku, diskonnya Rp0.
3. Total baris adalah kuantitas dikali harga menu satuan, dikurangi diskon untuk kuantitas tersebut. Total bayar adalah jumlah seluruh total baris. Rinci bagian nilai barang setelah diskon, pajak dan biaya layanan yang sudah termasuk sesuai konfigurasi yang berlaku. Jumlah ketiga komponen harus sama dengan total baris. Sajikan total sebelum pelanggan membayar.
4. Pada penjualan, simpan harga menu, kuantitas, promo terpilih, nominal diskon, pajak dan biaya layanan yang sudah termasuk, serta total akhir. Gunakan nilai transaksi tersebut untuk struk, cetak ulang dan rekonsiliasi. [Uji harga menu, promo dan struk](../architecture/TEST-AND-UAT-PLAN.md#harga-menu-promo-dan-struk-pos)

Contoh untuk dua minuman dengan harga menu Rp20.000 per unit. Promo Rp3.000 per unit mengungguli potongan 10% yang bernilai Rp2.000 per unit. Struk menunjukkan subtotal harga menu Rp40.000, diskon Rp6.000 dan total bayar **Rp34.000**. Pajak dan biaya layanan yang berlaku sudah termasuk dalam Rp34.000.

### Pembayaran, retur dan kas per sesi POS

| Kegiatan | Aturan Fase 08 |
| --- | --- |
| Menerima pembayaran | Untuk struk dengan total positif, pelanggan membayar seluruh nilai secara tunai atau melalui satu kanal digital Xendit yang lulus uji POS. Kasir mencatat tunai yang diterima dan kembaliannya. Untuk digital, Core memeriksa hasil pembayaran pada kanal yang digunakan. Selama hasilnya belum pasti, tampilkan *menunggu konfirmasi* dan periksa kembali referensi yang sama sebelum menerima pembayaran lain. Struk bernilai Rp0 dapat diselesaikan tanpa perpindahan uang. |
| Menyetujui retur | Kasir di outlet asal memilih struk, baris barang dan jumlah yang dikembalikan. Supervisor yang memiliki izin pada outlet tersebut menyetujui retur. Core menghitung nilai dari baris struk asal setelah diskon, termasuk komponen pajak dan biaya yang dibayar. Jumlah barang dan nominal kumulatif, termasuk retur yang masih diproses, dibatasi oleh sisa pada baris asal. |
| Mengembalikan uang | Gunakan metode pembayaran asal. Catat pembayaran tunai keluar saat uang diserahkan. Untuk digital, tautkan permintaan ke transaksi digital asal dan tandai selesai setelah ada hasil terverifikasi. Ulangi permintaan yang hasilnya belum pasti dengan referensi retur yang sama. Catat retur pada sesi yang memprosesnya dan pertahankan tautan ke struk serta sesi penjualan asal. |
| Menerima barang kembali | Kasir mencatat jumlah yang diterima dan jumlah yang layak dijual. Tambahkan hanya unit layak jual yang benar-benar diterima ke stok outlet asal, satu kali per baris retur. Simpan kondisi barang terpisah dari status pengembalian uang. |
| Menutup sesi | Kasir mencatat saldo tunai awal, setiap kas masuk atau keluar beserta alasannya, lalu menghitung uang fisik akhir. Saldo yang diharapkan = saldo awal + kas masuk aktual − kas keluar aktual. Penjualan tunai masuk sebesar nilai setelah kembalian. Refund tunai keluar saat dibayar. Selisih = hitungan fisik akhir − saldo yang diharapkan. Supervisor outlet memeriksa dan mencatat hasil peninjauan setiap selisih. Kasir mencocokkan penjualan dan refund digital dengan laporan kanal pada rekonsiliasi tersendiri serta menandai transaksi yang masih menunggu hasil. |

Pada struk dua minuman senilai Rp34.000 di atas, retur satu minuman bernilai **Rp17.000**, sekalipun harga menu telah berubah. Jika struk berasal dari sesi pagi dan uang tunai dikembalikan pada sesi sore, Rp17.000 tercatat sebagai kas keluar sesi sore. [Uji pembayaran, retur dan kas](../architecture/TEST-AND-UAT-PLAN.md#pembayaran-retur-dan-kas-per-sesi-pos) · [Model retur dan kas](../database/ERD.md#pembayaran-retur-dan-kas-per-sesi-pos)

## Operasi saat koneksi terputus pada Fase 09

| Situasi | Tindakan petugas dan perangkat |
| --- | --- |
| Memulai persiapan offline | Hanya perangkat terdaftar yang boleh membuka data lokal sesuai penugasan petugas, Activity dan titik tugas. Sesi, penugasan dan salinan kebijakan harus masih berlaku. Jika salah satunya berakhir, kunci data setempat sampai Core memverifikasi akses kembali. |
| Menyiapkan keranjang | Kasir boleh menyimpan produk dan jumlah pada draf di outletnya. Draf tidak mengalokasikan stok. Saat tersambung, tampilkan kembali ketersediaan, harga dan promo terkini sebelum kasir melanjutkan penjualan. |
| Melayani peserta atau menerima uang | Penukaran dan penyerahan gelang, akses venue maupun zona, pemakaian benefit, penyelesaian penjualan, penerimaan pembayaran tunai atau digital dan retur memerlukan konfirmasi online Core. Petugas menahan tindakan fisik yang terkait sampai konfirmasi diterima. Pemindaian lokal atau riwayat kunjungan di perangkat tidak memberi izin masuk. |
| Koneksi putus sesudah permintaan dikirim | Tampilkan *menunggu konfirmasi* beserta kondisi jaringan. Saat aplikasi dibuka kembali dan petugas masih berwenang, periksa hasil dengan ID operasi semula. Bila penukaran atau akses belum diproses dan peserta masih menunggu layanan, ulangi dengan ID yang sama agar Core memeriksa syarat terkini. Petugas menyerahkan gelang atau mengizinkan peserta lewat setelah melihat hasil yang mengizinkannya. |

Simpan hanya data penugasan yang diperlukan. Petugas dapat membuka antrean permintaan yang menunggu dan menjalankan sinkronisasi saat aplikasi aktif. Keranjang yang dibuat saat offline tetap draf sampai kasir melanjutkannya. Petugas melihat hasil Core dan alasan bila ada perbedaan. [Aturan akses perangkat](../security/SECURITY-AND-PRIVACY.md#akses-perangkat-offline-fase-09) · [Uji putus koneksi](../architecture/TEST-AND-UAT-PLAN.md#operasi-saat-koneksi-terputus-pada-fase-09)

### Rekonsiliasi dan sengketa setelah koneksi pulih

| Keadaan saat sinkronisasi | Keputusan |
| --- | --- |
| Hasil sudah tercatat di Core | Setelah memeriksa izin, Core mencocokkan ID operasi dalam lingkup petugas, Activity, jenis tindakan dan parameter asal. Perangkat otomatis menampilkan hasil yang cocok, baik berhasil maupun ditolak, beserta status koreksi bila ada. Membaca ulang hasil memutakhirkan status di perangkat. Kunjungan baru memerlukan pemindaian baru. Pemakaian hak, pergerakan uang dan stok tetap mengacu pada operasi semula. |
| Hasil masih menunggu | Tampilkan *menunggu konfirmasi*. Untuk pembayaran digital, telusuri referensi pembayaran asal sampai hasil terverifikasi. Untuk penukaran atau akses yang belum diterima Core, petugas yang masih melayani peserta dapat mengulang dengan ID semula. |
| Dua titik mengirim operasi berbeda untuk hak sekali pakai yang sama | Core menilai masing-masing ID terhadap hak yang masih tersedia. Jika check-in sudah tercatat di Gate Timur, permintaan masuk kedua di Gate Barat ditolak. Perangkat Barat menampilkan alasannya. Waktu pemindaian lokal tidak mengubah urutan pemakaian yang sah di Core. |
| Peserta atau petugas menyanggah hasil | Catat operasi yang dipersoalkan dan alasannya, lalu teruskan ke supervisor setempat yang berizin atas Activity dan titik tindakan terkait. Hasil terkonfirmasi tetap berlaku selama pemeriksaan. Supervisor mencatat temuan dan keputusan. Setiap koreksi memerlukan izin koreksi untuk jenis operasi tersebut dan menyimpan tautan ke catatan asal. |

Jika peserta di Gate Barat menyangkal telah masuk di Gate Timur, supervisor yang ditugaskan pada **Gate Timur** memeriksa check-in asal. Jika peserta memang sudah lewat, catat hasil pemeriksaan dan pertahankan pemakaian hak. Bila pintu gagal terbuka dan supervisor memastikan peserta belum lewat, supervisor dapat mengoreksi check-in itu dengan alasan tercatat. Core memulihkan satu hak, sekalipun permintaan koreksi diulang. Untuk masuk, peserta menjalani pemindaian online baru. Jika bukti belum cukup, hak tetap terpakai selama pemeriksaan. [Kewenangan koreksi gate](PRD.md#fr-15) · [Uji rekonsiliasi dan sengketa](../architecture/TEST-AND-UAT-PLAN.md#rekonsiliasi-dan-sengketa-setelah-koneksi-pulih)

[Indeks dokumen](../README.md) · [Sumber KEMXTRI 1.1.0-draft.78](../../KEMXTRI.md)
