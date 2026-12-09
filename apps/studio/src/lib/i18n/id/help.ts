import type { help as en } from "../en/help"
import type { Messages } from "../translator"

export const help: Messages<typeof en> = {
  "help.sharing.title": "Berbagi proyek dan bekerja offline",
  "help.sharing.signIn": "Masuk",
  "help.sharing.signInText":
    "Saat terhubung ke server, masuk dengan akun yang diberikan Pemilik. Studio mengingat akun Anda di PC ini sampai Anda keluar.",
  "help.sharing.projects": "Ambil proyek untuk diedit",
  "help.sharing.projectsText":
    "Buka proyek bersama untuk melihat versi terbaru. Saat online, pilih Edit untuk mengambil proyek ke PC ini. Studio mengirim perubahan secara berkala saat online. Pilih Selesai mengedit untuk membagikan versi terbaru dan melepas kunci.",
  "help.sharing.offline": "Cetak saat offline",
  "help.sharing.offlineText":
    "Lanjutkan pekerjaan pada proyek yang sudah diambil untuk diedit. Setiap gelang bisa mencetak sesuai jumlah lembar yang dicadangkan saat sinkronisasi terakhir, dikurangi lembar yang sudah dicetak secara offline. Sambungkan kembali untuk mengirim riwayat cetak dan memperbarui jatah lembar.",
  "help.sharing.locks": "Pulihkan kunci proyek",
  "help.sharing.locksText":
    "Pemilik dapat membuka paksa kunci di Console melalui Pengaturan → Kunci Studio. Saat proyek dikirim kembali, Studio menyimpan perubahan yang belum tersinkron dari PC sebelumnya sebagai salinan konflik. Riwayat cetak yang sudah selesai tetap disinkronkan.",
  "help.sharing.update": "Saat aplikasi meminta pembaruan",
  "help.sharing.updateText":
    "Jika server diperbarui melebihi versi Studio ini, aplikasi menampilkan “Perbarui KEMXTRI Studio” dan tidak mengirim apa pun: proyek yang Anda check-out tetap aman di PC ini dan dikirim setelah versi baru dipasang. Pengecekan berjalan setiap kali aplikasi dibuka dan setiap kali koneksi pulih.",
  "help.sharing.codes": "Gunakan Registri Kode",
  "help.sharing.codesText":
    "Sambungkan ke server untuk membuat UID baru atau mencadangkan rentang nomor urut. Kirim perubahan proyek untuk memeriksa kode impor atau manual. Jika halaman Data menampilkan kode yang bentrok, ganti kode tersebut sebelum membuat file cetak. Saat offline, pencarian Registri Kode menggunakan catatan lokal.",
  "help.description":
    "Cara KEMXTRI Studio mengubah desain dan data menjadi lembar gelang siap cetak.",
  "help.flow.title": "Dari proyek sampai cetak",
  "help.flow.description":
    "Setiap gelang melewati langkah ini sekali; statusnya menunjukkan sudah sampai mana.",
  "help.flow.project": "Proyek",
  "help.flow.projectText":
    "Proyek mengelompokkan gelang untuk satu acara atau klien. Buat dengan Proyek Baru.",
  "help.flow.wristband": "Gelang",
  "help.flow.wristbandText":
    "Tambah Gelang: nama, kategori, bahan (dari kategori Material di Inventaris), dan jumlah (1 sampai 100.000).",
  "help.flow.artwork": "Desain",
  "help.flow.artworkText":
    "PDF, PNG, atau JPG maksimal 5 MB. Desain berukuran tepat 225 × 20 mm ditempatkan apa adanya; ukuran lain ditempatkan dengan Penuh atau Pas. Lalu pilih sisi potongan pengaman (ujung pengunci 25 mm).",
  "help.flow.data": "Data",
  "help.flow.dataText":
    "Impor file XLSX atau CSV, atau Buat Data dengan kolom UID (kode acak, tidak pernah diterbitkan dua kali di PC ini), Nomor Urut, dan Statis yang ditambahkan satu per satu; Ubah mengganti data yang dibuat selama belum diekspor.",
  "help.flow.canvas": "Kanvas",
  "help.flow.canvasText":
    "Tambahkan Nomor Urut (panel nomor), Kode QR (simbol dan UID dalam satu objek), atau teks Statis, masing-masing dari satu kolom data. Kode QR mulai di posisi acuan; teks mulai 6 pt di atas latar putih yang pas dengannya. Tempatkan seperti di CorelDRAW: zoom, snap, ubah ukuran dan putar dengan pegangan, grup, urungkan.",
  "help.flow.preview": "Pratinjau",
  "help.flow.previewText":
    "Kanvas disimpan otomatis. Buka Pratinjau kapan saja untuk memeriksa semua baris. Gunakan roda untuk memperbesar dan seret untuk menggeser.",
  "help.flow.generate": "Hasilkan",
  "help.flow.generateText":
    "Pilih Hasilkan… di bagian bawah tab Kanvas (perubahan yang belum tersimpan disimpan dulu) atau dari menu baris gelang di halaman proyek. Centang beberapa gelang untuk menghasilkannya bergantian. KEMXTRI menulis PDF siap cetak dan file data (XLSX atau CSV) di folder pilihan Anda, lalu mengunci gelang agar cetak ulang tetap identik.",
  "help.flow.openProjects": "Buka Ikhtisar",
  "help.after.title": "Setelah dicetak",
  "help.after.description":
    "Gelang yang sudah dicetak dikunci, jadi setiap cetak ulang sama dengan cetakan pertama.",
  "help.after.newRows": "Hanya baris baru",
  "help.after.newRowsText":
    "Baris yang ditambahkan saat gelang terkunci dicetak di lembar baru, melanjutkan nomor PAGE.",
  "help.after.reprint": "Cetak ulang lembar",
  "help.after.reprintText":
    "Baca nomor PAGE di lembar yang rusak dan cetak ulang dari dialog Hasilkan, persis seperti yang dicetak (hanya PDF).",
  "help.after.unlock": "Buka Kunci",
  "help.after.unlockText":
    "Diperlukan untuk mengubah desain, data, atau kanvas gelang yang sudah dicetak. Setelah itu, cetakan dimulai lagi dengan Semua baris.",
  "help.after.historyRegistry": "Riwayat & Registri Kode",
  "help.after.historyRegistryText":
    "Riwayat mencatat setiap proses; Registri Kode menemukan gelang pemilik sebuah UID.",
  "help.sheet.title": "Lembar cetak",
  "help.sheet.size": "Ukuran lembar",
  "help.sheet.sizeValue": "455 × 315 mm, lanskap",
  "help.sheet.perSheet": "Gelang per lembar",
  "help.sheet.perSheetValue": "30 buah, masing-masing 225 × 20 mm",
  "help.sheet.layout": "Tata letak",
  "help.sheet.layoutValue": "Dua kolom berisi 15, kolom kiri lebih dulu",
  "help.sheet.securityCut": "Potongan pengaman",
  "help.sheet.securityCutValue": "Menghadap ke tengah lembar",
  "help.sheet.pageLabel": "Label halaman",
  "help.sheet.pageLabelValue":
    "“PAGE. n”; slot yang tidak terpakai di lembar terakhir dibiarkan kosong",
  "help.sheet.colors": "Warna",
  "help.sheet.colorsValue":
    "CMYK (Japan Color 2001 Coated), teks dan kode QR vektor",
  "help.keys.title": "Tombol kanvas",
  "help.keys.select": "Pilih elemen",
  "help.keys.click": "Klik",
  "help.keys.move": "Pindahkan",
  "help.keys.moveText":
    "Snap ke objek, gelang, dan garis bantu; tahan Alt untuk menempatkan dengan bebas.",
  "help.keys.rotate": "Putar",
  "help.keys.rotateText":
    "Klik objek yang sudah dipilih sekali lagi untuk panah putar.",
  "help.keys.clickAgain": "Klik lagi",
  "help.keys.undo": "Urungkan, ulangi",
  "help.keys.group": "Grup, lepas grup",
  "help.keys.zoom": "Zoom",
  "help.keys.zoomText": "Di posisi penunjuk; Spasi+seret menggeser tampilan.",
  "help.keys.wheel": "Roda",
  "help.keys.all": "Semua pintasan",
  "help.keys.allText":
    "Tombol keyboard di toolbar kanvas menampilkan semuanya.",
  "help.keys.drag": "Seret",
  "help.keys.nudgeSmall": "Geser 0,1 mm",
  "help.keys.nudgeLarge": "Geser 1 mm",
  "help.keys.arrow": "Panah",
  "help.keys.remove": "Hapus elemen",
  "help.keys.or": "atau",
  "help.keys.unsaved": "Perubahan belum disimpan",
  "help.keys.unsavedText":
    "Aplikasi menyimpan kanvas sebelum Anda keluar. Jika penyimpanan gagal, aplikasi akan meminta konfirmasi sebelum membuang perubahan.",
  "help.data.title": "Data & cadangan",
  "help.data.description": "Semuanya tersimpan di PC ini.",
  "help.data.dataFolder": "Folder data",
  "help.data.dataFolderText": "Database dan file desain.",
  "help.data.backupFolder": "Folder cadangan",
  "help.data.backupFolderText":
    "Cadangan dibuat sekali sehari saat aplikasi dibuka; 14 yang terbaru disimpan.",
  "help.data.oneProject": "Satu proyek",
  "help.data.oneProjectText":
    "Bisa dipindahkan sendiri sebagai file .kemxtri: Ekspor… di halaman proyek, Impor… di halaman Ikhtisar.",
  "help.data.logFile": "File log",
  "help.data.logFileText": "Masalah dicatat di sini.",
  "help.data.backupRestore": "Cadangkan atau pulihkan",
  "help.data.backupRestoreText":
    "Buat cadangan sekarang, atau ganti semua data dengan cadangan.",
  "help.data.openSettings": "Buka Pengaturan",
}
