import type { sharing as en } from "../en/sharing"
import type { Messages } from "../translator"

export const sharing: Messages<typeof en> = {
  "sharing.column": "Berbagi",
  "sharing.badge.editingHere": "Diedit di sini",
  "sharing.badge.lockedBy": "Sedang diedit oleh {name} di {device}",
  "sharing.badge.readOnly": "Hanya baca",
  "sharing.badge.notHere": "Ada di server",
  "sharing.badge.mine": "Belum di-check-in",
  "sharing.badge.conflictCopy": "Salinan konflik",
  "sharing.badge.unknownDevice": "PC lain",
  "sharing.readOnlyNotice": "Hanya baca — check-out proyek ini untuk mengedit",
  "sharing.editingNotice":
    "Anda sedang mengedit proyek ini. Perubahan di-check-in tiap 5 menit saat daring, dan saat Anda menekan Selesai mengedit.",
  "sharing.conflictNotice":
    "Proyek ini disimpan saat kuncinya dibuka paksa. Tekan Selesai mengedit untuk meng-check-in-nya sebagai proyek tersendiri.",
  "sharing.edit": "Edit",
  "sharing.doneEditing": "Selesai mengedit",
  "sharing.open": "Buka",
  "sharing.opening": "Membuka…",
  "sharing.checkoutDone": "Sudah di-check-out. Anda bisa mengedit proyek ini.",
  "sharing.doneEditingDone":
    "Di-check-in sebagai versi {version}. Orang lain bisa mengeditnya sekarang.",
  "sharing.conflictCopyMade":
    "Kunci proyek ini dibuka paksa saat Anda pergi. Perubahan Anda disimpan sebagai “{name}”.",
  "sharing.serverProjects": "Proyek di server",
  "sharing.serverProjectsHint":
    "Proyek ini belum ada di PC ini. Buka untuk membaca, atau check-out untuk mengedit.",
  "sharing.offlineList": "Luring — hanya proyek di PC ini yang ditampilkan.",
  "error.studio.locked": "Sedang diedit oleh {name} di {device}.",
  "error.studio.notHolder": "PC ini tidak lagi memegang proyek ini.",
  "error.studio.staleBundle":
    "Proyek punya versi lebih baru di server. Buka lagi untuk melihatnya.",
  "error.studio.noBundle": "Proyek ini belum di-check-in.",
  "error.studio.readOnly": "Hanya baca — check-out proyek ini untuk mengedit",
  "error.studio.bundleDamaged":
    "File proyek tiba dalam keadaan rusak. Coba check-in lagi.",
  "error.studio.uploadCut": "Koneksi terputus saat mengirim proyek. Coba lagi.",
  "error.studio.bundleTooLarge": "Proyek terlalu besar untuk dikirim.",
}
