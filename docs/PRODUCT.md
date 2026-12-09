# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

Tauri desktop shell (Windows x64, WebView2); the design language is web
technology shipped in a native window.

## Users

Tim internal KEMXTRI yang memproduksi gelang untuk acara sendiri.
Penggunaan terjadi di satu PC Windows di lingkungan produksi cetak:
operator mengimpor artwork dan data, menyusun layout, lalu
menghasilkan PDF siap cetak.

## Product Purpose

Memproduksi gelang end-to-end secara offline: impor artwork dan data
(QR, nomor urut, UID), penempatan elemen pada sheet, generate PDF
siap cetak beserta file data pendamping, dan cetak ulang yang
identik. Keberhasilan berarti gelang tercetak benar tanpa kode
yang terbit dua kali, melalui alur lokal yang cepat dan dapat
diulang di PC yang sama.

## Positioning

Studio adalah satu-satunya alat produksi gelang yang seluruh
rantainya berjalan offline di satu PC, tanpa sign-in, server, atau
akun. Registri Kode lokal menjamin setiap UID hanya diterbitkan
sekali di PC ini — klaim yang tidak bisa dibuat alat berbasis
server/cloud dengan cara yang sama.

## Operating Context

- Satu instalasi per PC (single-instance lock per folder data),
  dioperasikan satu pengguna pada satu waktu.
- Semua data lokal di `%APPDATA%\KEMXTRI Studio`: database SQLite,
  file artwork, log, dan backup harian (zip).
- Mobilitas data hanya lewat file proyek `.kemxtri`
  (export/import) dan file backup.
- Pengecekan update berjalan otomatis sekali saat aplikasi dibuka;
  tombolnya hanya tampil di header bila ada rilis yang lebih baru.

## Capabilities and Constraints

- Stack: Tauri 2, frontend React/TypeScript, backend Rust berupa
  module crates, SQLite via rusqlite. Rilis berupa installer
  NSIS Windows x64 (per pengguna saat ini, unsigned).
- **Fully offline, data lokal saja.** Tidak ada sign-in, server,
  atau akun. Seluruh produksi inti tidak bergantung jaringan.
- **Desktop Windows saja** adalah target rilis saat ini.
- **Dwibahasa penuh EN/ID**: seluruh UI, format angka/tanggal,
  dan pesan backend tersedia dalam kedua bahasa dengan paritas
  kunci yang diperiksa TypeScript.
- Registri Kode lokal: UID yang diterbitkan dicatat, kode yang
  bentrok antar-wristband menahan Generate sampai diganti.
- Installer tidak ditandatangani secara Authenticode; verifikasi
  rilis memakai file digest SHA-256 (keputusan yang diterima, lihat
  README). Peringatan SmartScreen masih mungkin muncul. Mekanisme
  update saat ini manual lewat GitHub Release checker.
- Kepercayaan folder bersifat per-pengguna: folder data dan folder
  kerja operator lokal. Checklist pemeriksaannya ada di
  docs/DEPLOYMENT.md.

## Brand Commitments

- Nama produk: KEMXTRI Studio; logo mark/wordmark Kemxtri.
- Sistem desain yang sudah berjalan: shadcn/ui gaya Nova/Zinc/Lime,
  font Geist dan Bricolage Grotesque, ikon Tabler.
- Copy UI berbahasa Inggris secara default, dengan padanan
  Indonesia penuh untuk setiap kunci.

## Evidence on Hand

- PDF referensi layout sheet yang dulu menjadi sumber pengukuran
  layout cetak sudah dihapus dari repo; aset turunannya (sheet
  frame, profil ICC) ter-bundle di `crates/engine/assets/` dengan
  checksum di README-nya.
- Data produksi nyata tersimpan lokal di SQLite pengguna
  (proyek, wristband, export runs, registry kode); tidak ada
  data pengguna yang terpusat di repo.
- Artefak rilis: GitHub Release v0.1.0 berisi installer NSIS.
- Absensi yang tidak boleh difabrikasi: tidak ada testimoni
  pelanggan, angka benchmark, atau daftar pengguna eksternal —
  produk ini alat internal tim.

## Product Principles

1. Offline adalah fitur, bukan mode kompromi: tidak ada fungsi
   inti yang bergantung pada jaringan, akun, atau server.
2. Satu PC adalah sumber kebenaran: data hidup di SQLite lokal;
   backup dan file `.kemxtri` adalah satu-satunya mobilitasnya.
3. Kode tidak pernah terbit dua kali: registry lokal dan
   penjaga clash berjalan sebelum Generate, bukan sesudahnya.
4. Hasil cetak harus dapat diulang identik: Generate mengunci
   kode dan reprint memakai lock yang sama.
5. Dwibahasa itu setara: EN dan ID mencakup seluruh permukaan
   termasuk pesan sistem, bukan terjemahan sebagian.
