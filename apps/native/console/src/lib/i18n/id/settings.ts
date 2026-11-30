import type { settings as en } from "../en/settings"
import type { Messages } from "../translator"

export const settings: Messages<typeof en> = {
  "settings.description":
    "Bahasa dan tema, lokasi data, cadangannya, dan versi aplikasi ini.",
  "settings.general.title": "Umum",
  "settings.general.description": "Tampilan KEMXTRI Console di PC ini.",
  "settings.language": "Bahasa",
  "settings.languageText": "Bahasa seluruh aplikasi.",
  "settings.theme": "Tema",
  "settings.themeText": "Terang, gelap, atau Sistem untuk mengikuti Windows.",
  "settings.light": "Terang",
  "settings.dark": "Gelap",
  "settings.system": "Sistem",
  "settings.data.title": "Data & cadangan",
  "settings.data.description":
    "Proyek, gelang, data, kanvas, dan desain disimpan di PC ini.",
  "settings.dataFolder": "Folder data",
  "settings.dataFolderText": "Database dan file desain.",
  "settings.backupFolder": "Folder cadangan",
  "settings.backupFolderText": "Tempat cadangan disimpan secara bawaan.",
  "settings.automatic": "Cadangan otomatis",
  "settings.automaticText":
    "Dibuat sekali sehari saat aplikasi dibuka; 14 yang terbaru disimpan.",
  "settings.automaticCount": "{count} dari 14",
  "settings.newest": "Cadangan terbaru",
  "settings.noneYet": "Belum ada",
  "settings.backUpNow": "Cadangkan sekarang…",
  "settings.backingUp": "Mencadangkan…",
  "settings.backupSaved": "Cadangan disimpan",
  "settings.restore": "Pulihkan",
  "settings.restoreText":
    "Ganti semua data dengan cadangan. Data yang ada dicadangkan dulu.",
  "settings.restoreFrom": "Pulihkan dari cadangan…",
  "settings.restoreTitle": "Pulihkan cadangan dari {date}?",
  "settings.restoreDescription":
    "Ini mengganti semua proyek, gelang, data, kanvas, dan desain dengan isi cadangan. Data yang ada dicadangkan dulu.",
  "settings.restoring": "Memulihkan…",
  "settings.restored": "Cadangan dipulihkan",
  "users.title": "Pengguna",
  "users.description":
    "Siapa yang dapat masuk ke Console dan Studio. Email undangan memungkinkan pengguna baru mengatur kata sandi.",
  "users.role": "Peran",
  "users.invite": "Kirim undangan",
  "users.invited": "Undangan dikirim ke {email}.",
  "users.you": "Anda",
  "users.pending": "Diundang",
  "users.disabled": "Nonaktif",
  "users.enable": "Aktifkan",
  "users.disable": "Nonaktifkan",
  "settings.about.title": "Tentang",
  "settings.version": "Versi",
  "settings.server": "Server",
  "settings.serverText": "Server KEMXTRI tempat aplikasi ini masuk.",
  "settings.logFile": "File log",
  "settings.logFileText":
    "Masalah dicatat di sini; kirimkan file ini saat meminta bantuan.",
  "settings.unavailable": "Tidak tersedia",
  "app.notFound": "Halaman yang diminta tidak ditemukan.",
  "app.loading": "Memuat…",
}
