# F04-02 · Manifest produksi Studio

## Jalur Studio saat ini

1. Perintah IPC `generate_plan`, `generate`, dan `sheet_preview` menerima ID gelang lokal. Dataset lokal menyediakan kolom dan baris. Create Data dan impor menggunakan `ServerRegistry` saat memproses masukan. Append mencatat kode secara lokal untuk check-in berikutnya. IPC `export_data_csv` juga membaca dataset lokal secara langsung. [Perintah Generate](../../src-tauri/src/commands/generate.rs) · [Dataset](../../src-tauri/src/workflows/dataset.rs) · [Perintah Dataset](../../src-tauri/src/commands/dataset.rs)
2. Generate memilih semua baris, tambahan, atau lembar cetak ulang. Jalur lama mensyaratkan minimal satu elemen merge. Canvas memeriksa data dan layout. `build_pdf` memetakan kolom ke elemen merge, lalu memakai artwork, imposition, dan `SheetWriter` untuk membuat PDF. Ekspor biasa mengambil CSV atau XLSX dari dataset lokal. [Generate](../../src-tauri/src/workflows/generate.rs) · [Canvas](../../src-tauri/src/workflows/canvas.rs)
3. Generate mengambil stok online atau memakai reservasi offline, menulis berkas sementara, mencatat ekspor, lalu menerbitkan PDF dan data. Langkah ini mengunci dataset pada ekspor biasa. Adanya berkas digital belum membuktikan bahwa operator mulai mencetak secara fisik. [Generate](../../src-tauri/src/workflows/generate.rs)
4. Impor `.kemxtri` memeriksa identitas proyek, skema, dan batas ukuran `project.db`, menjalankan migrasi lokal, lalu menyalin baris proyek. Pemulihan aset saat ini menerima nama berkunci hash dan membatasi ukuran. Nama tersebut belum dicocokkan dengan SHA-256 isi aset pada jalur pemulihan. [Berkas proyek](../../src-tauri/src/workflows/project_file.rs) · [Pemulihan aset](../../src-tauri/src/workflows/backup.rs)

## Pemisahan mode saat integrasi

| | Proyek lama | Batch resmi Core |
| --- | --- | --- |
| Pemilihan | ID proyek/gelang lokal tanpa tautan produksi resmi | Batch dan item resmi yang diotorisasi Core. Gunakan jalur resmi saat tautan ada, termasuk setelah sinkronisasi atau buka ulang. |
| Data dan layout | Dataset, artwork, template, dan layout lokal seperti sekarang | Baris baca-saja dari unit manifest dan aset privat dari revisi serta template yang disetujui. Cocokkan identitas, versi, fitur, jumlah, urutan, dan hash sebelum membentuk input merge. Untuk batch `plain`, izinkan layout tanpa elemen merge setelah artwork yang disetujui dan pemeriksaan praproduksi memenuhi syarat. |
| Generate dan ekspor ulang | Pertahankan IPC dan perilaku proyek, termasuk Reprint | Gunakan preflight, merge, dan mesin PDF yang sama. Ekspor ulang digital mengambil snapshot batch/revisi yang sama tanpa mutasi stok atau status produksi. Arahkan `export_data_csv` ke snapshot resmi atau tolak perintah itu untuk batch resmi. Tahan Create Data, impor, append, perubahan dataset, dan Reprint lokal untuk batch resmi. Otorisasi Reprint QC ditangani F04-03. |
| Kegagalan dan mulai cetak | Ikuti reservasi serta antrean Studio yang berlaku | Jika akses, approval, checksum, atau manifest gagal, blokir jalur resmi sebelum menghasilkan PDF. Core menahan klien/antrean lama untuk batch resmi bersama F04-01. Catat mulai cetak fisik dengan transisi Core `IN_PRODUCTION` yang berhasil setelah preflight. |

Periksa `project.db` dan SHA-256 isi aset yang direferensikan sebelum menerbitkan isi impor ke proyek aktif. Pertahankan pembukaan berkas lama yang sah dan migrasi skema lama. Uji aset arsip dan aset cache yang sudah ada untuk mendeteksi isi berubah dengan nama hash yang sama.

## Fixture digital sintetis

[`batches.json`](batches.json) berisi lima snapshot, termasuk dua batch berurutan untuk satu item dan seluruh kombinasi fitur nomor/QR. Kolom yang fiturnya nonaktif tetap ada dengan nilai kosong. CSV pembanding menyimpan byte UTF-8 dengan LF dan tanpa BOM. `artwork.png` adalah PNG RGB sintetis 900 × 80 piksel dengan 60 kolom pertama berwarna `#5F8292` dan sisanya `#D8E2EA`. Versi dan nama field manifest adalah bentuk sementara untuk fixture. Lengkapi dengan kontrak F04-01 dan F03-02 setelah keduanya masuk `master`.

