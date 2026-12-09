import type { wristband as en } from "../en/wristband"
import type { Messages } from "../translator"

export const wristband: Messages<typeof en> = {
  "wristband.wristband": "Gelang",
  "wristband.project": "Proyek",
  "wristband.category": "Kategori",
  "wristband.material": "Bahan",
  "wristband.sheetsHint":
    "Perlu {needed} lembar {name} (30 gelang per lembar) · tersedia {available}",
  "wristband.sheetsShort":
    "Perlu {needed} lembar {name}, hanya tersedia {available}. Generate membutuhkan stoknya.",
  "wristband.notInSheets":
    "{name} tidak distok per lembar, jadi Inventaris tidak mengikuti gelang ini.",
  "wristband.quantity": "Jumlah",
  "wristband.qty": "Jml",
  "wristband.securityCut": "Potongan pengaman",
  "wristband.pcs": "{count} pcs",
  "wristband.status.in_progress": "Dalam proses",
  "wristband.status.ready_to_export": "Siap dihasilkan",
  "wristband.status.exported": "Dihasilkan",
  "wristband.codeClash": "Kode bentrok",
  "wristband.tab.artwork": "Desain",
  "wristband.tab.data": "Data",
  "wristband.tab.canvas": "Kanvas",
  "wristband.canvasNeeds": "Tambahkan desain dan data dulu.",
  "wristband.next": "Lanjut",
  "wristband.nextNeedsArtwork": "Tambahkan desain untuk melanjutkan.",
  "wristband.addTitle": "Tambah gelang",
  "wristband.editTitle": "Ubah gelang",
  "wristband.addDescription":
    "Satu jenis gelang untuk dicetak. Desain dan data menyusul.",
  "wristband.editDescription": "Detail gelang ini.",
  "wristband.addAction": "Tambah Gelang",
  "wristband.namePlaceholder": "Misalnya VIP Hari 1",
  "wristband.descriptionPlaceholder": "Opsional, misalnya gerbang atau harinya",
  "wristband.categoryPlaceholder": "Misalnya VVIP, Kru, GA",
  "wristband.materialPlaceholder": "Pilih bahan",
  "wristband.materialMissing": "{name} (tidak ada di Inventaris)",
  "wristband.noMaterials":
    "Belum ada bahan. Tambahkan di Inventaris, dengan kategori Material.",
  "wristband.openInventory": "Buka Inventaris",
  "wristband.quantityPlaceholder": "Misalnya 10.000",
  "wristband.suggestedCategories": "Saran kategori",
  "wristband.quantityFollowsData":
    "Jumlah mengikuti data yang diimpor. Impor file baru di tab Data untuk mengubahnya.",
  "wristband.quantityEmpty": "Isi jumlahnya",
  "wristband.quantityFormat": "Isi bilangan bulat, misalnya 10.000",
  "wristband.quantityRange": "Jumlah harus antara {min} dan {max}",
  "wristband.emptyTitle": "Belum ada gelang",
  "wristband.emptyDescription":
    "Tambahkan gelang beserta kategori, jumlah, dan tambahannya.",
  "wristband.generateBlockedHint":
    "Hanya gelang berstatus siap yang dapat dihasilkan.",
  "wristband.generatePartialHint":
    "Hanya gelang berstatus siap dalam seleksi yang akan dihasilkan.",
  "wristband.searchPlaceholder":
    "Cari nama, proyek, kategori atau material…",
  "wristband.noSearchMatch": "Tidak ada gelang yang cocok dengan pencarian.",
  "wristband.selectAllReady": "Pilih semua {count} yang siap",
  "wristband.deleteMore": "dan {count} lagi",
  "wristband.clearSearch": "Hapus pencarian",
  "wristband.noStatusMatch": "Tidak ada gelang dengan status ini.",
  "wristband.deleteOne": "Hapus gelang",
  "wristband.deleteMany": "Hapus gelang",
  "wristband.deleteManyQuestion":
    "Hapus {count} gelang? Tindakan ini tidak bisa dibatalkan.",
  "wristband.deletedOne": "Gelang “{name}” dihapus",
  "wristband.deletedMany": "{count} gelang dihapus",
  "wristband.notFound": "Gelang tidak ditemukan",
  "wristband.notFoundDescription": "Mungkin sudah dihapus.",
  "wristband.backToProject": "Kembali ke proyek",
  "wristband.backToNamedProject": "Kembali ke {name}",
}
