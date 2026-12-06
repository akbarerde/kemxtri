# SOP operasional pilot KEMXTRI

Panduan ini mengikuti urutan kerja organizer, tim produksi dan pemenuhan, loket, gate, keuangan, serta operasi platform. Gunakan referensi pesanan, tiket, operasi dan transaksi untuk menghubungkan pekerjaan antarpetugas.

## Persetujuan anggaran pilot

1. Operasi dan Platform menyusun satu estimasi untuk Fase 01–06. Cantumkan biaya awal, biaya berjalan selama pilot, asumsi pemakaian dan total rupiah yang diajukan. Keuangan memeriksa perhitungan. Pimpinan KEMXTRI yang ditunjuk menyetujui plafon sebelum pengeluaran pertama. Catat nominal dan referensi keputusan.
2. Saat akan membuat komitmen baru, jumlahkan pengeluaran yang sudah dibayar, sisa komitmen yang belum dibayar, dan usulan baru. Bila total masih dalam plafon, tim dapat melanjutkan. Pembayaran atas komitmen yang sudah tercatat mengurangi sisa komitmen tersebut sehingga biaya dihitung satu kali.
3. Bila total akan melampaui plafon, Operasi dan Platform mengajukan revisi beserta selisih dan alasannya. Keuangan memeriksa revisi, lalu pemilik anggaran memutuskan. Gunakan plafon terbaru yang telah disetujui saat membuat komitmen tambahan. [Kebijakan anggaran pilot](../business/BRD.md#anggaran-pilot)

## 1. Verifikasi organizer dan persiapan Activity

1. Pemilik melengkapi formulir sesuai jenis organizer. Untuk Personal, lampirkan identitas pemohon, bukti rekening atas nama pemohon dan bukti NPWP pribadi. Untuk Organization, lampirkan NIB, identitas penanggung jawab, bukti rekening atas nama perusahaan dan bukti NPWP badan. Pengiriman formulir dengan seluruh lampiran wajib memulai tenggat. Selama review, pemilik dapat menyiapkan draf privat Activity, harga/jenis tiket dan desain gelang. [Daftar isian](../business/PRD.md#fr-02)
2. Petugas Console mencocokkan isian, identitas, pemilik rekening dan NPWP dengan lampirannya, serta memeriksa NIB untuk Organization. Catat keputusan, alasan dan waktu, lalu kirim hasil. Perbaikan lengkap mendapat putaran baru. Tenggat terlewati memicu alert internal untuk keputusan petugas.
3. Jika ditolak, pemilik dapat mengirim satu banding lengkap pada pengajuan asal. Petugas berbeda memutus dalam tiga hari kerja. Untuk pengajuan, perbaikan atau banding, gunakan jam penerimaan aktual dalam WIB meski dikirim di luar jam layanan 09.00–17.00. Duplikasi pengiriman banding merujuk banding yang sama. [Kalender kerja pilot](../business/BUSINESS-RULES.md#kalender-kerja-pilot)
4. Setelah disetujui, petugas organizer berizin meninjau dan memublikasikan Activity. Tetapkan jadwal dan zona waktu, kuota, janji program, penjual, periode/limit per zona, kebijakan refund serta tarif kehilangan gelang. Tunjuk petugas dan cek izin masing-masing. [§10.1](../../KEMXTRI.md#101-pendaftaran-pembeli-dan-pengajuan-organizer) · [§10.2](../../KEMXTRI.md#102-state-machine-and-sla) · [§11](../../KEMXTRI.md#11-activity-management) · [§13.2](../../KEMXTRI.md#132-ticket-marketplace)

## 2. Menyiapkan dan mencetak pesanan gelang

1. Organizer memilih varian, fitur, kuantitas, alamat dan layanan. Cocokkan pratinjau, harga per item dan ongkir. Sistem menyimpan approval, revisi desain/template serta hash aset. Untuk item ber-QR, invoice memerlukan kapasitas seluruh ruang.
2. Setelah provider mengonfirmasi pembayaran, periksa hasil pesanan. Cabang tarif berubah, UID kurang dan pembatalan ditangani menurut [aturan bisnis](../business/BUSINESS-RULES.md). Produksi memakai pesanan terkonfirmasi dan item yang masih dipesan.
3. Studio memeriksa safe area, bleed, font, resolusi aset dan keterbacaan QR pada fixture printer. Perubahan yang terlihat oleh organizer memerlukan revisi, pratinjau dan persetujuan baru. Mulai pekerjaan fisik setelah transisi `IN_PRODUCTION` berhasil.
4. Cocokkan batch, item, jumlah, hash, versi template/desain, fitur dan versi ekspor pada manifest. CSV UTF-8 berurutan dengan header `row,sequence_number,qr_uid`. Periksa jumlah baris, nol di depan dan kelanjutan nomor cetak antarbatch dalam item yang sama. Ekspor ulang batch mengacu unit persisten. [Aturan penomoran](../business/BUSINESS-RULES.md#penomoran-gelang)
5. QC memisahkan cacat sebelum kirim. Cetak ulang UID yang sama hanya setelah pemusnahan unit cacat dicatat. Bila unit tidak ditemukan atau pemusnahan belum pasti, cabut UID lama dan terbitkan UID baru. Tautkan petugas, alasan dan versi manifest. [§12.2](../../KEMXTRI.md#122-order-flow) · [§12.3](../../KEMXTRI.md#123-design-editor-document-model) · [§12.4](../../KEMXTRI.md#124-number-and-uid-generation) · [§12.5](../../KEMXTRI.md#125-production-package-and-csv) · [§12.6](../../KEMXTRI.md#126-independent-state-machines)

6. Petugas QC berizin yang berbeda dari operator cetak memeriksa gelang fisik dan mencatat hasil di Studio. Core mencocokkan identitas pelulus dengan operator cetak batch tersebut. Simpan referensi batch, operator, petugas QC, waktu dan hasil pemeriksaan. Tim pemenuhan melihat hasil di Console. Hanya batch yang sudah lulus dapat dialokasikan ke kiriman. [FR-07](../business/PRD.md#fr-07)

## 3. Mengirim, memeriksa dan mengaktifkan stok

| Titik kerja | Tindakan | Bukti dan keputusan |
| --- | --- | --- |
| Alokasi dan booking | Tim pemenuhan mengecek hasil QC di Console, mengalokasikan unit dari batch yang sudah lulus, merekam UID per kiriman dan memesan kurir. | Alokasi per item, waybill, ref provider serta tracking. Status `DELIVERED` memperbarui pelacakan. |
| Penerimaan fisik | Penerima memeriksa jumlah diterima dan layak per item pada setiap kiriman. | Untuk kiriman lengkap dan layak, catat petugas dan waktu. Foto bersifat opsional. |
| Jumlah kurang | Masukkan nomor surat jalan, rencana, jumlah diterima dan selisih per item. Pindai seluruh gelang QR kiriman yang tiba termasuk yang rusak, bila UID hilang belum diketahui. | Bandingkan hasil pindai unik dengan manifest. Selidiki QR tak terbaca atau salah kiriman. |
| Kerusakan saat tiba | Pisahkan unit dan laporkan jumlah per jenis kerusakan dengan sedikitnya satu foto contoh untuk setiap jenis. | Tim pemenuhan memutus jumlah pengganti dan instruksi pengembalian atau pemusnahan. Catat jumlah serta pelaksanaannya. |
| Susulan atau pengganti | Hitung dahulu jumlah yang sudah dijadwalkan atau sedang dikirim untuk selisih yang sama. Tunggu persetujuan tim. | KEMXTRI menanggung gelang dan ongkir sebelum penerimaan. Saat disetujui, cabut UID lama yang teridentifikasi secara permanen dan gunakan UID baru. Hitung pengganti sesudah diterima layak. |
| Rusak saat disimpan | Keluarkan unit yang tadinya diterima layak dari stok siap tukar. Catat kejadian dan UID bila ada. Tautkan penggantian ke laporan serta kiriman. | Organizer membayar gelang pengganti dan seluruh ongkir tambahan aktual. Untuk kiriman khusus catat ongkir kiriman itu. Untuk kiriman gabungan catat ongkir sebelum dan sesudah penambahan unit, lalu tagih selisih positifnya. Jika ongkir tidak bertambah, biaya tambahan Rp0. [Aturan ongkir](../business/BUSINESS-RULES.md#ongkir-penggantian-stok-rusak) |
| Siap konfirmasi | Jumlah layak setiap item yang tetap dipesan sudah lengkap. Satu penerima yang ditunjuk dan berizin meminta kode ke email terverifikasi miliknya. | Masa berlaku 15 menit, lima percobaan dan cooldown resend 60 detik. Pergantian penerima atau perubahan alokasi membatalkan challenge yang berlaku, kecuali perubahan yang hanya menyangkut [unit pengganti kerusakan penyimpanan](../business/BUSINESS-RULES.md#ongkir-penggantian-stok-rusak). |
| Konfirmasi satu pesanan | Penerima mengisi kode. Core mengecek kembali kelengkapan, akun, izin dan alokasi. | Konfirmasi sekali dan aktifkan seluruh batch yang layak dalam satu transaksi. Item batal tetap dicabut. Pesanan dengan seluruh item batal tidak memerlukan kode. |

**Contoh kiriman terbagi.** Untuk satu item berisi 1.000 gelang dengan kiriman 600 lalu 400, penerimaan 600 layak dicatat saat itu. Konfirmasi final dan aktivasi baru dapat dilakukan setelah sisa 400 juga diperiksa layak. Jika penerima diganti, penerima baru memeriksa keseluruhan kiriman. [§12.7](../../KEMXTRI.md#127-receipt-confirmation-and-batch-activation) · [§16.2](../../KEMXTRI.md#162-biteship)

## 4. Membuka loket dan menukar tiket

Jika organizer membantu mencari peserta, gunakan nama, referensi e-ticket dan status penukaran pada daftar Activity. Untuk koreksi identitas, arahkan peserta ke petugas berwenang dengan referensi tiket. Peserta dapat membaca petunjuk dari tautan pada e-ticket tanpa membuat akun. [Tampilan dan pemberitahuan](../security/SECURITY-AND-PRIVACY.md#tampilan-data-dan-pemberitahuan-pilot)

1. Periksa organizer, Activity, petugas, assignment, konektivitas dan jumlah tiket belum ditukar. Hitung gelang fisik layak, ber-QR aktif untuk Activity yang benar dan belum terikat. Tampilkan stok siap tukar dan selisih terhadap kebutuhan. Stok di bawah jumlah tiket masih dapat dilayani sampai habis.
2. Pindai **e-ticket**. Cocokkan nama lengkap, jenis dan nomor identitas. Gunakan NIK bagi yang memilikinya. Untuk peserta tanpa NIK, cocokkan nomor serta negara penerbit paspor. Periksa dokumen fisik asli secara langsung. Untuk identitas digital resmi, buka aplikasi atau portal dari daftar KEMXTRI yang sesuai dengan penerbit dan jenis dokumen. Jika layanan terganggu, tawarkan pemeriksaan dokumen fisik asli yang sesuai atau kesempatan kembali setelah layanan pulih.
3. Jika nomor paspor berubah, periksa paspor baru bersama paspor lama yang cocok atau bukti resmi yang menghubungkan kedua nomor. Untuk bukti penghubung, periksa keasliannya melalui kanal penerbit yang telah diuji untuk keperluan itu. Periksa benturan klaim aktif sebelum menyimpan pembaruan pada tiket semula.
4. Bila bukti masih belum terverifikasi atau perbedaan data di luar prosedur koreksi, teruskan referensi e-ticket dan hasil pemeriksaan ke petugas KEMXTRI yang ditugaskan. Jelaskan kepada peserta tindakan yang menunggu bukti dan cara melanjutkannya. Peserta cukup memperlihatkan dokumennya, termasuk saat eskalasi. [Aturan verifikasi dan eskalasi](../business/BUSINESS-RULES.md#verifikasi-identitas-dan-eskalasi-di-loket)
5. Catat hasil pemeriksaan sesuai kebijakan privasi. Setelah identitas terverifikasi, jelaskan kepada peserta bahwa penyerahan gelang mengakhiri hak refund sukarela. Periksa masa berlaku, penahanan refund dan riwayat penukaran. Konfirmasikan lalu serahkan satu gelang setelah hasil Core tampil. [Kebijakan privasi](../security/SECURITY-AND-PRIVACY.md)
6. Jika stok nol sebelum penukaran pertama, pertahankan tiket belum ditukar. Jika respons Core terputus, tunggu lalu ulangi ID operasi semula. Gate melakukan check-in tersendiri. [§13.2](../../KEMXTRI.md#132-ticket-marketplace) · [§18](../../KEMXTRI.md#18-offline-operations) · [§19](../../KEMXTRI.md#19-security-and-privacy)

## 5. Menangani gelang peserta dan gate

| Situasi | Langkah petugas dan kewenangan |
| --- | --- |
| Gelang rusak sebelum masuk | Verifikasi identitas dan binding, cek hak belum dipakai, buat laporan dan blokir sementara. Supervisor Activity yang ditugaskan memutus. Bila disetujui, tarik gelang, cabut QR lama dan serahkan satu pengganti Rp0 saat siap. Penolakan hanya dapat melepas blokir kasus itu bila syarat terpenuhi. |
| Gelang rusak di dalam venue | Verifikasi identitas, ikatan gelang dengan tiket dan check-in. Catat laporan dan blokir QR lama di seluruh gate zona. Teruskan ke Supervisor Activity. Jika disetujui, pertahankan blokir sampai serah terima meski stok kosong. Tarik gelang rusak, cabut QR lama dan tautkan satu pengganti ke tiket semula. Peserta membayar Rp0 dan organizer menanggung biaya. Jika ditolak, tutup hanya blokir laporan tersebut. Gate memeriksa ikatan, status QR dan sisa hak setiap kali dipindai. [Aturan QR setelah check-in](../business/BUSINESS-RULES.md#qr-gelang-rusak-setelah-check-in) |
| Gelang hilang | Verifikasi identitas, binding dan status masuk, segera cabut QR lama dan akhiri binding meski stok kosong. Catat tarif yang ditampilkan saat pembelian. Saat pengganti siap, periksa ulang dan tagih sekali bila tarif di atas Rp0. Hak tersisa mengikuti tiket semula. |
| Gate masuk | Pindai gelang terikat dengan penugasan gate/Activity yang benar. Tunggu keputusan Core. Arahkan pemegang e-ticket ke loket. Setelah berhasil, satu hak venue terpakai di semua pintu. |
| Gate zona | Periksa check-in venue, zona, periode, blokir/revokasi dan sisa kuota. Keputusan ditolak maupun pengulangan ID operasi tidak menambah pemakaian. Keluar zona tidak memulihkan kuota. |
| Check-in keliru | Jika peserta belum melintasi gate, lapor ke supervisor gate yang ditugaskan. Supervisor memverifikasi, mencatat alasan dan merujuk scan awal untuk memulihkan tepat satu hak. Untuk peserta yang sudah masuk lalu keluar, hak tetap terpakai. |

[§13.2](../../KEMXTRI.md#132-ticket-marketplace) · [§13.5](../../KEMXTRI.md#135-gate-access) · [§23.2](../../KEMXTRI.md#232-daftar-keputusan-terbuka)

## 6. Menutup Activity dan menyelesaikan keuangan

1. Saat program sungguh dimulai, petugas yang ditunjuk menggunakan *Mulai acara*. Untuk penyelesaian normal gunakan *Acara selesai* ketika program berakhir. Catat waktu dan pelaku. Pengulangan merujuk catatan pertama.
2. Jika dibatalkan sebelum mulai aktual, hentikan penjualan dan proses refund otomatis tiap e-ticket lunas termasuk peserta yang masuk lebih awal. Jika dihentikan permanen setelah mulai, organizer menyampaikan kronologi. KEMXTRI memeriksa program yang dijanjikan per kelompok hak dan menahan pencairan baru untuk Activity itu.
3. Tim keuangan mencocokkan bagian organizer dan KEMXTRI pada setiap pembayaran tiket dengan dana neto penyedia. Bebankan biaya pemrosesan kepada KEMXTRI. Rekonsiliasi hasil per e-ticket, transaksi surplus, saldo tersedia, kewajiban, setoran dan pencairan per Activity. Sampaikan keputusan kepada pembeli termasuk keputusan 0%. Dana kembali dikonfirmasi kepada pembeli setelah provider menyatakan berhasil. [Aturan pembagian hasil](../business/BUSINESS-RULES.md#bagian-penjualan-tiket-per-transaksi)
4. Jika saldo kurang, kirim tagihan yang memuat Activity, referensi pembayaran unik, nominal dan tenggat satu hari kerja. Catat waktu pemberitahuan pertama yang berhasil dikirim dalam WIB. Gunakan referensi dan tenggat semula untuk pengingat. Tampilkan sisa setelah tiap transfer terverifikasi. Saat dana tersedia, danai penuh tiket pertama dalam urutan pelunasan. Gunakan nomor urut penerbitan jika waktu pelunasan sama. [Kalender kerja pilot](../business/BUSINESS-RULES.md#kalender-kerja-pilot)
5. Tim Keuangan KEMXTRI memeriksa catatan penyedia setiap hari dan saat tenggat terlewati. Telusuri transfer yang belum cocok dan tangani sengketa melalui referensi tagihan serta transaksi penyedia. Hitung sisa dari nominal tagihan dikurangi seluruh setoran berhasil yang sudah cocok, termasuk dana yang masih dalam perjalanan. Jika masih ada sisa yang belum disetor setelah tenggat, beri tahu organizer dan tindak lanjuti dalam satu kasus. [Aturan setoran](../business/BUSINESS-RULES.md#pencocokan-setoran-per-tagihan)
6. Catat waktu tutup resmi Activity dan waktu seluruh layanan loketnya berakhir. Jalankan penghapusan nomor lengkap dan catatan sesuai tenggat serta penundaan yang sah. [§11](../../KEMXTRI.md#11-activity-management) · [§13.2](../../KEMXTRI.md#132-ticket-marketplace) · [§16.1](../../KEMXTRI.md#161-xendit) · [§19](../../KEMXTRI.md#19-security-and-privacy)

## 7. Gangguan layanan saat peserta datang

| Urutan | Tindakan dan bukti |
| --- | --- |
| Deteksi | Catat waktu mulai layanan terganggu, Activity, perangkat loket/gate, request ID dan dampak. Tampilkan *menunggu konfirmasi*. Tahan penyerahan gelang atau izin masuk sampai hasil sah tampil. |
| Diagnosis | Cocokkan kondisi jaringan perangkat, kesehatan API/database, antrean dan waktu operasi. Gunakan log teredaksi dan correlation ID. |
| Pemulihan | Pulihkan transaksi sesudah cadangan terakhir agar ikatan dan pemakaian hak terkonfirmasi kembali lengkap. Periksa keputusan penundaan dan pelepasan terbaru, lalu terapkan kembali penghapusan yang jatuh tempo sebelum membuka layanan. Kirim ulang permintaan tertunda dengan ID lama. [Masa simpan data operasional](../security/SECURITY-AND-PRIVACY.md#masa-simpan-data-operasional-pilot) |
| Verifikasi | Gunakan loket dan gate untuk menerima hasil sah. Rekam waktu pulih masing-masing. Ambil waktu lebih akhir untuk mengukur RTO ≤5 menit. Cocokkan transaksi terkonfirmasi untuk RPO 0. |
| Tindak lanjut | Simpan waktu, ID bukti dan temuan yang memengaruhi penerimaan pilot. Pantau backlog webhook/refund dan replay pekerjaan dengan identitas yang sama. |

[§17](../../KEMXTRI.md#17-events-workflows-and-reliability) · [§18](../../KEMXTRI.md#18-offline-operations) · [§20](../../KEMXTRI.md#20-infrastructure-and-deployment) · [Rencana pengukuran dan UAT](../architecture/TEST-AND-UAT-PLAN.md)

Pada Fase 09, saat perangkat tersambung, tampilkan hasil Core yang cocok dengan ID operasi asal. Jika peserta menyanggah check-in dari gate lain, teruskan referensi kasus ke supervisor yang ditugaskan pada gate asal dan Activity tersebut. Tahan akses kedua selama pemeriksaan. [Penanganan sengketa lintas gate](../business/BUSINESS-RULES.md#rekonsiliasi-dan-sengketa-setelah-koneksi-pulih)

[Indeks dokumen](../README.md) · [Sumber KEMXTRI 1.1.0-draft.78](../../KEMXTRI.md)
