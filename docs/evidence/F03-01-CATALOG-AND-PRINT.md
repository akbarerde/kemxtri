# F03-01 · Pemetaan katalog dan uji cetak O-06

Pekerjaan ini memakai data dan fixture sintetis. Sejak 6 Desember 2026 tugas dibagi dua: **cakupan development** (skema, pemetaan, aturan penawaran, fixture digital dan tes otomatis) dicentang dan digabung, sedangkan sampel fisik O-06, pengukuran printer, kalibrasi pada material nyata dan pengesahan katalog oleh Produk pindah ke gerbang [G-UJI](../business/TASKS.md#g-uji) dan **belum lulus**. Seluruh nilai parameter layout di bawah adalah asumsi warisan Studio yang berstatus `assumed` (belum terkalibrasi dan belum disahkan). Tidak ada varian yang ditawarkan sampai bukti O-06 dan pengesahan Produk tercatat. [F03-01](../business/TASKS.md#f03-01) · [F01-03](../business/TASKS.md#f01-03) · [O-06](../business/ROADMAP-AND-DECISIONS.md#tindak-lanjut-yang-masih-terbuka)

## Katalog dan riwayat harga

Migrasi `catalog` v1 mendaftarkan enam varian dengan revisi pertama sebagai kandidat. Cocokkan alias per versi dengan memangkas spasi tepi dan menyamakan kapital ASCII. Pertahankan nama asal untuk quote lama. Harga dan minimum berasal dari satu entri material yang cocok pada versi yang dipilih. Produk menetapkan harga serta minimum bila belum ada padanan dan mengonfirmasi ketersediaan bersama Produksi. [Katalog blueprint](../../KEMXTRI.md#121-product-catalog) · [FR-04](../business/PRD.md#fr-04)

| Varian | Alias harga lama | Kandidat revisi pertama |
| --- | --- | --- |
| Kertas Art Paper | Art Paper | `paper-art/r1` |
| Kertas LMO | LMO, LMO Paper | `paper-lmo/r1` |
| Kertas Tyvek | Tyvek, Tyvek Paper, Tyvek® Paper, Tyvek(R) Paper | `paper-tyvek/r1` |
| Kain Polyester | Polyester | `fabric-polyester/r1` |
| Kain Satin | Satin | `fabric-satin/r1` |
| Kain Tissue | Tissue | `fabric-tissue/r1` |

Untuk masing-masing kandidat, evaluasi kombinasi eksplisit `tanpa fitur`, `nomor`, `QR`, dan `QR + nomor`. Persetujuan berlaku pada kombinasi lengkap, sisi penutup, revisi template, material dan profil printer/proses yang diuji. Pilihan yang ditawarkan harus sesuai hasil O-06 dari Studio dan Produksi, memiliki tarif serta minimum yang disahkan, dan tersedia untuk dipesan. Perubahan revisi tidak mengubah konfigurasi atau harga yang sudah direkam pada pesanan. [BR-02](../business/BRD.md#br-02) · [Keputusan wawancara 6–7](../business/ROADMAP-AND-DECISIONS.md#wawancara-kesiapan-implementasi)

Pembacaan internal `catalog::load` menampilkan penawaran hanya untuk varian tersedia dengan satu padanan tarif versi terbaru dan persetujuan atas payload serta generasi harga sumber. Setiap penawaran membawa bukti dan parameter revisi aktif untuk satu kombinasi fitur, sisi penutup, dan profil printer. `offer_for` memeriksa ketiganya secara tepat, termasuk kombinasi gabungan QR dan nomor. Entri awal memiliki daftar penawaran kosong. Versi lama dapat dibaca untuk rekonsiliasi, dan harga tetap bersumber dari tabel lama. Reset impor menaikkan generasi sumber sehingga persetujuan lama berhenti berlaku meskipun payload dimuat kembali. [Pemetaan katalog Core](../../services/core/modules/organizer/src/catalog.rs) · [Skema katalog](../../services/core/modules/organizer/src/infrastructure/catalog.sql)

## Parameter layout per revisi template

Tabel `catalog.print_template_revisions` menyimpan parameter layout setiap revisi sebagai kolom bertipe. Kolom `calibration` bernilai `assumed` (awal) atau `calibrated`. Nilai `calibrated` hanya diterima bila `evidence_ref` terisi dan semua ukuran fisik terisi, sehingga nilai yang belum diketahui (NULL) tidak bisa dianggap terukur. Persetujuan penawaran (`print_template_approvals`) terikat ke revisi berstatus `calibrated` melalui kunci asing, dan revisi yang sudah punya persetujuan tidak bisa diturunkan kembali. `catalog::load` mengembalikan `TemplateParameters` beserta statusnya untuk setiap varian, sehingga UI atau dokumen apa pun dapat menandai nilai yang belum disahkan.

| Parameter | Kolom | Nilai awal (`assumed`) | Asal asumsi |
| --- | --- | --- | --- |
| Area cetak | `print_area_width_mm`, `print_area_height_mm` | Kertas 455 × 315 mm, kain kosong | Lembar nominal Studio. Geometri media kain belum ditetapkan Produksi |
| Slot | `slot_width_mm`, `slot_height_mm`, `slots_per_sheet` | Kertas 225 × 20 mm, 30 slot (sama dengan `kemxtri_production::SLOTS_PER_SHEET`), kain kosong | Imposisi 2 × 15 dan kapasitas stok lama. Uji katalog menyamakan 30 dengan konstanta produksi |
| Bleed | `bleed_mm` | Kertas 0, kain kosong | Grid lama tanpa celah. Bleed produksi belum diukur |
| Toleransi | `trim_tolerance_mm` | 0,01 | Toleransi trim PDF digital Studio, bukan toleransi potong fisik |
| Font minimum | `font_min_pt` | 5 | Preset UID lama |
| QR minimum | `qr_min_module_mm` | 0,5 | Preflight lama. Panel lama 16 mm tidak memuat zona tenang penuh (lihat di bawah) |
| Format unggah | `upload_formats`, `upload_max_bytes` | PNG, JPEG, PDF, 5 MiB | Aturan artwork Studio |

Revisi baru selalu dimulai sebagai `assumed` tanpa persetujuan, sehingga perubahan template menghentikan penawaran sampai diukur ulang. Persetujuan lama tetap melekat pada revisi lamanya.

| Sumber lama | Pemetaan dan verifikasi |
| --- | --- |
| `organizer.price_tables` | Baca versi `published` dari proyeksi F01-03 `catalog.legacy_price_tables`. Cocokkan `version` SQL dengan `json.version`. Versi, waktu terbit `publishedAtMs`, metadata audit SQL dan JSON utuh tetap tersedia di sumber untuk rekonsiliasi. Draf tetap dapat diedit melalui jalur lama. |
| `materials[].name` | Hubungkan entri dengan satu varian per versi. Tahan pemetaan otomatis bila nama belum dikenal atau beberapa entri pada satu versi menuju varian yang sama. Simpan semua entri asal untuk konfirmasi Produk. `Baseline Paper` tetap menjadi kontrol historis sintetis. |
| `materials[].tiers[]` | Pertahankan setiap batas bawah inklusif `minQty` dan `priceRp` dalam rupiah per gelang. Tarif menggunakan tier terakhir dengan batas ≤ kuantitas. Jangan mengisi harga versi terbaru dari versi sebelumnya ketika material hilang. |
| `minimumQty`, `gramsPer100` | Salin minimum terpisah dari batas tier pertama. Pertahankan gram per 100 unit dan jangan mengonversi ke berat lembar. |
| `qrRp`, `numberRp`, `taxRateBp`, `leadDays`, `quoteAbove` | Pertahankan biaya tambahan per gelang, basis poin pajak opsional, estimasi hari dan batas penawaran manual per versi. Boolean fitur dalam quote lama menentukan biaya. Kelayakan produksi di katalog target berasal dari revisi dan kombinasi yang lulus O-06. |

Uji gabungan sintetis memakai binary Core penuh hasil `cargo build --locked -p kemxtri-core-api` pada basis `master` `f5048af` dan satu container `postgres:17` baru (17.12) dengan role non-superuser. Harness [`tests/contract/f03-01-catalog.ps1`](../../tests/contract/f03-01-catalog.ps1) menjalankan Core pada database kosong, mensimulasikan database yang berhenti di ledger F01-03 dengan harga terbit lama, lalu memulai ulang Core. Hasilnya: `catalog` v1 tercatat satu kali, ledger lama tidak berubah, harga lama versi 9 tetap dilayani, dan start ketiga menerapkan nol langkah. Harness tidak memakai data lama atau arsip, dan container dihapus sesudahnya.

Uji katalog membandingkan seluruh baris harga sumber beserta metadata sebelum dan sesudah pembacaan. Uji mencakup nilai awal parameter layout berstatus `assumed` (termasuk 30 slot yang sama dengan `kemxtri_production::SLOTS_PER_SHEET`), penolakan persetujuan pada revisi yang belum `calibrated`, penolakan status `calibrated` tanpa bukti atau ukuran lengkap, penolakan penurunan status revisi yang sudah disetujui, revisi baru yang kembali `assumed` tanpa penawaran, benturan alias, material hilang, revisi dan cakupan cetak yang belum disahkan, perubahan payload atau generasi sumber, serta penerbitan draf menjadi versi 3 lewat facade lama. Setelah migrasi tercatat, `/api/organizer/prices` mengembalikan versi 3 dan `/api/organizer/quote` mengembalikan Rp1.650 per gelang atau Rp165.000 untuk 100 gelang. Impor ulang Organizer memakai `--wipe` dengan payload versi 2 identik. Proyeksi harga terbentuk kembali, checksum tiga tabel katalog tetap cocok, dan generasi sumber naik dari 0 ke 1 sehingga persetujuan generasi 0 berhenti berlaku. Alat impor melaporkan nol selisih. Sesudah impor, `catalog::load` mengembalikan versi 2 dengan nol penawaran, dan endpoint lama menghitung quote Rp190.000 untuk fixture versi tersebut. Penerimaan data bisnis masih menunggu rekonsiliasi harga yang diotorisasi. [Baseline F01-02](../business/TASKS.md#hasil-pembanding-f01-02) · [F01-03](../business/TASKS.md#f01-03) · [Uji katalog](../../services/core/modules/organizer/tests/f03_01_catalog.rs)

## Referensi Studio dan fixture

- PDF referensi digital terdiri dari halaman `Template.pdf`, delapan sampel kombinasi fitur/sisi penutup, serta artwork dan komponen QR/nomor. Pemeriksaan kotak trim menemukan **455 × 315 mm** pada lembar, **225 × 20 mm** pada artwork, **18 × 20 mm** pada panel QR, dan **20 × 5 mm** pada sumber nomor. Kotak QR pada PDF referensi memakai gambar penanda. Fixture di bawah menghasilkan simbol QR yang sebenarnya. [PDF referensi](../reference/) · [Asal aset mesin cetak](../../services/core/modules/engine/assets/README.md)
- Lembar Studio nominal menyediakan **2 kolom × 15 baris** dengan slot 225 × 20 mm. Kolom dimulai di x = 2,5 dan 227,5 mm. Baris dimulai di y = 7,565 mm dengan pitch 20 mm. Kolom yang diputar 180° mengikuti sisi penutup. Ini pembanding untuk format lembar lama. Untuk kain atau media gulungan, ukur lebar media, pitch, orientasi, zona jahit/penutup, margin tepi, dan jumlah unit per pengulangan pada proses yang dipilih. [Kapasitas stok lama](../../services/core/modules/production/src/lib.rs) · [Imposisi Studio](../../services/core/modules/merge/src/domain/imposition.rs)
- Preset digital memakai Geist Mono Bold 5 pt untuk teks UID dan 6 pt untuk nomor. Nilai preflight QR lama **0,5 mm per modul**. Pada simbol 21 modul selebar 16 mm, ukuran modul adalah 0,762 mm. Ruang putih panel lama di sisi kiri, kanan dan atas hanya 1 mm. Empat modul per sisi memerlukan sekitar 3,05 mm pada ukuran ini, sehingga tinggi total sekitar 22,10 mm melebihi tinggi slot lama. Uji ukuran yang lebih kecil dengan zona tenang penuh dan buktikan posisi caption sebelum mengusulkan revisi ber-QR. [Preset lama](../../services/core/modules/merge/src/domain/presets.rs) · [Preflight lama](../../services/core/modules/merge/src/domain/mod.rs) · [Panduan zona tenang DENSO WAVE](https://www.qrcode.com/en/howto/code.html/index.html)
- Studio saat ini menerima PNG, JPEG atau PDF satu halaman tanpa rotasi sampai **5 MiB**. Toleransi trim PDF ±0,01 mm menentukan penempatan digital `Exact`. Gambar raster menggunakan toleransi proporsi 1%. Verifikasi format input, resolusi, profil warna, bleed dan perbedaan `Fit`/`Fill` pada alur unggah dan RIP yang dipilih. [Aturan artwork lama](../../services/core/modules/artwork/src/domain/artwork.rs)

Jalankan dari akar repo memakai PowerShell. Generator membuat direktori baru dan berkas output lokal. Harness Docker memerlukan Docker, Node.js 26 dan satu job Cargo (`-j 1`).

```powershell
cargo build --locked -p kemxtri-core-api --bin kemxtri-core-api
./tests/contract/f03-01-catalog.ps1 target/debug/kemxtri-core-api.exe
cargo test --locked -p kemxtri-organizer --test f03_01_catalog
$out = Join-Path $env:TEMP ("kemxtri-f03-01-" + [guid]::NewGuid())
cargo run --locked --offline -p kemxtri-merge --example f03_01_print -- $out
Get-FileHash (Join-Path $out 'baseline-1.png')
```

Harness juga menjalankan dua uji `--ignored` di `f03_01_catalog.rs` melalui `KEMXTRI_F03_01_DATABASE_URL`. Uji ini hanya boleh diarahkan ke database sintetis sekali pakai yang sudah dimigrasikan Core hingga `catalog` v1 tanpa harga.

| Berkas | Data dan pemeriksaan |
| --- | --- |
| `baseline.pdf` dan `baseline-art.png` | 3 baris `F01-0001/0001` sampai `F01-0003/0003`, penutup kiri dan artwork RGB 900 × 80 piksel dari spesifikasi baseline. Bandingkan piksel PNG halaman hasil render pada ukuran 1.200 × 831. |
| `left.pdf`, `right.pdf` | 31 baris per sisi. Lembar pertama berisi 30 slot. Kombinasi diulang per empat baris dalam urutan tanpa fitur, nomor, QR, lalu keduanya. Baris 31 memakai keduanya pada slot pertama lembar kedua. QR memakai `CALL` atau `CALR` dan 10 digit, nomor memakai prefix yang sama dan 6 digit. Periksa urutan sesuai orientasi kolom. |
| `gauges.pdf` | Dua pita pengukuran di atas. Pita pertama memuat simbol 9, 10,5, 12 dan 14 mm dengan 21 modul dan zona tenang empat modul di tiap sisi. Semuanya memakai UID `TEST0000000032`. Pita kedua memuat teks 4, 5, 6 dan 7 pt. Ukuran ini adalah titik uji untuk mengukur ambang yang dapat diproduksi. |

Fixture PNG baseline sekitar 102 dpi pada ukuran penempatan lama. Untuk persetujuan format, tambahkan aset sintetis pada resolusi/format yang ditawarkan oleh operator, termasuk kontrol tepi berwarna berbeda, detail kecil dan kotak trim/bleed yang diketahui. Simpan contoh unggahan serta hasil PDF/RIP agar keduanya bisa dibandingkan. [Kode generator fixture](../../services/core/modules/merge/examples/f03_01_print.rs) · [Uji harga sintetis](../../services/core/modules/organizer/tests/f03_01_catalog.rs)

Pemeriksaan pada Windows dengan data sintetis lulus untuk dua versi terbit dan satu draf yang dikecualikan. Quote kontrol menghasilkan Rp1.650 per gelang dan Rp165.000 untuk 100 gelang. Generator menghasilkan enam halaman PDF berukuran nominal 455 × 315 mm. Pemeriksaan terpisah mencocokkan posisi artwork pada tiap slot, dan jsQR 1.4.0 membaca 37 dari 37 payload yang diharapkan dari raster PDF 300 dpi. Pemindaian jsQR dan pencocokan posisi itu adalah hasil manual satu kali pada 5 Desember 2026. Skripnya tidak ada di repo, sehingga tidak dapat diulang dari sini. Hitungan 37 sesuai generator.

Generator yang memakai artefak dependensi Studio menghasilkan PNG dengan SHA-256 baseline F01-02 `76dc628c009611aa77d210a409f4217efda542d944dfdeae3fed3097a36b9344`. Contoh Cargo mandiri menghasilkan keempat PDF yang identik byte demi byte dan piksel PNG yang identik. Pada basis F01-03, uji ulang menghasilkan empat checksum PDF yang sama dan SHA-256 PNG mandiri `fc9600abe8d4963c3b7bc9411dc0f6031113311ee5ddffda23430e45c6b59384`. [Baseline F01-02](../business/TASKS.md#hasil-pembanding-f01-02)

## Pengukuran dan bukti penerimaan

1. Produksi menentukan profil untuk setiap material yang akan ditawarkan. Catat printer/model, driver dan versi RIP, resolusi/cara cetak, tinta dan profil warna, stok/lot, dimensi media, mesin potong atau proses finishing, pengaturan media dan orientasi. Catat ID kandidat revisi, sisi penutup, kombinasi fitur, operator, tanggal, build, file masukan dan SHA-256 PDF. Sepakati target ukuran dan batas deviasi sebelum pengujian.
2. Bila media mendukung 455 × 315 mm, jalankan lembar kontrol pada *actual size* 100% dengan skala otomatis dimatikan. Untuk format lain siapkan lembar khusus media pada ukuran yang disepakati, lalu catat unit per lembar/pengulangan. Ukur lebar dan tinggi media serta area yang benar-benar tercetak, margin kiri/kanan/atas/bawah, trim, area aman, bleed tiap sisi dan posisi tab/penutup atau jahitan. Gunakan tanda registrasi dan alat ukur yang dicatat. Ulangi pengukuran di sudut dan tengah, pada awal dan akhir lintasan. Catat deviasi x/y maksimum setelah potong/finishing. Grid lama tanpa celah memotong artwork ke slot, sehingga bleed produksi memerlukan uji artwork kontrol pada imposisi kandidat.
3. Dengan stok dan perangkat yang dipilih, cetak uji pembanding QR dan font serta uji ulang pada revisi kandidat. Gunakan tiap kombinasi dan sisi yang akan ditawarkan, termasuk artwork gelap pada batas zona tenang dan payload maksimum. Pada hasil cetak dan sesudah finishing, ukur modul, zona tenang tiap sisi, ukuran ink, posisi dan keterbacaan teks serta kecocokan dengan batas deviasi. Catat perangkat/aplikasi pemindai dan kondisi pemindaian, jumlah percobaan dan jumlah decode yang persis sama dengan UID fixture di tiap posisi. Tetapkan minimum QR dalam mm per modul, ukuran simbol untuk payload maksimum, font minimum, penempatan dan warna yang lulus.
4. Unggah aset uji pada jalur yang akan dipakai untuk tiap format/cap yang ditawarkan. Catat preview, hasil validasi dan perbedaan pada RIP atau cetakan, termasuk clipping, bleed, profil warna, transparansi, dan minimum resolusi. Arsipkan contoh fisik bernomor, foto/scan bertanda skala, hasil ukur aktual, log decode dan penilaian lulus/gagal per revisi. Sertakan pengesahan Studio dan Produksi. Untuk sampel yang melewati alur batch, gunakan peran QC berizin yang berbeda dari operator cetak sesuai wawancara Q6. [SOP cetak](../runbooks/STANDARD-OPERATING-PROCEDURES.md#2-menyiapkan-dan-mencetak-pesanan-gelang) · [Format bukti UAT](../architecture/TEST-AND-UAT-PLAN.md#persiapan-dan-bukti-pelaksanaan)

Lampiran bukti per revisi memuat satu baris untuk setiap kombinasi fitur/sisi dan profil yang diuji.

| Revisi, varian, profil, kombinasi/sisi | Sampel fisik, foto berskala, hash fixture | Media, trim, area aman/bleed, deviasi | Font, QR, pemindai dan hasil decode | Unggahan, hasil, peninjau dan tanggal |
| --- | --- | --- | --- | --- |
| Diisi Studio dan Produksi | ID bukti | Ukuran target, aktual, batas deviasi dalam mm | Font/pt, modul dan zona tenang dalam mm, hasil pemindaian | Versi, format, batas, hasil lulus/gagal |

Pemeriksaan referensi menghasilkan PDF desain/acuan digital dan catatan F01-02. Uji printer, scanner, serta aset dan material operasional ditunda sesuai keputusan pengguna. Sampel fisik dan pengesahan Produk tetap menjadi syarat penerimaan.

## Sisa untuk G-UJI

Butir berikut dipindahkan ke [G-UJI](../business/TASKS.md#g-uji) atas keputusan pengguna 6 Desember 2026 dan **tidak diklaim lulus**. Koordinator menggabungkan daftar ini ke gerbang. Tidak ada pembelian atau pemesanan material tanpa arahan eksplisit pengguna.

| # | Butir | Kriteria lulus (persis) | Cara membuktikan nanti |
| --- | --- | --- | --- |
| U1 | Sampel fisik O-06 per varian | Setiap dari enam varian dan setiap kombinasi (tanpa fitur, nomor, QR, QR + nomor) × sisi penutup yang akan ditawarkan memiliki sampel bernomor yang dicetak dari fixture `left.pdf` dan `right.pdf` pada printer produksi | Foto berskala dan ID bukti pada tabel lampiran di atas |
| U2 | Area cetak, bleed, toleransi | Ukuran aktual area cetak, margin, trim, area aman dan bleed tiap sisi tercatat, dengan deviasi x/y maksimum setelah finishing di dalam batas yang disepakati Studio dan Produksi sebelum pengujian | Hasil ukur dengan alat dan tanda registrasi tercatat. Nilai masuk kolom parameter revisi |
| U3 | Font dan QR minimum | Font minimum dan modul QR minimum (mm) ditetapkan dari `gauges.pdf` pada material nyata. Pindai dengan perangkat tercatat: seluruh payload maksimum terbaca persis sama dengan UID fixture pada tiap posisi, termasuk artwork gelap pada batas zona tenang | Log pemindaian (perangkat, kondisi, jumlah percobaan dan decode) per posisi. Keputusan tentang panel QR 16 mm yang membutuhkan sekitar 22,10 mm dengan zona tenang |
| U4 | Format unggah | Tiap format dan batas ukuran yang ditawarkan diuji pada jalur unggah dan RIP yang dipakai, dengan hasil preview, clipping, profil warna, transparansi dan resolusi minimum | Aset uji sintetis, hasil validasi dan perbandingan cetak per revisi |
| U5 | Kalibrasi kain | Geometri media Polyester/Satin/Tissue (lebar, pitch, orientasi, zona jahit, unit per pengulangan) ditetapkan Produksi dan diukur. Nilai kosong (NULL) di katalog terisi | Dokumen proses kain dan hasil ukur. Katalog berubah dari `assumed` ke `calibrated` dengan `evidence_ref` |
| U6 | Pengesahan Produk | Produk mengesahkan alias harga, tarif per tier, kuantitas minimum dan ketersediaan tiap varian. Harga disetujui per payload dan generasi sumber yang tercatat. Persetujuan QC memakai peran berbeda dari operator cetak (wawancara Q6) | Catatan keputusan Produk dan baris `print_template_approvals` dengan referensi bukti |

Setiap baris persetujuan wajib mengacu `evidence_ref` yang menunjuk bukti U1–U5. Sebelum itu, `catalog::load` tidak menampilkan penawaran apa pun dan seluruh parameter di UI atau dokumen wajib diberi label belum disahkan.

Catatan dari review independen (tidak memblokir, perlu ditangani sebelum G-UJI): (1) skema belum mencegah revisi kertas diberi status `calibrated` hanya dengan mengisi `evidence_ref`, karena nilai awalnya sudah terisi. Perubahan status wajib melalui proses U2–U5 dan jalur tulis yang akan dibuat. (2) Revisi `calibrated` dan baris persetujuan belum dibekukan, dan tabel katalog belum punya kolom pengubah/waktu. Tambahkan audit dan pembekuan saat jalur tulis untuk pengesahan Produk dibuat. (3) `qr_min_module_mm`, `font_min_pt` dan `trim_tolerance_mm` belum diikat tes ke konstanta Studio. Hanya `slots_per_sheet` yang diikat. (4) Image `postgres:17` tidak dipin. Uji memakai 17.12 pada 6 Desember 2026. (5) Migrasi `catalog` v1 diubah di tempat sebelum dirilis, sehingga database dev yang menerapkan versi WIP harus dibuang.
