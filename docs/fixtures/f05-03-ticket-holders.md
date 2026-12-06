# F05-03 · Fixture Ticket Holder dan bukti persiapan

- Build sumber `a4ed0c184d5f4029ad818efce51571356db0e7a8` dengan fixture lokal di `impl/f05-03`.
- Penguji Codex, Windows NT 10.0.26300 dan Node.js 26.13.1 pada 5 Desember 2026, 07.03 WIB.
- Data awal berupa dua Activity, dua akun pembeli sintetis, dua jenis tiket, dan peserta sintetis termasuk tamu tanpa akun. Rahasia HMAC dibuat di memori pada setiap proses uji. Identitas, rahasia, dan nilai kunci pencocokan dikecualikan dari bukti hasil.
- Bukti berasal dari [data sintetis](f05-03-ticket-holders.json) dan [uji fixture](f05-03-ticket-holders.test.cjs). Rujukan penerimaan ada di [F05-03](../business/TASKS.md#f05-03), [UAT-064–067](../architecture/TEST-AND-UAT-PLAN.md#uat-064), dan [ERD](../database/ERD.md#reservasi-keunikan-identitas-dan-e-ticket).

Jalankan di PowerShell dari root worktree.

```powershell
$fixturePath = (Resolve-Path 'docs/fixtures').Path
$fixtureFile = Join-Path $fixturePath 'f05-03-ticket-holders.test.cjs'
node --permission "--allow-fs-read=$fixturePath" --no-addons "$fixtureFile"
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
git diff --check
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
foreach ($file in (git ls-files --others --exclude-standard -- 'docs/fixtures/f05-03-ticket-holders.*')) {
  git diff --no-index --check -- /dev/null $file
  if ($LASTEXITCODE -gt 1) { exit $LASTEXITCODE }
}
```

Hasil aktual Node.js pada fixture lokal adalah **13 lulus, 0 gagal, 0 dilewati**. Proses uji menggunakan pembatasan izin Node, membaca fixture lokal, dan memakai registry di memori. Penerimaan UI, transaksi PostgreSQL, izin produksi, dan konkurensi masih menunggu pengujian integrasi.

| Bukti fixture | Hasil Core/Main yang harus ditunjukkan setelah integrasi |
| --- | --- |
| **UAT-064** Dua baris yang valid dan berbeda diterima, termasuk tamu tanpa akun. Jumlah baris yang keliru dan baris tanpa satu pemegang ditolak. | Akun pembeli lama dan baru dapat masuk melalui jalur yang didukung. Sesi tidak sah ditolak sebelum tulis atau pencocokan. Checkout dan bukti pembelian menampilkan organizer penjual. Cocokkan setiap e-ticket dengan tepat satu pemegang pada baris asal, termasuk nama, jenis identitas, nomor dan negara penerbit untuk paspor. Salah satu pemegang dapat hadir tanpa akun. |
| **UAT-065** Acuan yang sama bentrok dalam satu Activity walau akun, jenis tiket, atau nama berubah. Dua baris dengan acuan sama ditolak. | Mulai dua operasi berbeda pada dua sesi pembeli dan koneksi DB untuk Activity yang sama, dengan jenis tiket berbeda. Gunakan penghalang agar transaksi saling bertumpang tindih. Saat transaksi pertama commit, tepat satu klaim aktif tersimpan dan hanya satu operasi boleh bergerak ke instruksi bayar. Ulangi dengan penulis pertama rollback dan periksa bahwa penulis kedua dapat memperoleh klaim tanpa meninggalkan baris parsial. |
| **UAT-066** NIK dipilih saat paspor juga diisi. NIK tidak valid dan deklarasi kontradiktif ditolak. Nol awal tetap utuh. | Reservasi menyimpan acuan NIK untuk pemegang NIK. Jalankan UAT-065 dalam kedua urutan antara masukan dengan dan tanpa paspor tambahan. Uji deklarasi tanpa NIK saat sumber identitas berwenang menetapkan bahwa peserta memiliki NIK. Core harus menolak jalur paspor untuk peserta tersebut. Penukaran memakai acuan NIK yang sama. |
| **UAT-067** Perbedaan kapitalisasi dan spasi tepi bertemu pada kunci yang sama. Nomor identik dengan negara penerbit berbeda menghasilkan dua klaim. | Simpan negara penerbit bersama paspor melalui Main dan cocokkan di Core. Jalankan benturan dua akun untuk pasangan yang sama dan penerbit berbeda. Di loket, paspor dengan nomor sama dari penerbit berbeda ditolak untuk tiket asal. |
| **Rollback lintas F05-05** Pemeriksaan duplikasi antarbaris dan benturan dengan klaim aktif dijalankan terpisah di fixture. | Reservasikan satu baris bebas dan satu baris yang berbenturan dengan klaim aktif dari pembeli lain. Pastikan seluruh reservasi ditolak sebelum instruksi bayar, tanpa klaim baru atau kuota tertahan. Pastikan klaim lama tetap sah. |
| **Lintas Activity dan siklus klaim** Acuan yang sama diterima di Activity berbeda. | Uji dua Activity dalam satu organizer dan dua organizer terpisah. Periksa bahwa klaim masih menghalangi reservasi lain setelah tiket terbit dan ditukar. Lepaskan kunci hanya pada transisi yang membebaskan hak menurut status. Ulangi permintaan dengan ID operasi asal dan verifikasi jumlah klaim serta tiket. |
| **Akses dan redaksi** Benturan NIK dan paspor menghasilkan struktur dan pesan generik yang sama pada JSON dan debug. | Bandingkan respons benturan, log teknis, audit serta rekaman Main yang sudah disamarkan. Verifikasi bahwa pembeli yang ditolak hanya menerima alasan generik dan referensi permintaannya sendiri. Pastikan payload bebas dari nomor, nama atau akun pembeli lain, ID reservasi pemenang, ciphertext maupun kunci pencocokan. Akses nomor lengkap harus berhasil untuk petugas loket yang ditugaskan saat data masih tersedia, dan ditolak bagi petugas tanpa penugasan atau dengan penugasan pada Activity lain. |

## Batas yang dipakai fixture

Nama dipangkas pada tepi dalam bentuk Unicode NFC dan mempertahankan huruf, kapitalisasi, serta tanda bacanya. Karakter kontrol atau pemisah baris ditolak. Nama wajib memuat karakter terlihat dan dapat mengandung penyambung aksara. NIK diwakili oleh string 16 digit ASCII. Bentuk paspor fixture memakai kode negara dua huruf dan nomor alfanumerik ASCII. Spasi tepi dihapus dan huruf diubah menjadi kapital. Spasi internal, tanda pemisah, dan karakter yang menyerupai ASCII ditolak. Periksa bentuk input paspor yang didukung saat menyambungkan kontrak Core.

Deklarasi pembeli menentukan cabang input pada fixture, sehingga hasilnya membuktikan keunikan per acuan kanonik. Bukti untuk mendeteksi peserta yang sama saat satu pembeli mengirim NIK dan pembeli lain hanya mengirim paspor memerlukan hubungan yang terverifikasi antara kedua dokumen. Konfirmasi sumber dan ketersediaan hubungan tersebut saat integrasi. Nama atau akun pembeli tidak cukup untuk menyimpulkannya. Verifikasi kepemilikan dokumen mengikuti alur dan wewenang loket.

Fixture menggunakan HMAC-SHA-256 dengan rahasia acak 256 bit dan tuple berversi yang mencakup UUID Activity, jenis acuan, negara penerbit bila relevan, serta nomor kanonik. Nama, akun pembeli, dan jenis tiket dikecualikan dari pencocokan. Asumsi format dan serialisasi ini berlaku pada fixture. Main dan Core harus memakai aturan kanonik yang sama saat integrasi.

Di Core, tulis pemegang, klaim, dan kunci aktif dalam transaksi penulis yang sama. Gunakan keunikan database pada pasangan Activity dan kunci pencocokan aktif sebagai keputusan akhir saat transaksi bertumpang tindih. Pastikan foreign key atau batas setara menjaga kesesuaian Activity, jenis tiket, reservasi, dan klaim. Kaitkan setiap e-ticket ke tepat satu klaim dan pastikan satu klaim hanya menerbitkan satu e-ticket. Simpan nomor lengkap terproteksi terpisah dari kunci pencocokan untuk kebutuhan loket dan penghapusan per tiket. Pertahankan akun serta jalur pengguna lama lewat pemetaan yang disediakan pekerjaan fondasi. Terapkan aturan penugasan pada pembacaan identitas penuh di Core. [Isolasi dan privasi](../security/SECURITY-AND-PRIVACY.md)

Integrasi menunggu F05-01, F01-03, dan F01-07 pada `master`. Skenario penukaran dan checkout rombongan penuh dijalankan bersama pemilik alur ketika jalur terkait tersedia. Gunakan format [bukti UAT](../architecture/TEST-AND-UAT-PLAN.md#persiapan-dan-bukti-pelaksanaan) untuk mencatat build, lingkungan, penguji, referensi operasi, hasil di Main dan Core, serta bukti tersamar.
