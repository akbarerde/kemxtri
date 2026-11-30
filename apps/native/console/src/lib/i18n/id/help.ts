import type { help as en } from "../en/help"

/** Halaman Bantuan. */
export const help = {
  "help.description":
    "Cara KEMXTRI Console bekerja dengan tim Anda: masuk, melihat perubahan satu sama lain, dan yang terjadi saat offline.",
  "help.team.title": "Bekerja bersama",
  "help.team.description":
    "Console tidak menyimpan data bisnis di PC ini. Semuanya ada di server KEMXTRI, sehingga semua orang melihat data yang sama.",
  "help.team.signIn": "Masuk",
  "help.team.signInText":
    "Masuk dengan akun dari Pemilik Anda. Aplikasi mengingat Anda di PC ini sampai Anda memilih Keluar dari menu akun di bawah sidebar.",
  "help.team.live": "Perubahan langsung",
  "help.team.liveText":
    "Saat orang lain mengubah pelanggan, dokumen, atau stok, daftar Anda diperbarui sesaat kemudian. Formulir yang sedang terbuka mempertahankan isian Anda sampai Anda menyimpan.",
  "help.team.conflict": "Saat dua orang mengubah data yang sama",
  "help.team.conflictText":
    "Jika orang lain menyimpan lebih dulu, simpanan Anda ditolak dengan “Pengguna lain mengubah data ini”. Pilih Muat ulang untuk melihat perubahannya, lalu ulangi perubahan Anda.",
  "help.team.offline": "Saat server tidak dapat dihubungi",
  "help.team.offlineText":
    "Sebuah spanduk menyatakan Offline. Anda masih dapat membaca data terakhir yang dimuat, tetapi semua perubahan dijeda sampai koneksi kembali.",
  "help.team.update": "Saat aplikasi meminta pembaruan",
  "help.team.updateText":
    "Jika server diperbarui melebihi versi Console ini, aplikasi menampilkan “Perbarui KEMXTRI Console” dan tidak mengirim apa pun sampai versi baru dipasang. Pengecekan berjalan setiap kali aplikasi dibuka dan setiap kali koneksi pulih.",
  "help.team.backups": "Cadangan",
  "help.team.backupsText":
    "Server mencadangkan dirinya setiap malam. Console milik Owner menyimpan salinan cadangan terbaru di PC ini (Pengaturan → Cadangan, Tarik sekarang).",
  "help.roles.title": "Pemilik dan Staf",
  "help.roles.description":
    "Staf dapat melakukan semuanya kecuali pengaturan yang menyangkut uang atau siapa yang boleh masuk.",
  "help.roles.owner": "Pemilik",
  "help.roles.ownerText":
    "Semuanya, termasuk bagan akun, rekening bank dan saldo awal, data perusahaan, penerbitan harga organizer, dan Pengaturan → Pengguna.",
  "help.roles.staff": "Staf",
  "help.roles.staffText":
    "Penjualan, pembelian, inventaris, biaya, dan jurnal, serta membaca laporan. Tombol khusus Pemilik disembunyikan.",
  "help.roles.users": "Menambah orang",
  "help.roles.usersText":
    "Pemilik mengundang seseorang di Pengaturan → Pengguna. Mereka menerima email untuk mengatur kata sandi. Menonaktifkan pengguna langsung mengeluarkannya.",
} as const satisfies Record<keyof typeof en, string>
