import type { inventory as en } from "../en/inventory"
import type { Messages } from "../translator"

export const inventory: Messages<typeof en> = {
  "inventory.item": "Barang",
  "inventory.category": "Kategori",
  "inventory.addItem": "Tambah Barang",
  "inventory.addTitle": "Tambah barang",
  "inventory.editTitle": "Ubah barang",
  "inventory.dialogDescription":
    "Barang berkategori Material menjadi pilihan bahan gelang.",
  "inventory.namePlaceholder": "Misalnya Art Paper",
  "inventory.categoryPlaceholder": "Misalnya Material",
  "inventory.added": "Barang ditambahkan",
  "inventory.emptyTitle": "Belum ada barang",
  "inventory.emptyDescription":
    "Tambahkan barang yang disimpan di gudang. Barang berkategori Material menjadi pilihan bahan gelang.",
  "inventory.filter": "Filter barang",
  "inventory.filterPlaceholder": "Filter barang…",
  "inventory.noMatch": "Tidak ada barang yang cocok.",
  "inventory.deleteOne": "Hapus barang",
  "inventory.deleteMany": "Hapus barang",
  "inventory.deleteManyQuestion":
    "Hapus {count} barang? Tindakan ini tidak bisa dibatalkan.",
  "inventory.deleteNote": "Gelang tetap memakai bahan yang sudah tersimpan.",
  "inventory.deletedOne": "Barang “{name}” dihapus",
  "inventory.deletedMany": "{count} barang dihapus",
}
