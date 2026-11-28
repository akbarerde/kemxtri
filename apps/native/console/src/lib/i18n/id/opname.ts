import type { opname as en } from "../en/opname"
import type { Messages } from "../translator"

export const opname: Messages<typeof en> = {
  "opname.description":
    "Hitung barang di rak, lalu posting: setiap selisih menjadi pergerakan Opname.",
  "opname.new": "Opname baru",
  "opname.number": "Nomor",
  "opname.date": "Tanggal",
  "opname.countedItems": "Barang dihitung",
  "opname.differenceValue": "Nilai selisih",
  "opname.emptyTitle": "Belum ada stok opname",
  "opname.emptyDescription":
    "Mulai opname untuk menghitung stok dan membetulkan angka di sistem.",
  "opname.draft": "Draf",
  "opname.posted": "Diposting",
  "opname.draftHelp":
    "Ketik hasil hitungan; kosongkan barang yang tidak dihitung. Posting akan menyesuaikan stok.",
  "opname.postedOn":
    "Diposting {date}. Stok sudah disesuaikan dengan selisihnya.",
  "opname.saveDraft": "Simpan draf",
  "opname.saved": "Draf disimpan",
  "opname.post": "Posting",
  "opname.allCategories": "Semua kategori",
  "opname.systemQty": "Sistem",
  "opname.counted": "Hasil hitung",
  "opname.countedFor": "Hasil hitung {name}",
  "opname.difference": "Selisih",
  "opname.changing": "{count} barang akan berubah",
  "opname.invalidCounts":
    "{count} hasil hitung bukan angka yang sah untuk satuannya.",
  "opname.postTitle": "Posting {number}?",
  "opname.postQuestion":
    "Stok {count} barang akan diubah menjadi hasil hitungan. Opname yang sudah diposting tidak bisa diubah.",
  "opname.postedToast": "Stok opname diposting",
  "opname.deleteTitle": "Hapus {number}?",
  "opname.deleteQuestion": "Draf beserta hasil hitungannya akan dihapus.",
  "opname.deleted": "Draf dihapus",
}
