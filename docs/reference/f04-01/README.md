# F04-01 · Persiapan batch dan manifest Core

[Backlog](../../business/TASKS.md#f04-01) · [FR-06](../../business/PRD.md#fr-06) · [FR-07](../../business/PRD.md#fr-07) · [Penomoran per item](../../architecture/TEST-AND-UAT-PLAN.md#penomoran-gelang-per-item) · [Model produksi](../../database/ERD.md#pesanan-gelang-desain-dan-produksi)

## Kontrak sementara dengan F04-02

Worker menerima snapshot pesanan yang telah dikonfirmasi. Snapshot memuat status order dan item, ID item, kuantitas, pembagian batch dengan ID stabil, serta konfigurasi nomor dan QR dari order. Untuk QR yang aktif, Core harus memberikan satu kode lengkap yang sudah dipilih dari kapasitas item untuk setiap posisi unit. Unit memakai identitas internal berdasarkan item dan posisi dalam rencana. Persistensi Core akan menyimpan UUID unit dan menjamin keunikan posisi per item untuk pemrosesan pertama. Nomor cetak mengikuti posisi tersebut, termasuk saat melewati batas batch.

Manifest sementara memakai `exportVersion = 1` untuk format, disertai `batchId`, `orderItemId`, `designRevision`, `templateVersion`, `artworkSha256`, `features.sequenceNumber`, `features.qr`, `quantity`, dan `csvSha256`. Metadata persetujuan berasal dari revisi artwork, desain, dan template milik item yang lolos pemeriksaan teknis. CSV memakai UTF-8 tanpa BOM, LF termasuk pada baris terakhir, dan kolom `row,sequence_number,qr_uid`. Nomor baris dimulai dari 1 pada setiap batch. Kolom fitur yang dinonaktifkan kosong. Checksum SHA-256 memakai byte CSV persis.

## Bukti sintetis

| Bukti | Hasil aktual |
| --- | --- |
| Build uji `f04-01-synthetic 0.1.0`, profil Cargo `test`, Windows NT `10.0.26300.0` x86_64 MSVC, Rust dan Cargo `1.100.0`, basis `a4ed0c184d5f4029ad818efce51571356db0e7a8`. Penguji Codex F04-01, 5 Desember 2026 WIB. | 10 uji lulus, 0 gagal. Satu uji membandingkan lima manifest dan CSV F04-02 pada empat kombinasi fitur. Tiga uji regresi gagal sebelum perbaikan temuan review dan lulus setelahnya. |
| Rekonsiliasi dan benturan | Teks, kapitalisasi dan kaitan project/wristband pada rekaman sintetis dipertahankan. Identitas kosong, bukti cetak yang belum terdaftar, dan perbedaan pemilik menghentikan rekonsiliasi fixture. Fixture mengisi `LegacyStatus::Registered` secara langsung. Pemetaan nilai Hub `active` ke status pendaftaran Studio akan diuji saat integrasi. Kode pensiun dan dua format yang bertemu pada kode lengkap yang sama mencegah penerbitan ganda. |
| Nomor cetak dan data order | Dua batch 600/400 menghasilkan rentang `VIP000001`–`VIP000600` dan `VIP000601`–`VIP001000`. Item lain dapat memakai nomor cetak yang sama. Lebar, overflow, jumlah, fitur dan kelengkapan alokasi QR diperiksa. |
| Pengulangan dan abort | Simulasi kegagalan setelah batch pertama membuat penyimpanan uji tetap kosong. Retry menghasilkan dua pekerjaan, dua unit dan satu credential belum aktif. Replay berulang mempertahankan hasil awal. Item batal dilewati dan status `Confirmed` dengan semua item batal ditolak sebelum menandai pemrosesan selesai. Duplikasi posisi unit dalam item membuat seluruh transaksi fixture gagal, termasuk untuk unit tanpa QR. Replay Studio ditolak untuk tautan order resmi dan untuk kode milik Core yang dicabut. |
| Checksum bukti sintetis | CSV batch pertama yang berisi nomor dan QR menghasilkan SHA-256 `6b29f3c37ac0b6eb4c9f658ea0942bbf3fabd96dfb7b1b29c1bc259b200cbfa4`. Kelima dokumen cocok dengan metadata JSON dan byte CSV pembanding Studio. |

Jalankan dari root repositori. Salin sumber dan harness ke direktori sementara agar Cargo mengompilasi paket fixture secara terpisah dari workspace.

```powershell
$f0401Run = New-Item -ItemType Directory -Path (Join-Path ([IO.Path]::GetTempPath()) ("kemxtri-f04-01-" + [guid]::NewGuid()))
$f0401Tests = New-Item -ItemType Directory -Path (Join-Path $f0401Run.FullName "tests")
Copy-Item -LiteralPath services/core/worker/src -Destination $f0401Run.FullName -Recurse
Copy-Item -LiteralPath services/core/worker/tests/f04-01 -Destination $f0401Tests.FullName -Recurse
$f0401Manifest = Join-Path $f0401Run.FullName "tests/f04-01/Cargo.toml"
cargo test --offline --manifest-path $f0401Manifest
cargo clippy --locked --offline --manifest-path $f0401Manifest --tests -- -D warnings
```

Untuk menyertakan uji lintas fixture, arahkan variabel berikut ke fixture sintetis thread F04-02.

```powershell
$env:F0402_FIXTURES = (Resolve-Path -LiteralPath "../impl-f04-02-0fe1f8911d3f6357/apps/native/studio/tests/f04-02").Path
cargo test --locked --offline --manifest-path $f0401Manifest -- --include-ignored
```

## Verifikasi saat prasyarat terintegrasi

1. Setelah F03-03, cocokkan snapshot registri global dengan jejak proyek, antrean, dan bukti cetak tersamar dari operasi. Arsip yang belum cocok harus direkonsiliasi sebelum ruang kode terdampak digunakan. Sesuaikan pembentukan nomor dengan helper F03-03 dan konsumsi kapasitas secara atomik. Gunakan satu registry untuk keputusan kepemilikan kode lengkap dan pertahankan semantik status lama.
2. Setelah F03-07 dan F03-08, baca ulang order dan item dengan kendali konkurensi yang dipakai pembatalan. Dalam transaksi yang sama, simpan batch/pekerjaan, unit, kepemilikan kode, credential belum aktif, dan penanda idempotensi. Uji kedua urutan pembatalan dan penerbitan, konflik global lintas transaksi, abort setelah tiap tahap penulisan, dan replay event dengan ID pengiriman berbeda. Uji bahwa ekspor ulang membaca unit persisten dan UID yang dicabut tetap terikat pada unit semula.
3. Alihkan akses Studio untuk order resmi ke manifest melalui F04-02. Uji penahanan klien lama, replay antrean lama, dan akses setelah pembatalan dari build yang sama. Uji migrasi salinan data lama tersamar dan verifikasi aktivasi F04-07, termasuk aktivasi batch tanpa credential pindai. Catat build dan hasil lapangan untuk O-07.

Fixture menggunakan penyimpanan memori dan kode sintetis. Bukti atomik PostgreSQL, cutover, serta rekonsiliasi perangkat dan arsip operasional masih tertunda.
