import type { artwork as en } from "../en/artwork"
import type { Messages } from "../translator"

export const artwork: Messages<typeof en> = {
  "artwork.notImported": "Desain gagal diimpor",
  "artwork.file": "File",
  "artwork.type": "Jenis",
  "artwork.fileSize": "Ukuran file",
  "artwork.trimBox": "Trim box",
  "artwork.pixels": "Piksel",
  "artwork.resolution": "Resolusi",
  "artwork.dpi": "{dpi} dpi",
  "artwork.imported": "Diimpor",
  "artwork.dropToReplace": "Lepas di sini untuk mengganti desain.",
  "artwork.asItPrints":
    "Seperti yang akan dicetak. Kolom dari data ditempatkan di kanvas.",
  "artwork.lowResolution": "Resolusi rendah",
  "artwork.lowResolutionText":
    "Dengan lebar {mm} mm, gambar ini tercetak pada {dpi} dpi. 300 dpi atau lebih hasilnya tajam.",
  "artwork.replace": "Ganti",
  "artwork.placement": "Penempatan",
  "artwork.fill": "Penuh",
  "artwork.fit": "Pas",
  "artwork.notExact": "{placement} Desain ini bukan 225 × 20 mm.",
  "artwork.remove": "Hapus",
  "artwork.removeTitle": "Hapus desain",
  "artwork.removeQuestion": "Hapus desain dari “{name}”?",
  "artwork.removed": "Desain dihapus",
  "artwork.securityCutPosition": "Posisi potongan pengaman",
  "artwork.securityCutHelp":
    "Ujung desain tempat tab pengunci: zona 25 mm yang diarsir di atas. Selalu menghadap ke tengah lembar.",
  "artwork.previewOf": "Pratinjau {name}",
  "artwork.dropHere": "Lepas desain di sini",
  "artwork.dropHint":
    "PDF, PNG, atau JPG · maks. 5 MB · 225 × 20 mm, atau disesuaikan",
  "artwork.chooseFile": "Pilih file",
  "artwork.placeTitle": "Tempatkan desain",
  "artwork.placeDescription":
    "{file} berukuran {size}, bukan 225 × 20 mm. Pilih cara menempatkannya di gelang.",
  "artwork.fillHelp": "Menutupi seluruh gelang; bagian yang berlebih dipotong.",
  "artwork.fitHelp": "Seluruh desain terlihat; sisanya putih.",
  "artwork.dpiNote": "{dpi} dpi.",
  "artwork.dpiNoteLow": "{dpi} dpi (di bawah 300).",
  "artwork.import": "Impor",
  "artwork.placement.fillX": "Penuh: {mm} terpotong di kiri dan kanan.",
  "artwork.placement.fillY": "Penuh: {mm} terpotong di atas dan bawah.",
  "artwork.placement.fitX": "Pas: {mm} area putih di kiri dan kanan.",
  "artwork.placement.fitY": "Pas: {mm} area putih di atas dan bawah.",
  "artwork.placement.exact": "Ukurannya tepat.",
  "files.artwork": "Desain (PDF, PNG, JPG)",
  "files.data": "XLSX atau CSV",
  "files.backup": "Cadangan KEMXTRI",
  "files.project": "Proyek KEMXTRI",
}
