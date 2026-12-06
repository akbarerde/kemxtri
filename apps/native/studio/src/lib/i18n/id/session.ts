import type { session as en } from "../en/session"

/** Masuk (teks bersama dari `@kemxtri/auth-client/session`) dan menu pengguna. */
export const session = {
  "session.title": "Masuk ke KEMXTRI {app}",
  "session.intro": "Gunakan akun yang diberikan tim KEMXTRI Anda.",
  "session.email": "Email",
  "session.password": "Kata sandi",
  "session.signIn": "Masuk",
  "session.browserIntro": "Lanjutkan di browser bawaan untuk masuk.",
  "session.browserLogoutPending": "Selesaikan proses keluar di browser.",
  "session.signOutUnconfirmed":
    "Server belum mengonfirmasi proses keluar. Coba lagi.",
  "session.retryBrowserLogout": "Buka browser untuk keluar",
  "session.activateAccount":
    "Aktifkan akun lama Anda di situs KEMXTRI terlebih dahulu.",
  "session.signingIn": "Sedang masuk…",
  "session.serverSettings": "Pengaturan server",
  "session.serverUrl": "Alamat server",
  "session.serverUrlHint": "Ubah hanya jika tim Anda memintanya.",
  "session.serverUrlInvalid":
    "Masukkan alamat lengkap yang diawali https:// (http:// hanya untuk localhost).",
  "session.retry": "Coba lagi",
  "session.unreachable": "Server tidak dapat dihubungi.",
  "session.unreachableHint":
    "Periksa koneksi internet dan alamat server, lalu coba lagi.",
  "session.wrongCredentials": "Email atau kata sandi salah.",
  "session.notVerified": "Email ini belum diverifikasi.",
  "session.tooMany": "Terlalu banyak percobaan. Tunggu semenit lalu coba lagi.",
  "session.failed": "Tidak dapat masuk. Coba lagi.",
  "session.expired": "Sesi Anda berakhir. Masuk lagi.",
  "session.update": "Perbarui KEMXTRI {app} agar tetap berfungsi.",
  "session.updateHint":
    "Versi ini terlalu lama untuk server. Pasang KEMXTRI {app} terbaru.",
  "session.loading": "Menghubungkan…",
  "error.auth.internalOnly": "Akun ini tidak dapat masuk di sini.",
  "user.menu": "Menu akun",
  "user.signOut": "Keluar",
  "user.role.owner": "Pemilik",
  "user.role.staff": "Staf",
  "offline.banner":
    "Offline — perubahan dijeda. Anda melihat data terakhir yang dimuat.",
  "conflict.reload": "Muat ulang",
} as const satisfies Record<keyof typeof en, string>
