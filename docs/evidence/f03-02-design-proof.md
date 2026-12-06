# F03-02 · Pratinjau desain dan persetujuan per item

Tahap independen memakai basis `a4ed0c184d5f4029ad818efce51571356db0e7a8` pada `impl/f03-02`. Fixture mewakili satu item Art Paper dengan 31 gelang, trim 225 × 20 mm, nomor 6 pt dan QR 12 mm. Artwork PNG sintetis memakai bidang gelap agar zona tenang putih terlihat pada hasil raster. Ambang modul 0,5 mm dan empat modul per sisi mengikuti pembanding digital F03-01. [F03-02](../business/TASKS.md#f03-02) · [FR-04](../business/PRD.md#fr-04) · [UAT-023](../architecture/TEST-AND-UAT-PLAN.md#uat-023)

| Bagian | Pemetaan ke perilaku yang diuji |
| --- | --- |
| Canvas dan merge | Posisi dari sudut kiri atas dalam mm, ukuran huruf dalam pt, dan pilihan warna dipetakan ke elemen teks dan QR pada mesin Studio. Mesin menghasilkan PDF sampel dan raster PNG dari PDF yang sama. |
| Artwork | Revisi merujuk ID objek privat, SHA-256, dan penempatan Exact, Fit, atau Fill. Aturan Studio dipakai kembali, termasuk pemilihan Exact bila artwork masih dalam toleransi. PNG, JPEG, dan PDF satu halaman tunduk pada batas 5 MiB. |
| Katalog | Revisi template menyatakan dimensi, zona aman, zona masing-masing fitur, kombinasi fitur, serta batas font dan QR. Kontras QR dihitung dari tinta dan panel yang dikonversi dengan profil ICC Japan Color 2001 Coated. Jalur ini memakai slot lama 225 × 20 mm tanpa bleed. Dimensi atau bleed di luar kemampuan renderer ditolak. |
| Penomoran | Prefix dinormalkan ke kapital ASCII sebelum render. Pemeriksaan mencakup jumlah item, lebar digit, batas nomor akhir, batas tinta di setiap posisi digit sepanjang rentang, dan batas ruang nominal QR. QR pada PDF sampel memakai digit nol. Reservasi dan alokasi UID menjadi tanggung jawab F03-03. |
| Persetujuan | Checkout mengambil ikatan pratinjau yang disetujui untuk item yang sama, termasuk hash desain, template, aset, PNG dan PDF. Studio memeriksa persetujuan Organizer dan keputusan teknis Studio pada ikatan yang sama. Keputusan mencatat aktor dan waktu. |

## Menyambungkan aplikasi

1. Core menurunkan hak akses dari sesi dan izin item, termasuk organizer dan Activity, sebelum mengambil desain, keputusan atau objek privat. Endpoint unggah membatasi ukuran sebelum membaca seluruh file dan menghitung hash dari byte asli. Batas template berasal dari revisi katalog yang dipilih. Uji akses lintas scope mencakup unggah, pratinjau, keputusan, dan pengambilan PDF.
2. Simpan revisi desain dan template secara immutable bersama hash serta objek PNG/PDF. Core dengan izin persiapan memakai `artifacts_for_storage` begitu render selesai. Organizer menampilkan PNG yang persis sama dengan yang diikat oleh persetujuan. Peninjau teknis dengan izin item membuka PDF sampel melalui `review_sample_pdf` sebelum mencatat keputusan. Checkout mengunci kandidat aktif saat menyalin binding dan persetujuan ke snapshot item. Produksi memilih revisi yang diizinkan dalam transaksi yang sama dengan pemeriksaan keputusan. Buat revisi baru untuk perubahan yang terlihat di cetak dan simpan keputusan terdahulu untuk riwayat.
3. Setelah checkout, ubah revisi katalog lalu buka item lama di Studio. Cek hash PDF, ukuran, aset dan koordinat sesuai pratinjau Organizer. Geser QR pada revisi baru dan verifikasi bahwa preview lama gagal saat menyetujui revisi baru serta Studio baru bisa memakai revisi baru setelah kedua keputusan tercatat. Produksi memakai baris resmi dari manifest. F03-02 tetap terbuka sampai UAT-023 dijalankan melalui aplikasi.

## Perintah uji terarah

```powershell
cargo test --locked --offline -j 1 -p kemxtri-merge --test f03_02_design -- --nocapture
```

Penguji Codex pada 5 Desember 2026 memakai Windows 10.0.26300, Rust/Cargo 1.100.0, dan Python 3.15.2. Untuk memakai ulang cache F03-01 tanpa memulai build workspace, penguji mengompilasi sumber `kemxtri-artwork` dan `kemxtri-merge` sebagai rlib lokal dengan `rustc --edition=2024 -Dwarnings -Funsafe-code`, menautkan dependensi artefak F03-01, lalu mengompilasi `crates/modules/merge/tests/f03_02_design.rs` dengan `rustc --test` dan menjalankannya dengan `--nocapture`. Cargo metadata terkunci untuk target Windows, pemeriksaan rustfmt, dan `git diff --check` lulus.

Sembilan tes pustaka lulus setelah perbaikan review. Penyimpanan dan pemulihan PNG/PDF berhasil sebelum persetujuan, termasuk akses PDF untuk peninjau. Kotak yang hanya memuat tinta `111111` menolak rentang hingga `111112`. Abu-abu RGB `[115, 115, 115]` gagal mencapai kontras cetak 4,5:1. PNG 451 × 40 dalam toleransi ukuran menghasilkan PDF dan binding yang sama untuk Exact, Fit, dan Fill. PDF sampel Studio berukuran 225 × 20 mm, satu halaman, dengan raster 1.200 × 107 px identik dengan PNG Organizer. Tes memeriksa piksel pada artwork gelap, zona tenang putih, dan modul QR.

| Objek | SHA-256 |
| --- | --- |
| Artwork sintetis | `c47eb81d89b6132bb9e4c82ed4c231681e23e0852692141a5592da58dfc28340` |
| Pratinjau PNG | `a4ce0e5421df8b4ffb8fad9dfc0028fe35f081bfe7e532f57eeb239ae2ea874b` |
| PDF sampel | `b75a7ce647d7ac98cf608881ae3d84e3547e8ed3f51ee4c209d4528e3bdbf3ed` |

## Editor digital di Organizer

Basis editor adalah `df00aae1285568eadda2324f340a0699bb027966`. Route pengembangan `/design-preview` memakai komponen formulir dan lokalisasi Organizer. Atur jumlah, artwork dan penempatannya, serta posisi, ukuran, warna, prefix dan digit tiap fitur. Perubahan input menghapus pratinjau lama. PNG dibuat oleh mesin Studio melalui adapter fixture lokal. Input dan output diproses di memori. Jalur ini khusus fixture, menerima artwork sintetis, dan hanya dapat dibuka di mode pengembangan. Empat kombinasi fitur tersedia untuk uji digital, dengan status produksi masih menunggu bukti F03-01. Endpoint produksi dan SDK terbit mengikuti integrasi katalog.

Untuk reproduksi dengan cache yang tersedia, kompilasi contoh renderer Rust lalu jalankan dua proses lokal dari akar repositori.

```powershell
cargo build --locked --offline -j 1 -p kemxtri-merge --example f03_02_preview
node tests/contract/f03-02-preview.mjs (Resolve-Path target/debug/examples/f03_02_preview.exe).Path
```

```powershell
$env:KEMXTRI_DEV_SERVER = 'http://127.0.0.1:3082'
pnpm --filter organizer dev
```

Buka `http://localhost:3001/design-preview`. Gunakan PNG sintetis berasio 225:20 atau pilih penempatan yang sesuai. Buat pratinjau, geser QR 1 mm, lalu buat ulang. Coba ukuran QR 10 mm untuk memeriksa pesan validasi. Rute fixture hanya mengembalikan PNG atau kode validasi dan menolak POST dari origin lain.

### Hasil pemeriksaan editor

Codex menguji pada 5 Desember 2026 di Windows 10.0.26300 dengan Rust 1.100.0, Node 26.13.1, pnpm 11.25.0, Vite 8.3.8, dan Chromium headless build 1255. Renderer contoh dan sembilan uji pustaka dikompilasi melalui `rustc` dengan dependensi cache F03-01. Seluruh uji pustaka lulus dan ketiga hash di atas tetap sama pada basis baru. Tidak ada build workspace atau container.

Uji HTTP melalui proxy Vite memakai `node tests/contract/f03-02-preview.mjs <renderer>`. Empat kombinasi fitur serta satu pergeseran QR menghasilkan lima PNG unik berukuran 1.200 × 107 px dengan `Cache-Control: no-store`. Enam kasus invalid mengembalikan 422 (rentang nomor, ukuran modul, zona tenang, kontras, prefix, dan file artwork). POST dari origin lain mengembalikan 403.

Chromium headless membuka route Organizer pada 1.200 × 900 dan 390 × 844. Unggahan PNG sintetis berhasil. Mengubah QR mengosongkan pratinjau lama, ukuran 10 mm menampilkan pesan validasi berbahasa Indonesia, dan keluaran setelah menggeser QR 1 mm identik dengan respons HTTP untuk konfigurasi yang sama. Tombol pratinjau terlihat pada kedua viewport dan tidak ada overflow horizontal pada lebar 390 px. Asersi browser tidak menemukan exception JavaScript. Typecheck, ESLint target, pemeriksaan desain, rustfmt dan whitespace lulus.

| PNG dari editor | SHA-256 |
| --- | --- |
| Artwork sintetis dengan nomor dan QR | `2b1139278722dce4bffebd13a04a954615bd7b7af0433bdfd55e5beb35383373` |
| Desain yang sama setelah QR digeser 1 mm | `99eebc162eeeb46c07dce571d74a2d7bbb4fe49e177a9e8a303585116addd1f0` |

Pemeriksaan ini memakai server fixture lokal. Penerimaan aplikasi dengan katalog resmi, storage privat Core, SDK, checkout, dan Studio menunggu F03-01 serta bukti yang diminta backlog. O-06 ditunda.
