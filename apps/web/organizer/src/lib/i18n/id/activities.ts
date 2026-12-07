import type { activities as en } from "../en/activities"
import type { Message } from "@kemxtri/ui/lib/translator"

export const activities: Record<keyof typeof en, Message> = {
  "activities.title": "Activity",
  "activities.manage": "Kelola Activity",
  "activities.intro":
    "Siapkan Activity sebagai draf privat selama pengajuan Anda ditinjau. Publikasi, penjualan tiket, dan pembayaran gelang memerlukan organizer yang sudah disetujui.",
  "activities.loadFailed": "Activity tidak dapat dimuat. Coba lagi.",
  "activities.noAccess":
    "Organizer ini bukan milik Anda, atau akun Anda tidak dapat mengelola Activity-nya.",
  "activities.empty": "Belum ada Activity. Buat draf untuk memulai.",
  "activities.newTitle": "Activity baru",
  "activities.name": "Nama",
  "activities.create": "Buat draf",
  "activities.createFailed": "Draf tidak dapat dibuat. Coba lagi.",
  "activities.untitled": "Draf tanpa nama",
  "activities.open": "Buka",
  "activities.back": "Kembali ke Activity",
  "activities.status": "Status",
  "activities.status.draft": "Draf",
  "activities.status.published": "Terbit",
  "activities.status.completed": "Selesai",
  "activities.status.archived": "Diarsipkan",
  "activities.status.cancelled": "Dibatalkan",
  "activities.visibility.private": "Privat",
  "activities.visibility.public": "Publik",
  "activities.noSchedule": "Belum ada jadwal",
  "activities.approvedNote":
    "Organizer ini sudah disetujui. Anda dapat menerbitkan saat draf siap.",
  "activities.reviewNote":
    "Organizer ini belum disetujui. Anda tetap dapat menyiapkan draf; draf tetap privat dan belum dapat diterbitkan atau dijual.",
  "activities.readOnly": "Activity ini tidak dapat lagi diubah di sini.",
  "activities.details": "Detail",
  "activities.description": "Deskripsi",
  "activities.location": "Lokasi",
  "activities.venue": "Venue",
  "activities.schedule": "Jadwal",
  "activities.scheduleHelp":
    "Waktu adalah jam dinding pada zona waktu Activity. Jam yang dilewati atau berulang saat peralihan waktu musim panas memerlukan waktu pasti dengan offset, misalnya 2027-11-07T01:30:00-05:00.",
  "activities.timeZone": "Zona waktu (nama IANA)",
  "activities.start": "Mulai",
  "activities.end": "Selesai",
  "activities.utcShown": "Tersimpan sebagai {instant} UTC",
  "activities.tickets": "Jenis tiket",
  "activities.ticketsHelp":
    "Harga dalam rupiah. Periode penjualan memakai zona waktu Activity. Penjualan tiket baru dibuka setelah publikasi.",
  "activities.ticketsNone": "Belum ada jenis tiket.",
  "activities.ticketName": "Nama tiket",
  "activities.ticketPrice": "Harga (IDR)",
  "activities.ticketQuantity": "Jumlah",
  "activities.saleStart": "Penjualan dibuka",
  "activities.saleEnd": "Penjualan ditutup",
  "activities.addTicket": "Tambah jenis tiket",
  "activities.removeTicket": "Hapus jenis tiket {number}",
  "activities.media": "Foto",
  "activities.mediaHelp": "PNG, JPEG, atau WebP, maksimal 2 MB.",
  "activities.profile": "Foto profil",
  "activities.banner": "Banner",
  "activities.upload": "Unggah",
  "activities.remove": "Hapus",
  "activities.mediaNone": "Belum ada",
  "activities.mediaAlt": "{kind} Activity ini",
  "activities.wristbands": "Desain gelang",
  "activities.wristbandsHelp":
    "Rancang gelang untuk Activity ini selagi draf masih privat. Pembayarannya memerlukan organizer yang sudah disetujui.",
  "activities.designWristband": "Rancang gelang",
  "activities.save": "Simpan draf",
  "activities.saved": "Draf tersimpan.",
  "activities.publication": "Publikasi",
  "activities.publishVisibility": "Tampilkan di marketplace",
  "activities.publish": "Terbitkan",
  "activities.published": "Sudah terbit.",
  "activities.setPublic": "Tampilkan di marketplace",
  "activities.setPrivate": "Hapus dari marketplace",
  "activities.listingChanged": "Tampilan diperbarui.",
  "activities.cantPublish": "Anda tidak dapat menerbitkan Activity ini.",
  "activities.issue.start": "Isi waktu mulai sebelum waktu selesai.",
  "activities.issue.end": "Waktu selesai tidak boleh sebelum waktu mulai.",
  "activities.issue.timeZone": "Isi zona waktu.",
  "activities.issue.ticketSchedule":
    "Isi waktu mulai dan zona waktu sebelum menambah waktu penjualan tiket.",
  "activities.issue.ticketName": "Setiap jenis tiket perlu nama.",
  "activities.issue.ticketPrice":
    "Isi setiap harga sebagai bilangan bulat rupiah.",
  "activities.issue.ticketQuantity":
    "Isi setiap jumlah sebagai bilangan bulat.",
  "activities.issue.ticketWindow":
    "Setiap penjualan harus ditutup setelah dibuka.",
  "activities.error.generic": "Terjadi kesalahan. Coba lagi.",
  "activities.error.forbidden":
    "Akun Anda tidak dapat melakukan ini untuk organizer ini.",
  "activities.error.stale":
    "Ada versi yang lebih baru. Muat ulang halaman, lalu terapkan perubahan Anda lagi.",
  "activities.error.invalidText":
    "Ada teks yang terlalu panjang atau berisi karakter yang tidak diizinkan.",
  "activities.error.tooManyTickets":
    "Satu Activity dapat memiliki hingga 20 jenis tiket.",
  "activities.error.invalidTicket":
    "Jenis tiket perlu nama, harga 0 sampai 100.000.000, jumlah 1 sampai 1.000.000, dan penjualan yang ditutup setelah dibuka.",
  "activities.error.notDraft":
    "Hanya draf privat yang dapat diubah atau diterbitkan.",
  "activities.error.notPublished":
    "Hanya Activity yang terbit yang dapat mengubah tampilannya.",
  "activities.error.approvalRequired":
    "Organizer harus disetujui lebih dulu. Draf Anda aman dan tetap privat.",
  "activities.error.nameRequired": "Beri nama Activity lebih dulu.",
  "activities.error.scheduleRequired":
    "Atur waktu mulai dan zona waktu lebih dulu.",
  "activities.error.timeZone": "Itu bukan nama zona waktu yang valid.",
  "activities.error.localTime":
    "Waktu itu tidak ada atau terjadi dua kali pada zona waktu ini. Isi waktu pasti dengan offset.",
  "activities.error.endBeforeStart":
    "Waktu selesai tidak boleh sebelum waktu mulai.",
  "activities.error.mediaUnsupported":
    "Gunakan foto PNG, JPEG, atau WebP maksimal 2 MB.",
  "activities.error.limit":
    "Organizer ini telah mencapai batas jumlah Activity.",
  "activities.error.invalidRequest": "Periksa formulir lalu coba lagi.",
}