Jalankan dari root repositori.

```powershell
node --test apps/native/studio/tests/manifest-fixture.test.mjs
```

| Bukti 5 Desember 2026 | Hasil aktual |
| --- | --- |
| Basis `a4ed0c184d5f4029ad818efce51571356db0e7a8`, Windows NT 10.0.26300.0, Node 26.13.1, penguji agen pelaksana F04-02 | 14/14 uji fixture lulus. Regresi konfigurasi fitur direproduksi sebelum perbaikan. Tahap ini menjalankan Node tanpa build aplikasi. |
| Ekspor dua kali per snapshot | Manifest dan byte CSV identik dengan pembanding. Batch kedua melanjutkan nomor item yang sama. Semua kombinasi fitur mempertahankan jumlah dan nol di depan. |
| Bukti tersamar | SHA-256 artwork `c8ac8a00768935077368d8e75bfa4eaadf9c41ff7961e187ad31fb807b50ec9d`. SHA-256 CSV setiap kasus tercatat dalam `batches.json`. Uji menolak mutasi metadata, data, hash, karakter formula, konfigurasi fitur aktif yang tidak sah, prefix non-string, dan baris yang bentuknya keliru. |

## Verifikasi setelah integrasi

| Skenario | Bukti yang diperlukan |
| --- | --- |
| Satu build Studio dengan proyek lama dan batch resmi | Bentuk proyek `Baseline F01` dari data sintetis di backlog. Ekspor/impor `.kemxtri` pada database Studio kosong. Bandingkan ID, pasangan nomor/QR, riwayat, dan hasil Reprint. Ulangi dengan salinan sintetis yang `project.db`-nya rusak atau byte asetnya berubah. Verifikasi penolakan dan proyek aktif tetap utuh. |
| Ekspor digital resmi dua kali | Jalankan perintah Studio pada dua batch dari revisi yang disetujui. Cocokkan manifest dan CSV dengan unit sumber dan fixture. Render PDF pada pengaturan yang sama, bandingkan per halaman, lalu cocokkan posisi, nomor dan nilai QR setiap unit dengan pratinjau. Uji juga batas lembar 30/31 dan batch lintas lembar. Catat versi aplikasi, toolchain, perintah, lingkungan, penguji, hasil, dan hash bukti sintetis. |
| Efek samping ekspor digital | Periksa keadaan sebelum dan sesudah setiap ekspor, termasuk percobaan ulang. Saldo dan reservasi stok, antrean pemakaian stok, riwayat run cetak, dan status produksi harus tetap sama. Transisi `IN_PRODUCTION` hanya dicatat pada tindakan mulai cetak fisik. |
| Batch `plain` dan ekspor CSV langsung | Gunakan layout yang disetujui dengan artwork dan nol elemen merge. PDF harus berisi artwork pada setiap slot terisi, dan CSV tetap memiliki satu baris per unit dengan kolom nomor serta QR kosong. Panggil `export_data_csv` langsung untuk batch resmi dengan dataset lokal yang berbeda. Perintah harus memakai baris snapshot resmi atau menolak akses ke jalur legacy. |
| Akses dan isolasi | Coba akun tanpa izin, aset privat berubah, versi manifest tidak dikenal, serta batch resmi yang terputus dari Core. Periksa bahwa Studio menahan ekspor, perubahan dataset dan perintah cetak ulang lokal, serta tetap bisa membuka proyek lama yang sah. |
| Retensi | Buat ekspor pada hari 0, unduh ulang hari 6, dan majukan jam uji hingga tepat hari 7. Periksa file yang bisa dibuat ulang sudah dihapus dan tautan lama berhenti melayani. Buat ekspor baru dari revisi/unit yang sama dengan nomor, UID, dan urutan tetap. |
| O-06 dan mulai cetak fisik | Dengan penguji, printer, material dan scanner yang disetujui, periksa bleed, safe area, font, resolusi, warna dan keterbacaan QR. Verifikasi transisi `IN_PRODUCTION` sebelum cetak dan cek catatan batch, operator serta waktu. Simpan bukti tersamar dengan profil printer/material dan hasil aktual. |

[F04-02](../../../../../docs/business/TASKS.md#f04-02) · [Pembanding Baseline F01](../../../../../docs/business/TASKS.md#hasil-pembanding-f01-02) · [FR-04](../../../../../docs/business/PRD.md#fr-04) · [FR-07](../../../../../docs/business/PRD.md#fr-07) · [Paket produksi](../../../../../KEMXTRI.md#125-production-package-and-csv) · [SOP cetak](../../../../../docs/runbooks/STANDARD-OPERATING-PROCEDURES.md#2-menyiapkan-dan-mencetak-pesanan-gelang) · [Retensi](../../../../../docs/security/SECURITY-AND-PRIVACY.md#masa-simpan-data-operasional-pilot)
