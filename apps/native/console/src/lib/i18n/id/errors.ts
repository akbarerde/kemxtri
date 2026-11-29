import type { errors as en } from "../en/errors"
import type { Messages } from "../translator"

export const errors: Messages<typeof en> = {
  "error.finance.required": "Isi {field}.",
  "error.finance.invalidText":
    "Masukkan maksimal {max} karakter untuk {field}.",
  "error.finance.label.memo": "memo",
  "error.finance.label.lineMemo": "memo baris",
  "error.finance.invalidDate":
    "Masukkan tanggal yang valid dengan format YYYY-MM-DD.",
  "error.finance.invalidRange":
    "Tanggal awal harus sama dengan atau sebelum tanggal akhir.",
  "error.finance.invalidOffset": "Selisih waktu lokal tidak valid.",
  "error.finance.invalidMoney":
    "Masukkan jumlah rupiah yang valid dengan maksimal dua angka desimal.",
  "error.finance.positiveAmount": "Masukkan jumlah yang lebih besar dari nol.",
  "error.finance.moneyOverflow": "Jumlah melebihi batas yang didukung.",
  "error.finance.oneSide":
    "Isi debit atau kredit yang lebih besar dari nol pada setiap baris.",
  "error.finance.unbalanced":
    "Posting memerlukan minimal dua baris dengan total debit dan kredit yang sama dan lebih besar dari nol.",
  "error.finance.invalidVat":
    "Masukkan tarif PPN dari 0% hingga 100% dengan maksimal dua angka desimal.",
  "error.finance.duplicateCode": "Kode “{code}” sudah dipakai akun lain.",
  "error.finance.roleAccount":
    "Akun sistem harus tetap aktif dan tidak dapat dihapus.",
  "error.finance.roleAccountFixed":
    "Akun sistem tetap dengan jenis, pengaturan Kas & Bank, dan induknya.",
  "error.finance.parentHasPostings":
    "Akun yang sudah punya posting tidak bisa diberi subakun. Pindahkan saldonya ke akun lain dulu.",
  "error.finance.reverseBeforeEntry":
    "Tanggal pembalikan tidak boleh sebelum tanggal entri.",
  "error.finance.roleMissing": "Akun sistem yang diperlukan tidak ditemukan.",
  "error.finance.accountMissing": "Akun tidak ditemukan.",
  "error.finance.accountInUse":
    "Akun yang memiliki posting jurnal atau subakun tidak dapat dihapus.",
  "error.finance.accountNotPostable": "Pilih akun aktif tanpa subakun.",
  "error.finance.cashAccountRequired":
    "Pilih akun kas atau bank yang aktif dan tidak memiliki subakun.",
  "error.finance.cashAssetOnly":
    "Hanya akun aset yang dapat ditandai sebagai kas atau bank.",
  "error.finance.typeInUse":
    "Jenis akun yang memiliki posting jurnal atau subakun tidak dapat diubah.",
  "error.finance.invalidParent":
    "Pilih akun tingkat atas dengan jenis yang sama sebagai akun induk.",
  "error.finance.bankCodesExhausted":
    "Semua kode akun bank dari 1-1201 sampai 1-1299 sudah dipakai.",
  "error.finance.chooseAccount": "Pilih akun untuk setiap baris jurnal.",
  "error.finance.sourcePosted": "Dokumen ini sudah memiliki entri jurnal.",
  "error.finance.invalidSource":
    "Sumber entri jurnal atau ID dokumen tidak valid.",
  "error.finance.entryMissing": "Entri jurnal tidak ditemukan.",
  "error.finance.entryLocked":
    "Hanya draf entri manual yang dapat diubah, diposting, atau dihapus di sini.",
  "error.finance.entryCannotReverse":
    "Hanya entri yang sudah diposting dan belum dibalik yang dapat dibalik.",
  "error.finance.reverseAtSource": "Balik entri ini dari dokumen asalnya.",
  "error.finance.openingCounterpart":
    "Saldo awal memerlukan akun ekuitas saldo awal yang terpisah.",
  "error.finance.sameTransferAccount":
    "Pilih akun asal dan tujuan yang berbeda.",
  "error.finance.transferMissing": "Transfer tidak ditemukan.",
  "error.finance.transferNotPosted":
    "Hanya transfer yang sudah diposting yang dapat dibatalkan.",
  "error.finance.expenseMissing": "Biaya tidak ditemukan.",
  "error.finance.expenseLocked":
    "Hanya draf biaya yang dapat diubah, diposting, atau dihapus.",
  "error.finance.expenseNotPosted":
    "Hanya biaya yang sudah diposting yang dapat dibatalkan.",
  "error.finance.expenseAccountRequired":
    "Pilih akun beban yang aktif dan tidak memiliki subakun.",
  "error.finance.supplierRequired": "Pilih pemasok yang aktif.",
  "error.finance.supplierInUse":
    "Pemasok ini digunakan di {count} catatan biaya.",
  "error.finance.storage":
    "Data keuangan tidak dapat dibaca atau disimpan ({detail}).",
  "error.label.name": "Nama",
  "error.label.description": "Deskripsi",
  "error.label.category": "Kategori",
  "error.label.material": "Bahan",
  "error.label.quantity": "Jumlah",
  "error.label.securityCut": "Potongan pengaman",
  "error.label.status": "Status",
  "error.label.project": "Proyek",
  "error.label.wristband": "Gelang",
  "error.label.item": "Barang",
  "error.label.note": "Catatan",
  "error.label.uom": "Satuan",
  "error.label.specifications": "Spesifikasi",
  "error.label.code": "Kode",
  "error.label.partner": "Mitra",
  "error.label.contactPerson": "Narahubung",
  "error.label.phone": "Telepon",
  "error.label.email": "Email",
  "error.label.address": "Alamat",
  "error.label.city": "Kota",
  "error.label.taxId": "NPWP",
  "error.label.paymentTerms": "Termin pembayaran",
  "error.label.notes": "Catatan",
  "error.label.reference": "Referensi",
  "error.label.minStock": "Stok minimum",
  "error.label.unitCost": "Harga satuan",
  "error.label.counted": "Hasil hitung",
  "error.label.opname": "Stok opname",
  "error.inventory.unsupportedUom": "Pilih satuan yang tersedia.",
  "error.label.lockedData": "Data",
  "error.label.lockedQuantity": "Jumlah",
  "error.label.lockedSecurityCut": "Potongan pengaman",
  "error.label.lockedArtwork": "Artwork",
  "error.label.lockedCanvas": "Kanvas",

  "error.storage": "Kesalahan penyimpanan: {detail}",
  "error.database": "kesalahan database: {detail}",
  "error.fileIo": "Sebuah file tidak bisa dibaca atau ditulis: {detail}",
  "error.fileNotFound": "File tidak ditemukan",
  "error.fileNotFoundDetail": "File tidak ditemukan ({detail})",
  "error.fileNotSaved": "File tidak bisa disimpan ({detail}).",
  "error.folderNotFound": "Folder tidak ditemukan",
  "error.newerData":
    "Data ini disimpan oleh KEMXTRI Console versi yang lebih baru. Pasang versi terbaru.",

  "error.required": "{field} wajib diisi",
  "error.tooLong": "{field} maksimal {max} karakter",
  "error.outOfRange": "{field} harus antara {min} dan {max}",
  "error.unknownValue": "{field} berisi nilai yang tidak dikenal “{value}”",
  "error.notFound": "{entity} tidak ditemukan",
  "error.duplicateWristband": "Gelang bernama “{name}” sudah ada di proyek ini",
  "error.notAProject": "File ini bukan proyek KEMXTRI.",
  "error.newerProject":
    "Proyek ini dari KEMXTRI Console versi yang lebih baru.",
  "error.importWhileGenerating": "Tunggu proses hasilkan selesai, lalu impor.",
  "error.projectOnPc": "{name} sudah ada di PC ini.",
  "error.wristbandsElsewhere":
    "Gelang di file ini milik proyek lain di PC ini.",

  "error.inventory.duplicate": "“{name}” sudah ada di {category}.",
  "error.inventory.duplicateCategory": "Kategori ini sudah ada.",
  "error.inventory.unknownCategory": "Pilih kategori yang sudah ada.",
  "error.inventory.invalidParent": "Pilih kategori utama sebagai induk.",
  "error.inventory.categoryHasChildren":
    "Hapus subkategori dari “{name}” terlebih dahulu.",
  "error.inventory.reservedCategory":
    "Nama kategori Material dikhususkan untuk bahan gelang.",
  "error.inventory.categoryInUse":
    "Pindahkan barang dari “{name}” sebelum menghapus kategori.",
  "error.inventory.invalidStockQuantity": "Masukkan jumlah lebih dari nol.",
  "error.inventory.insufficientStock": "Stok yang tersedia hanya {available}.",
  "error.inventory.stockOverflow": "Transaksi ini melebihi batas stok barang.",
  "error.inventory.duplicateCode": "Kode “{code}” sudah dipakai barang lain.",
  "error.inventory.itemReserved":
    "{count} gelang yang belum dicetak memesan “{name}”, jadi nama, satuan, dan kategori Material-nya tidak bisa diubah dan barang ini tidak bisa dihapus.",
  "error.inventory.itemInUse":
    "{count} gelang memakai “{name}”, jadi nama, satuan, dan kategori Material-nya tidak bisa diubah dan barang ini tidak bisa dihapus.",
  "error.inventory.shortStock":
    "{name}: perlu {needed} lembar, stok {onHand}. Catat stok masuk dulu.",
  "error.inventory.opnamePosted":
    "Stok opname ini sudah diposting dan tidak bisa diubah lagi.",
  "error.inventory.wholeQuantity":
    "{field}: masukkan bilangan bulat untuk satuan ini.",
  "error.inventory.decimalQuantity":
    "{field}: masukkan angka mulai 0 dengan paling banyak 3 desimal.",
  "error.inventory.invalidMoney":
    "{field}: masukkan nominal mulai 0 dengan paling banyak 2 desimal.",
  "error.inventory.itemInStock":
    "Catat stok keluar untuk sisa stok “{name}” sebelum menghapus barang.",
  "error.partners.duplicateCode":
    "Kode “{code}” sudah dipakai mitra lain dengan jenis yang sama.",
  "error.partners.invalidEmail":
    "{field} harus memiliki teks di kedua sisi satu tanda @.",
  "error.partners.paymentTerms":
    "Masukkan jumlah hari berupa bilangan bulat dari 0 sampai {max}.",
  "error.partners.codeSequenceExhausted":
    "Kode berikutnya melebihi {max} karakter. Masukkan kode secara manual.",
  "error.artwork.unsupported": "Pilih file PDF, PNG, atau JPG.",
  "error.artwork.unreadablePdf": "File ini bukan PDF yang bisa dibaca.",
  "error.artwork.encrypted":
    "PDF yang dilindungi kata sandi tidak didukung. Ekspor desainnya tanpa kata sandi.",
  "error.artwork.unreadableImage":
    "Gambar ini tidak bisa dibaca. Simpan ulang sebagai PNG atau JPG standar.",
  "error.artwork.rotatedImage":
    "JPG ini tersimpan dalam posisi diputar atau dicerminkan. Simpan dalam posisi tegak (tanpa rotasi), lalu pilih lagi.",
  "error.artwork.imageTooLarge":
    "Piksel gambar ini terlalu banyak. Simpan lebih kecil: 225 × 20 mm pada 300 dpi adalah 2.657 × 236 px.",
  "error.artwork.tooLarge": "File desain maksimal 5 MB.",
  "error.artwork.pageCount":
    "Desain harus berupa PDF satu halaman. File ini punya {count} halaman.",
  "error.artwork.rotated":
    "Halaman desain tidak boleh diputar. Ekspor desainnya tanpa rotasi halaman.",
  "error.artwork.emptyPage": "Desain ini tidak punya ukuran.",
  "error.artwork.needsFit":
    "Pilih Penuh atau Pas: desain ini bukan 225 × 20 mm.",
  "error.artwork.fileName": "Nama file harus 1 sampai 255 karakter.",
  "error.artwork.missing": "Gelang ini belum punya desain.",
  "error.artwork.exact": "Desain ini sudah 225 × 20 mm.",
  "error.artwork.rotatedStored":
    "JPG desain tersimpan dalam posisi diputar atau dicerminkan. Simpan dalam posisi tegak (tanpa rotasi), lalu pilih lagi.",

  "error.data.locked":
    "{what} gelang ini tidak bisa diubah karena dikunci. Buka kuncinya dulu.",
  "error.data.empty": "File ini kosong.",
  "error.data.fileRows": "Satu file maksimal 100.000 baris.",
  "error.data.fileColumns": "Satu file maksimal 50 kolom.",
  "error.data.quantity": "Satu gelang bisa punya 1 sampai 100.000 baris.",
  "error.data.quantityImported":
    "Jumlah mengikuti data yang diimpor. Impor file baru untuk mengubahnya.",
  "error.data.addToCreated":
    "Baris hanya bisa ditambahkan ke data yang diimpor. Naikkan jumlah untuk menambah baris buatan.",
  "error.data.width": "File ini punya {width} kolom; datanya punya {expected}.",
  "error.data.header": "Kolom file tidak cocok dengan data ({columns}).",
  "error.data.maxRows": "Data maksimal 100.000 baris.",
  "error.data.rowsMissing": "Baris {first} sampai {last} tidak ada di data.",
  "error.data.extension": "Pilih file XLSX, XLS, ODS, CSV, atau TXT.",
  "error.data.fileTooLarge": "File ini lebih besar dari 20 MB.",
  "error.data.notUtf8": "Simpan CSV sebagai UTF-8, lalu coba lagi.",
  "error.data.unreadable": "File ini tidak bisa dibaca.",
  "error.data.noColumns": "Tambahkan minimal satu kolom.",
  "error.data.columnName": "Beri nama setiap kolom.",
  "error.data.columnNameLong": "Nama kolom maksimal 40 karakter.",
  "error.data.columnNamesUnique": "Nama kolom tidak boleh sama.",
  "error.data.tooManyColumns": "Maksimal 20 kolom.",
  "error.data.prefix": "Awalan maksimal 4 huruf atau angka.",
  "error.data.hexLength": "Gunakan 4 sampai 10 karakter heksadesimal.",
  "error.data.digits": "Gunakan 1 sampai 6 digit.",
  "error.data.firstNumber": "Nomor pertama harus 0 sampai 999.999.",
  "error.data.needDigits": "Nomor sampai {last} perlu {needed} digit.",
  "error.data.uniqueCodes":
    "Format ini tidak bisa membuat {rows} kode unik. Gunakan lebih banyak karakter heksadesimal.",
  "error.data.staticText":
    "Teks statis berisi 1 sampai 40 huruf, angka, dan spasi.",
  "error.data.importedColumns": "Kolom impor berasal dari file.",
  "error.data.alreadyHasData": "Wristband ini sudah punya data.",
  "error.data.changed":
    "Data sudah berubah. Buka lagi Ubah Data lalu coba lagi.",

  "error.canvas.maxElements": "Satu tata letak maksimal {max} elemen.",
  "error.canvas.id": "Elemen {n}: id-nya kosong atau ganda.",
  "error.canvas.group": "Elemen {n}: id grupnya tidak valid.",
  "error.canvas.source": "Elemen {n}: pilih kolom sumber.",
  "error.canvas.qrSize": "Elemen {n}: kode QR harus {min} sampai {max} mm.",
  "error.canvas.box":
    "Elemen {n}: kotak harus selebar {minWidth} sampai {maxWidth} mm dan setinggi {minHeight} sampai {maxHeight} mm.",
  "error.canvas.textSize":
    "Elemen {n}: ukuran teks harus {min} sampai {max} pt.",
  "error.canvas.rotation": "Elemen {n}: rotasi harus 0 sampai 359°.",
  "error.canvas.colors": "Elemen {n}: nilai warna 0 sampai 100%.",
  "error.canvas.position": "Elemen {n}: posisinya terlalu jauh di luar gelang.",
  "error.canvas.panel":
    "Elemen {n}: panel harus selebar {minWidth} sampai {maxWidth} mm dan setinggi {minHeight} sampai {maxHeight} mm.",
  "error.canvas.columnMissing": "Elemen {n}: “{column}” tidak ada di data.",
  "error.canvas.element": "Elemen {n}: {problem}",
  "error.canvas.rowMissing": "Baris {row} tidak ada di data.",
  "error.canvas.row": "Baris {row}: {problem}",
  "error.canvas.emptyValue": "Nilai kosong.",
  "error.canvas.fontCharacter": "“{char}” tidak bisa dicetak dengan font ini.",
  "error.canvas.qrTooSmall": "Tidak muat dalam kode QR seukuran ini.",
  "error.canvas.tooWide": "Lebih lebar dari kotaknya.",
  "error.canvas.previewFailed": "Pratinjau gagal: {reason}.",
  "error.canvas.checkFailed": "Pemeriksaan gagal: {reason}.",
  "error.canvas.measureFailed": "Pengukuran gagal: {reason}.",

  "error.engine.unreadablePdf": "file bukan PDF yang bisa dibaca",
  "error.engine.encrypted": "PDF dilindungi kata sandi",
  "error.engine.noPages": "PDF tidak punya halaman",
  "error.engine.emptyText": "teksnya kosong",
  "error.engine.character": "karakter “{char}” tidak bisa dicetak",
  "error.engine.qrTooLong": "teks terlalu panjang untuk kode QR",
  "error.engine.unsupported": "file bukan PDF, PNG, atau JPEG",
  "error.engine.image": "gambar tidak bisa dibaca: {detail}",
  "error.engine.rotatedImage":
    "JPEG tersimpan dalam posisi diputar atau dicerminkan",
  "error.engine.imageTooLarge": "piksel gambar terlalu banyak",
  "error.engine.pdfWrite": "penulisan PDF gagal: {detail}",
  "error.engine.render": "render gagal: {detail}",

  "error.generate.notReady":
    "Tambahkan desain, data, dan minimal satu elemen kanvas dulu.",
  "error.generate.hasProblems": "Perbaiki masalah di Pratinjau dulu.",
  "error.generate.cancelled": "Proses hasilkan dibatalkan.",
  "error.generate.notPrinted":
    "Cetak ulang butuh gelang yang masih terkunci dari proses hasilkan terakhirnya.",
  "error.generate.running": "Proses hasilkan sedang berjalan.",
  "error.generate.noNewRows": "Tidak ada baris baru untuk dihasilkan.",
  "error.generate.failed": "Proses hasilkan gagal: {reason}.",
  "error.generate.sheetRange": "Pilih lembar dari 1 sampai {printed}.",
  "error.generate.emptySheet":
    "Proses hasilkan gagal: lembar {sheet} tidak punya baris.",
  "error.generate.sheetMissing": "Lembar {sheet} tidak ada di hasil.",
  "error.generate.range":
    "Satu proses butuh minimal satu baris dan satu lembar.",

  "error.generate.fileExists": "{file} sudah ada.",
  "error.generate.cantWrite": "{path} tidak bisa ditulis: {detail}",
  "error.generate.filesExist": "{first} dan {second} sudah ada.",
  "error.backup.notABackup": "File ini bukan cadangan KEMXTRI.",
  "error.backup.cantOpen": "File tidak bisa dibuka: {detail}",
  "error.backup.newer":
    "Cadangan ini dari KEMXTRI Console versi yang lebih baru.",
  "error.backup.whileGenerating":
    "Tunggu proses hasilkan selesai, lalu pulihkan.",
}
