import type { projects as en } from "../en/projects"
import type { Messages } from "../translator"

export const projects: Messages<typeof en> = {
  "projects.title": "Ikhtisar",
  "projects.description":
    "Setiap proyek mengelompokkan gelang untuk satu acara atau klien.",
  "projects.new": "Proyek Baru",
  "projects.emptyTitle": "Belum ada proyek",
  "projects.emptyDescription":
    "Buat proyek, lalu tambahkan gelang yang akan dicetak.",
  "projects.newTitle": "Proyek baru",
  "projects.editTitle": "Ubah proyek",
  "projects.dialogDescription":
    "Satu proyek mengelompokkan gelang untuk satu acara atau klien.",
  "projects.descriptionPlaceholder":
    "Acara, klien, atau catatan untuk tim cetak",
  "projects.project": "Proyek",
  "projects.wristbands": "Gelang",
  "projects.addWristband": "Tambah gelang",
  "projects.addWristbandEllipsis": "Tambah gelang…",
  "projects.sort.updated": "Terakhir diperbarui",
  "projects.sort.created": "Terbaru",
  "projects.sort.oldest": "Terlama",
  "projects.sort.name": "Nama (A–Z)",
  "projects.sort.wristbands": "Gelang terbanyak",
  "projects.filter": "Filter proyek",
  "projects.filterPlaceholder": "Filter proyek…",
  "projects.noMatch": "Tidak ada proyek yang cocok dengan filter.",
  "projects.deleteOne": "Hapus proyek",
  "projects.deleteMany": "Hapus proyek",
  "projects.deleteManyQuestion":
    "Hapus {count} proyek? Tindakan ini tidak bisa dibatalkan.",
  "projects.deleteOneWithWristbands":
    "Hapus “{name}” beserta {count} gelangnya? Tindakan ini tidak bisa dibatalkan.",
  "projects.deleteManyWithWristbands":
    "Hapus {projects} proyek beserta {count} gelangnya? Tindakan ini tidak bisa dibatalkan.",
  "projects.deletedOne": "Proyek “{name}” dihapus",
  "projects.deletedMany": "{count} proyek dihapus",
  "projects.exported": "Proyek diekspor",
  "projects.imported": "Proyek diimpor",
  "projects.sharedCodes":
    "{count} kode di proyek ini juga dipakai proyek lain di PC ini.",
  "projects.replaceTitle": "Ganti {name}?",
  "projects.replaceRenamed":
    "Proyek di PC ini diganti dengan “{name}” dari file, termasuk gelang, data, kanvas, dan riwayat ekspornya.",
  "projects.replaceSame":
    "Proyek di PC ini diganti dengan proyek dari file, termasuk gelang, data, kanvas, dan riwayat ekspornya.",
  "projects.replace": "Ganti",
  "projects.replacing": "Mengganti…",
  "projects.notFound": "Proyek tidak ditemukan",
  "projects.notFoundDescription":
    "Mungkin sudah dihapus. Gelangnya ikut terhapus.",
  "projects.backToProjects": "Kembali ke proyek",
}
