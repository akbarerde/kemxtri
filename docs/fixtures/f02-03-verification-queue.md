# Uji antrean verifikasi F02-03

Gunakan dua pengajuan, dua pemilik, dan dua pemeriksa dari fixture. Siapkan akun ERP biasa tanpa izin verifikasi. Isi semua `requiredFields` di kedua draf dengan nilai sintetis yang memenuhi validasi F02-02 dan lengkapi persetujuan akses. Gunakan alamat `recipient` sebagai email akun terverifikasi dan arahkan ke penampung email uji. Siapkan berkas privat untuk setiap alias dalam `documents`. Bukti rekening Personal atas nama pemohon. Bukti rekening Organization atas nama perusahaan. Gunakan dokumen NIB yang lengkap tetapi isinya berbeda dari isian Organization untuk menguji keputusan penolakan. [Fixture antrean](f02-03-verification-queue.json) · [Kelengkapan FR-02](../business/PRD.md#fr-02)

1. Mulai dari data bersih untuk setiap varian kalender. Muat libur nasional dan cuti bersama sebagai tanggal lokal WIB. Tanggal libur dalam fixture disimulasikan. Jam layanan mencakup 09.00 hingga sebelum 17.00 WIB.
2. Jalankan langkah berurutan sesuai jam acuan `at`. Langkah tanpa `at` memakai jam langkah sebelumnya. Siapkan lingkup pemeriksa per pengajuan sesuai `reviewer` sebelum uji akses atau keputusan. Gunakan `id` sebagai referensi korelasi dan gunakan kembali ID operasi keputusan pada `replayOf`. Dalam draf perbaikan, kosongkan bukti rekening pengganti sampai `a-submit-2`, lalu ganti dokumen yang dirujuk oleh `replacesDocument` dengan `addedDocument`. Gunakan `dueAtByCalendar` untuk mencocokkan tenggat perbaikan dan rujuk tenggat yang sama saat `dueAtFrom` menunjuk langkah tersebut.
3. Bandingkan status, alasan dan tenggat di Console dan tampilan pemilik dengan catatan masing-masing putaran di Core. Untuk satu putaran yang masih terbuka, baca tanda overdue tepat pada tenggat dan sesudahnya. Periksa alert internal serta jejak audit keputusan, termasuk pelaku, alasan, waktu, putaran, dan referensi operasi. [Aturan kalender kerja](../business/BUSINESS-RULES.md#kalender-kerja-pilot) · [UAT-002](../architecture/TEST-AND-UAT-PLAN.md#uat-002)
4. Periksa akses lampiran melalui jalur unduh Core dengan pemeriksa yang ditugaskan, pemeriksa di luar lingkup, dan staf ERP. Cocokkan pesan hasil dari setiap putaran dengan pemilik dan keputusan. Periksa penyamaran data sensitif dalam pesan dan ringkasan. Samarkan bukti, termasuk nomor identitas, NPWP, rekening dan referensi akses lampiran. [Kontrol akses dan privasi](../security/SECURITY-AND-PRIVACY.md) · [Pencatatan bukti UAT](../architecture/TEST-AND-UAT-PLAN.md#persiapan-dan-bukti-pelaksanaan)
5. Ambil catatan putaran pertama di Core sebelum `a-submit-2` dan sesudah `a-approve-2-retry`. Kedua catatan harus cocok dengan `preservedRound`, termasuk awal peninjauan, kalender yang dimuat, zona waktu, serta pelaku, hasil, waktu dan alasan dari `decisionStep`. Cocokkan juga jumlah pesan putaran kedua setelah pengulangan. [Riwayat putaran §10.2](../../KEMXTRI.md#102-state-machine-and-sla)
6. Untuk setiap kalender, gunakan data bersih lagi dan jalankan `afterHoursInitialSubmission` dengan draf Personal lengkap. Periksa bahwa antrean Console dan Core mencatat putaran pertama beserta jam penerimaan Jumat 20.00 WIB dan tenggat `dueAtByCalendar`. [Kalender verifikasi dan setoran](../architecture/TEST-AND-UAT-PLAN.md#kalender-verifikasi-dan-setoran)

## Catatan pelaksanaan

Basis `a4ed0c184d5f4029ad818efce51571356db0e7a8`, branch `impl/f02-03`. Lingkungan lokal Windows `10.0.26300.0`, `x86_64-pc-windows-msvc`, Rust/Cargo `1.100.0`, Python `3.15.2`. Penguji Codex pada 5 Desember 2026 WIB. Bukti memakai alias sintetis dari fixture.

| Pemeriksaan                              | Perintah atau bukti                                                                                          | Hasil aktual                                                                                                                                                                                                      |
| ---------------------------------------- | ------------------------------------------------------------------------------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Struktur fixture dan hitungan independen | `python -` dengan parser `json` dan aritmetika `datetime` untuk empat pengiriman pada masing-masing kalender | 18 ID langkah unik. Urutan waktu, offset `+07:00`, serta referensi dokumen, penggantian bukti, riwayat dan retry konsisten. Seluruh 12 tenggat cocok pada kalender tanpa libur, libur nasional, dan cuti bersama. |
| Kalender kernel                          | `cargo test --locked --offline -j 1 -p kemxtri-kernel --lib work_calendar::tests`                            | Build uji `kemxtri-kernel 0.1.0` selesai. Ringkasan runner `5 passed; 0 failed`, mencakup batas tanggal WIB, jam layanan, akhir pekan, libur, dan pergantian tahun.                                               |
| UAT-002 dan penerimaan F02-03            | Jalankan fixture dengan setiap varian kalender. Cocokkan Console, Core, catatan audit dan pesan hasil.       | Terblokir oleh F02-02 dan F01-09. Build Console/Core terintegrasi dan bukti pengiriman masih menunggu.                                                                                                            |

## Pratinjau antrean Console

Route `/organizer-verification` tersedia di menu Penjualan pada Console mode pengembangan setelah masuk. Halaman uji Vite memakai komponen yang sama tanpa sesi Console. Pilih kalender dan tahap antrean untuk memeriksa waktu terima, tenggat dalam WIB, status, alasan, dan riwayat putaran. Port baca menyajikan alias `organizerId` dan `applicationId`, status, `submittedAt` serta `reviewDueAt` dari fixture. Tenggat diambil dari ekspektasi kalender yang telah diuji pada kernel. [Fixture antrean](f02-03-verification-queue.json)

Jalankan server lokal dan buka `/tests/verification-queue.html` pada port tersebut.

```powershell
pnpm --filter @kemxtri/native-console exec vite --host 127.0.0.1 --port 43023 --strictPort
```

Jalankan pemeriksaan browser di terminal lain. Siapkan Microsoft Edge dan direktori `node_modules` yang memuat `playwright-core` serta `axe-core`.

```powershell
$qaTools = Join-Path $env:TEMP 'kemxtri-f02-03-ui-tools'
npm install --prefix $qaTools --offline --ignore-scripts --no-audit --no-fund playwright-core@1.65.2 axe-core@4.14.1
node apps/native/console/tests/verification-queue.cjs http://127.0.0.1:43023 (Join-Path $qaTools 'node_modules')
```

Basis Console `7346bf89c522d8b80e881e3e5e449cb65e65f875`. Penguji Codex pada 5 Desember 2026 WIB, Windows `10.0.26300.0`, Node.js `26.13.1`, Vite `8.3.8`, Microsoft Edge `158.0.4370.61`. Runner loopback mencocokkan enam tenggat dan jam terima dengan zona browser `America/Los_Angeles`, lalu memeriksa batas overdue dan riwayat keputusan. Tab, tombol panah, fokus terlihat, gulir tabel pada lebar 360 px, dan pemindaian axe mode terang serta gelap lulus. Browser mengakses sumber daya lokal melalui GET; runner memeriksa lalu lintas non-loopback dan panggilan API serta memastikan alias email dan dokumen tidak ditampilkan. Penerimaan terintegrasi masih menunggu kontrak keputusan, audit persisten, otorisasi unduh, dan hasil notifikasi aktual.

`pnpm --filter console generate-routes`, `pnpm --filter console typecheck`, ESLint pada sumber yang diubah, dan `pnpm --filter console build` lulus. Pemeriksaan `rg` pada `apps/native/console/dist` menemukan nol penanda data fixture, dan halaman uji tidak ada di hasil build. Pengecekan tampilan terpisah mengonfirmasi bahasa Indonesia dan jam WIB pada lebar 360 px.

Uji ulang Edge juga memeriksa penanda bahasa pembaca layar. Alasan keputusan dari fixture bertanda `lang="id"`, sedangkan teks pengganti untuk alasan kosong mengikuti `lang="en"` saat Console memakai bahasa Inggris.
