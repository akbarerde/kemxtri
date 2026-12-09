import type { generate as en } from "../en/generate"
import type { Messages } from "../translator"

export const generate: Messages<typeof en> = {
  "generate.title": "Hasilkan",
  "generate.description":
    "PDF siap cetak dan file data, disimpan ke folder. Setelah itu gelang dikunci.",
  "generate.reprintDescription":
    "Lembar yang sudah dicetak, dibuat lagi sebagai PDF siap cetak di folder.",
  "generate.reading": "Membaca gelang…",
  "generate.done": "Selesai",
  "generate.savedBoth": "{pdf} dan {data} disimpan ke {folder}.",
  "generate.savedPdf": "{pdf} disimpan ke {folder}.",
  "generate.savedToast": "{file} disimpan",
  "generate.print": "Cetak",
  "generate.newRows": "Hanya baris baru ({first}–{last})",
  "generate.newRowsHelp": "Di lembar baru, mulai PAGE. {page}.",
  "generate.allRows": "Semua baris (1–{rows})",
  "generate.reprint": "Cetak ulang lembar",
  "generate.firstSheet": "Lembar pertama",
  "generate.lastSheet": "Lembar terakhir",
  "generate.to": "sampai",
  "generate.ofPages": "dari PAGE. 1–{printed}",
  "generate.reprintHelp":
    "Persis seperti yang dicetak, menurut nomor PAGE di lembar. Hanya PDF yang ditulis.",
  "generate.folder": "Folder",
  "generate.chooseFolder": "Pilih folder…",
  "generate.noFolder": "Belum ada folder",
  "generate.writesBoth": "Menulis {pdf} dan {data}.",
  "generate.writesPdf": "Menulis {pdf}.",
  "generate.progress": "Menghasilkan lembar {done} dari {total}…",
  "generate.nothing": "Tidak ada yang dihasilkan",
  "generate.replaceTitle": "Ganti file yang sudah ada?",
  "generate.replace": "Ganti",
  "generate.notReady": "Butuh desain, data, dan kanvas yang sudah disimpan.",
  "generate.generateCount": "Hasilkan {count}…",
  "generate.batchTitle": "Hasilkan {count} gelang",
  "generate.batchDescription":
    "Satu per satu ke satu folder: masing-masing PDF dan file datanya. Hanya baris baru bila ada baris yang ditambahkan sejak cetakan terakhir, selain itu semua baris.",
  "generate.replaceExisting": "Ganti file yang sudah ada",
  "generate.batchStart": "Hasilkan {count}",
  "generate.batchSaved": "{pdf} disimpan.",
  "generate.batchCancelled": "Dibatalkan.",
  "generate.batchSummary": "{done} dari {count} dihasilkan",
  "generate.batchToast": "{done} dari {count} dihasilkan",
  "generate.openInventory": "Buka Inventaris",
}
