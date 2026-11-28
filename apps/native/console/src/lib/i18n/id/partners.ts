import type { partners as en } from "../en/partners"
import type { Messages } from "../translator"

export const partners: Messages<typeof en> = {
  "partners.customersDescription":
    "Kelola kontak, alamat, dan termin pembayaran pelanggan.",
  "partners.suppliersDescription":
    "Kelola kontak, alamat, dan termin pembayaran pemasok.",
  "partners.addCustomer": "Tambah Pelanggan",
  "partners.addSupplier": "Tambah Pemasok",
  "partners.editCustomer": "Ubah pelanggan",
  "partners.editSupplier": "Ubah pemasok",
  "partners.dialogDescription":
    "Kode dan nama wajib diisi. Masukkan 0 hari untuk pembayaran tunai.",
  "partners.loadingCode": "Mengambil kode berikutnya…",
  "partners.noCustomers": "Belum ada pelanggan",
  "partners.noSuppliers": "Belum ada pemasok",
  "partners.code": "Kode",
  "partners.contactPerson": "Narahubung",
  "partners.phone": "Telepon",
  "partners.email": "Email",
  "partners.address": "Alamat",
  "partners.city": "Kota",
  "partners.taxId": "NPWP",
  "partners.paymentTerms": "Termin pembayaran",
  "partners.paymentTermsDays": "Termin pembayaran (hari)",
  "partners.notes": "Catatan",
  "partners.cash": "Tunai",
  "partners.days": "{count} hari",
  "partners.active": "Aktif",
  "partners.inactive": "Nonaktif",
  "partners.activate": "Aktifkan",
  "partners.deactivate": "Nonaktifkan",
  "partners.activated": "Diaktifkan",
  "partners.deactivated": "Dinonaktifkan",
  "partners.filter": "Filter mitra",
  "partners.filterPlaceholder": "Kode, nama, atau kontak…",
  "partners.noMatch":
    "Tidak ada mitra yang cocok dengan tampilan atau filter ini.",
  "partners.deleteNamed": "Hapus “{name}”?",
  "partners.deleteMany": "Hapus {count} mitra?",
  "partners.deleteWarning": "Tindakan ini tidak dapat dibatalkan.",
  "partners.deleted": "{count} mitra dihapus",
}
