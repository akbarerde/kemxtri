# Kontrol data dan fixture F01-10

## Status O-14

Keputusan pilot 13 dan 14 menetapkan tampilan, pemberitahuan dan retensi operasional. Sebelum pengumpulan data nyata terkait, Privasi dan Keuangan perlu mencatat persetujuan jadwal arsip transaksi/pajak dan validasi kewajiban yang berlaku. Status pada 5 Desember 2026 adalah **menunggu persetujuan**. Pengujian menggunakan data sintetis. [Keputusan pilot](../business/ROADMAP-AND-DECISIONS.md#wawancara-kesiapan-implementasi) · [BR-06](../business/BRD.md#br-06) · [O-14](../business/TASKS.md#tindak-lanjut-per-fase)

| Pemilik | Keputusan yang diperlukan | Bukti penerimaan |
| --- | --- | --- |
| Keuangan bersama Privasi | Identifikasi badan dan wajib pajak per alur, termasuk tanggung jawab KEMXTRI, organizer dan penyedia. Tentukan dokumen dan atribut minimum untuk tagihan, pembayaran, pengembalian dana, pencairan, rekonsiliasi, jurnal dan bukti pajak. Tetapkan pemicu, durasi, lokasi arsip, akses pemeriksa dan prosedur penundaan/pemusnahan per kelas. | Jadwal yang disetujui dengan tanggal, pihak yang menyetujui, dasar hukum atau kontrak per kelas, dan referensi persetujuan yang dapat diaudit. Sertakan keputusan pimpinan perusahaan jika jadwal mencakup kategori Pasal 11 ayat (2) atau (3) UU 8/1997. Keuangan memverifikasi akses ke arsip serta keterlacakan ke transaksi asal setelah salinan operasional kedaluwarsa. |
| Privasi bersama Keamanan dan Platform | Validasi yurisdiksi tiap badan dan penyedia, peran pengendali serta prosesor, dan lokasi pemrosesan, penyimpanan, replikasi, log, cadangan serta akses dukungan. Nilai dasar dan pelindungan transfer yang berlaku, ketentuan kontrak, subprosesor serta penghapusan. | Peta aliran data, wilayah per layanan, referensi kontrak/penilaian transfer, serta persetujuan Privasi. Platform mengonfirmasi wilayah dan akses yang efektif dari konfigurasi serta bukti penyedia tersamar. |
| Privasi bersama Keuangan dan QA | Cocokkan salinan kerja dan arsip minimum. Tetapkan siapa yang dapat menunda penghapusan, dasar, cakupan, peninjauan, pelepasan, dan penerapan keputusan sesudah pemulihan. | Catatan keputusan dengan pemilik serta ID uji yang menunjukkan akses arsip terbatas, keputusan penghapusan dipulihkan dan data yang jatuh tempo tidak tersedia ketika layanan dibuka kembali. |

### Rujukan hukum Indonesia

- Pasal 28 ayat (11) UU KUP dan Pasal 11 ayat (1) PP 50/2022 mengatur penyimpanan selama 10 tahun di Indonesia untuk pembukuan/pencatatan dan dokumen yang termasuk cakupannya, termasuk hasil pengolahan elektronik. Keuangan perlu memetakan cakupan ini ke entitas dan catatan pilot. [Kompilasi UU KUP, Kementerian Keuangan](https://jdih.kemenkeu.go.id/api/download/50e4f976-7d46-4bbc-9230-e213a1674197/SDSN%20Pajak.pdf#page=90) · [PP 50/2022 Pasal 11, JDIH BPK](https://peraturan.bpk.go.id/Download/280141/PP%20Nomor%2050%20Tahun%202022.pdf#page=19)
- Pasal 11 UU 8/1997 menetapkan 10 tahun sejak akhir tahun buku untuk catatan, bukti pembukuan dan data pendukung administrasi keuangan tertentu. Untuk kategori pada ayat (2) dan (3), pimpinan perusahaan menetapkan jadwal sesuai kebutuhan atau nilai guna sebagaimana diatur pada ayat (4). [UU 8/1997, Direktorat Jenderal Pajak](https://www.pajak.go.id/id/peraturan/6GlVepndoV-8-tahun-1997)
- Pasal 20 dan 42–45 UU 27/2022 mengatur dasar pemrosesan, penghentian, penghapusan, pemusnahan, dan pemberitahuan. Pasal 56 mengatur pelindungan untuk transfer data pribadi ke luar Indonesia. Pasal 21 PP 71/2019 memuat ketentuan penyelenggara sistem elektronik lingkup privat, termasuk pengawasan dan penegakan hukum bila memproses atau menyimpan di luar Indonesia. Privasi perlu menilai aturan sektoral, perpajakan dan kontrak penyedia yang berlaku pada alur aktual. [UU PDP, JDIH BPK](https://peraturan.bpk.go.id/Details/229798/uu-no-27-tahun-2022) · [PP 71/2019 Pasal 21, JDIH BPK](https://peraturan.bpk.go.id/Download/112816/PP%20Nomor%2071%20Tahun%202019.pdf#page=18)

## Inventaris kontrol

| Kelas data | Akses dan penyamaran | Penyimpanan, unduhan dan bukti |
| --- | --- | --- |
| Akun, sesi dan faktor | Pemilik mengelola sesi sendiri. Operator pemulihan berizin memverifikasi dan mencabut faktor serta sesi. Log dan bukti hanya memuat referensi akun atau korelasi. | Token, OTP, kredensial dan isi callback tidak masuk log. Hub lama menyimpan hash token sesi. Periksa pemetaan akun dan izin efektif pada jalur baru dan lama. [Skema akun](../../services/core/api/src/auth/schema.sql) · [F01-07](../business/TASKS.md#f01-07) |
| Dokumen organizer, rekening dan NPWP | Pengaju dan pemeriksa memiliki akses sesuai scope dan tujuan. Petugas lain menangani banding. Ringkasan menyamarkan rekening dan NPWP. Keuangan menerima atribut transaksi minimum. | Simpan lampiran secara privat dan terenkripsi. Validasi ukuran, tipe dan struktur. Uji unduhan yang berizin, kedaluwarsa dan lintas tenant, serta audit akses tanpa isi lampiran. [Matriks akses](../security/SECURITY-AND-PRIVACY.md#matriks-akses-berdasarkan-tujuan) |
| Identitas Ticket Holder | Pembeli hanya melihat ekor maksimal empat karakter, dengan sebagian nilai selalu disamarkan. Daftar peserta organizer mengecualikan semua karakter nomor identitas. Loket atau petugas kasus yang ditugaskan melihat nilai sesuai tujuan. Gate menerima keputusan dan alasan akses. | Gunakan referensi tiket, jenis bukti, hasil, petugas dan waktu untuk catatan pemeriksaan. Kecualikan nomor lengkap dan salinan bukti dari QR, email, CSV, analitik, log dan hasil uji. [Tampilan pilot](../security/SECURITY-AND-PRIVACY.md#tampilan-data-dan-pemberitahuan-pilot) |
| ERP, transaksi dan pajak | Console melalui izin ERP. Rekonsiliasi menggunakan izin Keuangan dan scope Activity. Bukti uji mencatat referensi, jumlah, saldo, status dan versi. | Uji jumlah baris, relasi, nilai dan audit setelah migrasi serta pemulihan. Arsip minimum menunggu keputusan O-14. [F01-03](../business/TASKS.md#f01-03) |
| Bundle Studio, artwork dan CSV | Petugas produksi/desain berizin untuk proyek terkait. Unduhan bersifat privat, dibatasi waktu bila URL didelegasikan, dan diaudit. | Hub lama memeriksa sesi, ukuran dan SHA-256 bundle. Studio memeriksa manifest/SQLite saat membuka file. Bukti target perlu menunjukkan validasi format saat upload, kontrol akses per resource, dan kesesuaian klien RPC. Catat versi, hasil dan checksum. [RPC bundle](../../services/core/api/src/rpc/bundles.rs) · [Pembuka bundle Studio](../../apps/native/studio/src-tauri/src/workflows/project_file.rs) |
| Log teknis dan audit akses | Operator terbatas membaca log teknis tersamar. Akses audit mengikuti tujuan dan perlu merekam aktor, aksi, target, tenant, Activity, waktu, hasil dan alasan yang diperlukan. | Log teknis berumur 30 hari kalender sejak peristiwa, termasuk entri yang terlambat diterima. Periksa log aplikasi, akses proxy dan penyimpanan hasil koleksi. Bukti berisi hitungan, timestamp, ID korelasi dan hasil pencarian marker. [Kendali teknis](../security/SECURITY-AND-PRIVACY.md#kendali-teknis-dan-pemeriksaan) |
| Cadangan operasional | Operator pemulihan berizin dan diaudit. Batasi akses ke kunci. Inventaris mencakup database, aset, manifest, dan salinan di luar server. | Hapus cadangan terenkripsi setelah 30 hari kalender sejak dibuat. Verifikasi pemulihan data sintetis di lingkungan terisolasi dan penerapan ulang penghapusan sebelum layanan dibuka. F01-05 membuktikan pemulihan satu set terenkripsi. F01-10 menyiapkan perbaikan umur set lokal Core dan Console. [Backup Core](../runbooks/PRODUCTION-DEPLOYMENT.md#backups-and-restore) · [Bukti retensi dan pemulihan](#retensi-pada-deployment-f01-05) |

## Pelaksanaan uji

### Kontrak dokumen onboarding privat untuk F02-02

Gunakan ID organizer dan ID pengajuan dari konteks F02-01. Adapter dokumen terbatas pada lampiran. Jenis Personal menerima `identity`, `bank` dan `tax`. Organization juga menerima `nib`. Adapter tidak mengubah draf atau jadwal peninjauan. [F02-02](../business/TASKS.md#f02-02) · [FR-02](../business/PRD.md#fr-02)

| Operasi | Kontrak untuk controller dan fixture |
| --- | --- |
| Upload | Input membawa konteks organizer/pengajuan, jenis lampiran, tipe media dan byte. Core memperoleh aktor dan grant owner dari sesi serta menetapkan apakah draf bisa diedit. Cocokkan aktor, konteks dan tenggat grant sebelum memeriksa file. Tetapkan batas body di transport berdasarkan `maxAttachmentBytes` dari Core dan hitung ukuran byte yang diterima. Terima PDF, JPEG dan PNG yang sesuai dengan tipe yang dinyatakan. Adapter memeriksa tanda awal dan akhir, lalu mewajibkan pemeriksa struktur dan konten aktif untuk byte yang sama. Berkas baru dihitung sebagai lampiran setelah penyimpanan privat mengonfirmasi receipt `{id, kind}`. |
| Unduhan | Cari ID dokumen opak hanya dalam organizer/pengajuan yang diminta. Verifikasi grant aktif owner atau pemeriksa yang ditugaskan pada pengajuan itu. Tolak scope lain, grant kedaluwarsa dan ID yang berbeda. Jalur HTTP nanti menggunakan respons seragam untuk dokumen privat yang hilang atau tidak terlihat dalam scope, dan mengirim byte sebagai lampiran dengan `Cache-Control: private, no-store` dan `X-Content-Type-Options: nosniff`. |
| Ringkasan | Receipt hanya memuat ID opak dan jenis. Ringkasan pengajuan memakai `maskedTaxId` dan `maskedAccountNumber`, keduanya berawalan `****` dan menampilkan paling banyak empat digit terakhir. Nilai pendek disamarkan seluruhnya. Jangan sertakan filename asal, storage key, checksum, byte, atau nomor lengkap dalam receipt, ringkasan, maupun log teknis. |

Pemeriksa dokumen bertugas memvalidasi struktur, menolak konten aktif dan menerapkan pemeriksaan malware bila sesuai. Parser artwork yang sudah ada dapat digunakan untuk memeriksa PDF dan mendekode gambar, tetapi pemeriksaan dimensi dan halaman saja belum memenuhi kebijakan dokumen. Pemeriksa yang tidak tersedia harus menggagalkan upload. Adapter hanya menerima fungsi pemeriksa dari layanan Core, dan fixture menggunakan byte sintetis. Integrasi F01-07 harus memasok grant dari sesi dan penugasan, pemeriksa produksi, dan repositori privat terenkripsi dengan ID opak. Gunakan pola staging atomik dan verifikasi integritas dari penyimpanan aset yang ada. Pisahkan lokasi dokumen dari bundle Studio dan dari rute aset. Audit akses dokumen mencatat aktor, tujuan, pengajuan, waktu dan hasil dengan ID korelasi. [Matriks akses dan kontrol file](../security/SECURITY-AND-PRIVACY.md#kendali-teknis-dan-pemeriksaan) · [Uji kelengkapan pengajuan](../architecture/TEST-AND-UAT-PLAN.md#kelengkapan-pengajuan-organizer)

Fixture menyediakan dua organizer, grant masing-masing owner, grant pemeriksa untuk organizer A, dan PNG sintetis yang dipakai ulang melalui dua ID dokumen. Angka rekening dan NPWP adalah nilai dummy. Uji adapter mencakup scope silang, pergantian aktor, grant kedaluwarsa, operasi pemeriksa, batas ukuran, tipe salah, berkas terpotong, pemeriksa tidak tersedia dan proyeksi tanpa data mentah. Nilai `maxAttachmentBytes` fixture hanya untuk uji. [Adapter dokumen](../../services/core/api/src/organizer/documents.rs) · [Fixture F02-02](../../tests/contract/fixtures/f01-10/onboarding-documents.json)

Pada 5 Desember 2026, tiga uji adapter lulus di Windows x64 dengan Rust 1.100.0 pada basis `7346bf8` dan perubahan worktree. Perintah lokal `python -I target/f01-10-runtime-7346bf8/verify-document-adapter.py` memakai paket Cargo sementara yang memasukkan langsung modul Core dan fixture, tanpa build workspace. Ini menguji batas preflight, perilaku pemeriksa fixture, otorisasi dan proyeksi. Parser serta pemeriksa konten produksi, route HTTP, penyimpanan terenkripsi, dan UAT masih menunggu integrasi.

Sebelum pengumpulan data nyata, keputusan O-14 tentang arsip transaksi/pajak dan yurisdiksi perlu dicatat. Salinan kerja onboarding mempunyai tenggat operasional 90 hari sejak pengajuan tuntas termasuk banding. Penerimaan masih memerlukan bukti penghapusan F02-07, kontrol unduhan privat, dan verifikasi penghapusan setelah restore. Retensi log tersamar dan cadangan terenkripsi masing-masing tetap 30 hari dalam cakupan operasionalnya. [Retensi operasional](../security/SECURITY-AND-PRIVACY.md#masa-simpan-data-operasional-pilot) · [F02-07](../business/TASKS.md#f02-07)

### Skenario uji fondasi

Gunakan build calon rilis dengan F01-03, F01-05 dan F01-07, database sementara, dua perangkat uji, provider fixture dan jam acuan Asia/Jakarta. Rekam build, waktu, lingkungan, penguji, perintah atau langkah, hasil aktual, dan referensi bukti tersamar sesuai [rencana UAT](../architecture/TEST-AND-UAT-PLAN.md#persiapan-dan-bukti-pelaksanaan).

Muat seed SQL setelah migrasi Hub lama pada database uji baru dengan `psql -X -v ON_ERROR_STOP=1 -f tests/fixtures/f01-10/legacy-hub.sql`. Seed bertransaksi dan gagal bila dijalankan lagi pada database yang sama. Siapkan kredensial atau sesi uji melalui alur autentikasi fixture bila diperlukan.

Bundle `restore.kemxtri` memakai format ZIP, manifest dan migrasi SQLite Studio pada basis `a4ed0c1`. Isinya satu proyek, satu gelang, tiga baris data dan satu artwork PNG sintetis. SHA-256 bundle adalah `b13ce3a9c23e38bf735cdb263064468be20fcf7e7c9e77e8abf2978764703a5b`. SHA-256 artwork adalah `b68bf79f90db52e7584e8e552ef8cfbad9baf0f42ab57a35ef7c6d65642c7cfd`. [Bundle sintetis](../../tests/contract/fixtures/f01-10/restore.kemxtri)

| ID | Langkah dan hasil yang diharapkan |
| --- | --- |
| F01-10-01 | Isi Hub lama dengan [akun dan ERP sintetis](../../tests/contract/fixtures/f01-10/legacy-hub.sql). Migrasikan salinannya. Cocokkan tiga ID akun, status akun nonaktif, tautan identitas sintetis dan keputusan pemetaan izin. Cocokkan satu mutasi `F01-STOCK`, stok 12 lembar, nilai Rp30.000, serta hubungan item dan aktor. Jalankan pembanding login, quote, transaksi Console dan buka/cetak ulang Studio dari F01-02. |
| F01-10-02 | Pada repositori penugasan Core, buktikan dua akun berizin dapat membaca penugasan di tenant masing-masing. Ulangi dengan menukar target antar-tenant dan dengan akun di luar scope. Cek hasil penolakan, penugasan tetap sama dan audit yang sesuai. Uji akses unduhan pada jalur fondasi yang tersedia. [Migrasi Hub dan repositori tenant](../database/HUB-DATA-MIGRATION.md) |
| F01-10-03 | Gunakan marker sintetis untuk header, cookie, token dan isian sensitif pada jalur fondasi. Cek jalur sukses, penolakan dan kesalahan pada aplikasi, proxy, kolektor serta bukti. Simpan jumlah kecocokan dan ID korelasi. [Kendali teknis](../security/SECURITY-AND-PRIVACY.md#kendali-teknis-dan-pemeriksaan) |
| F01-10-04 | Unggah bundle valid, periksa SHA-256, verifikasi unduhan privat untuk scope sah, dan ulangi menggunakan berkas salah format yang lazim serta checksum salah. Pastikan penolakan tidak menerbitkan objek atau versi proyek. Bandingkan unduhan dan aset setelah pemulihan. Jalankan buka/import dan, untuk proyek pembanding F01-02 yang memiliki riwayat cetak, cetak ulang dengan Studio yang sudah terpasang. |
| F01-10-05 | Ikuti waktu dalam fixture. Entri hari 0 diterima hari 2 dan hilang tepat hari 30. Cadangan hari 1 bertahan sampai sesaat sebelum hari 31 dan hilang saat tenggat, termasuk salinan yang dapat diakses operator. Buktikan ciphertext terbit, restore membutuhkan kunci yang sah, checksum/aset cocok, penghapusan jatuh tempo diterapkan ulang, dan retry tanpa memperpanjang umur objek. |

Gunakan kembali fixture saat jalur produk tersedia. Untuk verifikasi dokumen, `reviewer-b` boleh membuka `document-b` dalam scope penugasannya dan ditolak pada `document-a`. Organizer B sedang ditinjau dan hanya memiliki draf privat. Uji pembayaran sintetis dan tampilan pembeli pada Fase 05. Uji loket, gate dan penyamaran data peserta pada Fase 06. Buat nilai identitas sintetis lengkap di lingkungan uji. Fixture Git hanya memuat akhiran identitas. [Data skenario](../../tests/contract/fixtures/f01-10/pilot.json) · [Tampilan dan pemberitahuan pilot](../architecture/TEST-AND-UAT-PLAN.md#tampilan-data-dan-pemberitahuan-pilot)

### Bukti persiapan

| Waktu, basis dan lingkungan | Penguji dan perintah | Hasil aktual |
| --- | --- | --- |
| 5 Desember 2026, `4c8683f` dan fixture worktree, Windows, Python 3.15.2 / SQLite 3.53.4 | Codex, `python -I tests/fixtures/f01-10/verify.py` | Lulus setelah kategori gelang diperbaiki. Kedua SHA-256, CRC ZIP, integritas SQLite, relasi proyek/gelang/artwork, tiga baris, referensi skenario dan jam acuan cocok. [Pemeriksa fixture](../../tests/contract/fixtures/f01-10/verify.py) |
| 5 Desember 2026, `a4ed0c1` dan fixture worktree, Windows, Docker Desktop | Codex, `docker run --pull=never --network=none` dengan image lokal `postgres:17`, volume sementara dan `psql -X -v ON_ERROR_STOP=1` | Terblokir. Docker tidak mengembalikan hasil SQL dan pemeriksaan `docker ps` kehabisan waktu. Ulangi verifikasi seed pada PostgreSQL uji setelah lingkungan tersedia. |

### Bukti integrasi F01-03

Pada 5 Desember 2026, Codex memakai basis `4c8683fe2f5ced00ddf64cee6898cd5288368899` dan executable Windows F01-03 yang sudah tersedia. PostgreSQL 17.12 berjalan dalam kontainer dengan dua database sementara, penyimpanan sementara dan port host yang hanya terikat ke loopback. SHA-256 `kemxtri-core-api.exe` adalah `f2c3a0d125ce9b9e244f99f5e0d656ed38e16f5bfebd124998da7ac164ac40dd` dan SHA-256 executable uji `f01_03_hub_data` adalah `bc03dee791513b7e8d0503f6dc65cd3ff78f82a2e9b6fabe0f60a7099eb40780`.

Setelah menyiapkan database lama dengan `prepare_legacy_copy`, gunakan koneksi yang sama untuk seed, pencatatan bundle dan kedua snapshot. Jalankan perintah berikut dari root repositori dengan `psql` yang mengarah ke database uji sementara.

```powershell
psql -X -v ON_ERROR_STOP=1 -f tests/fixtures/f01-10/legacy-hub.sql
if ($LASTEXITCODE -ne 0) { throw 'Seed Hub gagal' }
$bundle = Get-Item -LiteralPath tests/fixtures/f01-10/restore.kemxtri
$sha = (Get-FileHash -LiteralPath $bundle.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
psql -X -v ON_ERROR_STOP=1 -v "bundle_sha=$sha" -v "bundle_size=$($bundle.Length)" -f tests/fixtures/f01-10/stage-legacy-bundle.sql
if ($LASTEXITCODE -ne 0) { throw 'Pencatatan bundle gagal' }
$before = psql -XAt -v ON_ERROR_STOP=1 -f tests/fixtures/f01-10/legacy-snapshot.sql
if ($LASTEXITCODE -ne 0) { throw 'Pembacaan snapshot awal gagal' }
# Jalankan migrasi Core pada database yang sama, lalu bandingkan hasil.
$after = psql -XAt -v ON_ERROR_STOP=1 -f tests/fixtures/f01-10/legacy-snapshot.sql
if ($LASTEXITCODE -ne 0) { throw 'Pembacaan snapshot setelah migrasi gagal' }
if ($before -cne $after) { throw 'Snapshot fixture berubah setelah migrasi' }
```

Untuk `verify-files`, salin bundle ke direktori `bundles` di penyimpanan file Core dengan nama `<sha256>.kemxtri` menggunakan SHA-256 yang sama. [Pencatatan bundle](../../tests/contract/fixtures/f01-10/stage-legacy-bundle.sql) · [Snapshot pembanding](../../tests/contract/fixtures/f01-10/legacy-snapshot.sql)

| Pemeriksaan | Perintah dan hasil |
| --- | --- |
| Migrasi fixture Hub | `f01_03_hub_data.exe --exact prepare_legacy_copy --ignored` menyiapkan Studio v6. `psql -XAt -v ON_ERROR_STOP=1` memuat `legacy-hub.sql` serta referensi proyek, gelang dan bundle dari fixture. `kemxtri-core-api.exe create-owner --email fixture-migration@example.invalid --name "Fixture Migration"` menjalankan migrasi Studio v7 dan Hub Data v1. Tiga ID akun kanonis terpetakan, termasuk satu akun nonaktif, dan ketiganya tetap tanpa sesi. Satu mutasi `F01-STOCK` mempertahankan relasi item dan pelaku, stok 12 lembar dan nilai Rp30.000. Baris sumber fixture serta referensi proyek, gelang dan bundle cocok sebelum dan sesudah migrasi. [Seed Hub](../../tests/contract/fixtures/f01-10/legacy-hub.sql) |
| Pemisahan tenant | `psql -XAt -v ON_ERROR_STOP=1 -f tests/fixtures/f01-10/verify-core-tenants.sql` menerima dua penugasan dalam tenant masing-masing dan menolak relasi Activity serta membership lintas tenant. Transaksi uji di-rollback. Pada database kedua, `f01_03_hub_data.exe --exact empty_tenants_and_rollback --ignored --test-threads 1` lulus untuk repositori Core dengan fixture F01-03, termasuk scope akses dan audit penolakan. [Uji relasi F01-10](../../tests/contract/fixtures/f01-10/verify-core-tenants.sql) · [Uji repositori F01-03](../../services/core/api/tests/f01_03_hub_data.rs) |
| Penyimpanan bundle | `kemxtri-core-api.exe verify-files` mengonfirmasi keberadaan satu bundle dan kecocokan ukuran 6.332 byte serta SHA-256 dengan metadata Core. Baris dummy bundle bawaan F01-03 dihapus dari database sementara sebelum pemeriksaan ini agar penyimpanan uji hanya berisi bundle F01-10. Uji buka bundle dengan Studio yang terpasang dicatat terpisah pada F01-10-04. [Bundle sintetis](../../tests/contract/fixtures/f01-10/restore.kemxtri) |

Pada pengujian ulang 5 Desember 2026 dengan executable yang sama, ketiga berkas SQL untuk seed, pencatatan bundle dan snapshot dijalankan pada PostgreSQL 17.12 sementara. Snapshot JSON sebelum dan sesudah migrasi identik. SHA-256 snapshot UTF-8 tanpa baris baru adalah `2bcb03f5980f0ad12bcffb8c0f33c428497323ba0e638c92699fa7ccd541e6f4`. Pemetaan tiga ID, relasi tenant dan pemeriksaan file bundle lulus.

## Retensi pada deployment F01-05

### Cakupan bukti yang tersedia

| Bukti F01-05 | Hasil yang dapat dipakai untuk F01-10 |
| --- | --- |
| L20, L27, L30–L31 | Penerbitan backup, kepemilikan jadwal, penyelesaian saat shutdown dan kunci migrasi. Empat baris kedaluwarsa di L20 berasal dari sesi, tautan akun, percobaan login dan idempotensi. Job itu tidak menghapus backup atau log teknis. [Job pembersihan](../../services/core/api/src/maintenance.rs) |
| L21, L23–L24, L28–L29 | L21 membuktikan enkripsi CMS AES-256-GCM dan pemulihan satu set sintetis ke PostgreSQL serta penyimpanan terpisah dengan checksum bundle yang cocok. Bukti lain mencakup guard dan kegagalan pemulihan. Tenggat penghapusan objek terenkripsi tidak diuji. [Runbook dan hasil latihan](../runbooks/F01-05-REHEARSAL.md#hasil-lokal) |
| L22, L25–L26, L32–L38 | Uji lingkungan, korelasi log HTTP, instalasi Windows, klien lama dan baru, serta bundle yang dapat dibuka sesudah pemulihan dan rollback. Akses unduhan dengan izin F01-07 dan umur log atau cadangan tidak diuji. [Hasil latihan](../runbooks/F01-05-REHEARSAL.md#hasil-lokal) |

Pada snapshot L26, Worker menerbitkan dump PostgreSQL, manifest dan direktori bundle. Core memakai batas 14 set saat backup baru terbit, dan Console memakai batas yang sama setelah penarikan. Runbook mengenkripsi salinan pemulihan terpisah setelah set terbit. Bukti latihan belum mencakup lifecycle objek CMS, enkripsi volume Core atau enkripsi salinan Console. [Perubahan Worker/Core](../../services/core/api/src/backups.rs) · [Perubahan Console](../../apps/native/console/src-tauri/src/backups.rs) · [Ekspor terenkripsi](../runbooks/F01-05-REHEARSAL.md#arsip-terenkripsi-untuk-latihan)

Log timing Core berisi scope, request ID, status dan durasi. Compose dan Caddy tidak menetapkan retensi berbasis waktu kejadian. Jalur verifikasi/reset lokal juga memiliki fallback tanpa Resend yang menulis alamat sintetis dan tautan penuh ke stdout saat latihan lokal. Uji timing yang lulus hanya mencakup satu permintaan kesehatan. [Log timing](../../services/core/api/src/main.rs) · [Konfigurasi Compose](../../infra/deployment/prod/compose.yaml) · [Fallback email](../../services/core/api/src/auth/routes.rs)

### Uji ringan 30 hari

Pada 5 Desember 2026, Codex menguji basis integrasi `7346bf8` melalui image latihan yang sudah tersedia dari snapshot `18cf11302c69`. Digest API `sha256:e78793142d38f41ad2f8cced81be6cdcf7b4ee86def099c5b989bf362725bcbd` dan Worker `sha256:06960d845b5c69d3027a79d1da35ef05f79d02688c8ba78c8cd738b57709fcf4` cocok dengan L26. Docker Desktop menggunakan PostgreSQL 17.12 sementara dalam namespace tanpa koneksi eksternal dan PostgreSQL hanya mendengar pada loopback. Worker dan API berbagi namespace itu secara bergantian, dengan volume uji yang terpisah.

Siapkan arsip sintetis berikut di folder sementara baru. `--now` dapat diisi dengan timestamp ISO 8601 ber-offset untuk merekam ulang waktu fixture. Dump lama di dalam arsip adalah penanda sintetis untuk menguji pemangkasan.

```text
python -I tests/fixtures/f01-10/stage-backup-age.py sparse <scratch>/sparse.tar
python -I tests/fixtures/f01-10/stage-backup-age.py dense <scratch>/dense.tar
```

Gunakan image API L26 untuk menjalankan `kemxtri-core-api migrate` pada database PostgreSQL uji. Untuk setiap kasus, ekstrak arsip fixture dengan `tar -xf - -C /data/backups` pada volume Worker baru. Jalankan image Worker L26 dengan `KEMXTRI_SCHEDULE_OWNER=worker`, `HUB_JOBS_NOW=0`, `DATA_DIR=/data` dan origin `http://main.localhost` serta `http://organizer.localhost`. Setelah log `Backup made ... pending=0`, hentikan Worker dengan SIGINT. Hitung manifest dan periksa keberadaan ketiga komponen setiap set. Gunakan `docker run --pull=never` dan arahkan kedua proses ke database yang sama dengan `--network container:<postgres-fixture>`. [Generator fixture](../../tests/contract/fixtures/f01-10/stage-backup-age.py)

| ID | Pemeriksaan aktual | Hasil tersamar |
| --- | --- | --- |
| F01-10-05A | Tiga set berumur 29, 30 dan 31 hari, lalu Worker menerbitkan satu set baru. | **Gagal memenuhi retensi.** Keempat set tersisa, termasuk seluruh komponen set umur 31 hari. |
| F01-10-05B | Empat belas set berumur 1–14 hari, lalu Worker menerbitkan satu set baru. | **Gagal memenuhi retensi.** Empat belas manifest tersisa. Seluruh komponen set umur 14 hari terhapus, sedangkan set umur 13 hari masih lengkap. |
| F01-10-03A | `curl` ke `/api/health` dengan marker sintetis pada query, header Authorization dan Cookie. Cocokkan request ID HTTP dengan satu baris `docker logs` Core dan cari marker pada capture. | **Lulus untuk log timing Core.** HTTP 200, request ID `01a24493-6b79-7279-a914-cdc859686d65`, durasi 1 ms dan nol kecocokan marker. Driver Docker lokal `local` dengan opsi eksplisit kosong. Penyimpanan log selama 30 hari belum diuji. |

### Perbaikan umur set dan log lokal

Core dan Console menggunakan `createdAtMs` pada manifest yang cocok dengan tanggal set di Jakarta. Bila timestamp absen atau berada di luar tanggal set yang valid, akhir hari Jakarta menjadi bukti konservatif. Salinan atau restore tidak mengubah tenggat. Pembersihan mempertahankan data yang tanggal atau kepemilikannya belum diketahui. Core menyimpan manifest tertunda sebelum memindahkan dump dan bundle, serta mengadopsi manifest yang masih ada di folder staging dari Worker lama. Set yang telah terbit disembunyikan dari daftar serta unduhan saat kedaluwarsa. Saat retry, umur diperiksa lagi dan komponen lengkap dicocokkan dengan ukuran serta checksum manifest. [Aturan waktu](../../services/core/shared-kernel/src/backup_retention.rs) · [Backup Core](../../services/core/api/src/backups.rs)

Console menyimpan manifest sebelum transfer dump, mengikat nama payload staging ke checksum, dan memakai penanda pensiun terpisah untuk set terbit dan transfer tertunda. Saat mengganti set pada tanggal yang sama, Console menyimpan salinan generasi lama sampai publikasi baru selesai agar set lama dapat dipulihkan setelah interupsi. Pembersihan dump lokal juga berjalan saat sesi atau koneksi tidak tersedia. Setelah tenggat konservatif, staging legacy yang rusak tetap menjadi penanda retry sampai dump pengganti yang terputus berhasil dibersihkan. Pembersihan mirror memeriksa `inventorySha256` pada seluruh halaman, mencocokkannya lagi setelah pengunduhan, dan memverifikasi URL aktif saat penghapusan. Core v1 tanpa fingerprint tetap dapat diunduh. Console mempertahankan file mirror pada jalur ini karena 404 di rute unduhan v1 mencakup file hilang dan kegagalan baca. Bundle yang dirujuk set aktif atau transfer tertunda tetap terlindungi. [Backup Console](../../apps/native/console/src-tauri/src/backups.rs) · [Kontrak RPC](../../packages/sdk/api-client/src/rpc/commands.gen.ts)

Core menambahkan `occurred_at_ms` ke log timing. Penyimpanan uji SQLite mengambil empat field timing dan mengabaikan baris lain. Ia menolak entri yang datang setelah tenggat dan menghapus berdasarkan waktu kejadian. Pengiriman ulang event dengan timestamp asal tidak mengubah tenggat. Konfigurasi Compose, Caddy, kolektor operasional dan caller fallback email F01-09 tetap di luar perubahan ini. [Penyimpanan timing lokal](../../infra/deployment/prod/retain-api-timings.py) · [Uji timing sintetis](../../tests/contract/fixtures/f01-10/verify-log-retention.py)

Pada 5 Desember 2026, Codex menjalankan `cargo test --offline -p kemxtri-kernel backup_retention --jobs 1` pada Windows dengan Rust 1.100.0. Kedua uji lulus, termasuk batas 29/30/31 hari dan manifest dengan tanggal saja. `python -I tests/fixtures/f01-10/verify-log-retention.py` lulus pada Python 3.15.2 / SQLite 3.53.4 untuk entri terlambat, batas umur, retry dan penyaringan field. Bukti ini menggunakan data sintetis pada basis `7346bf8` dengan perubahan worktree.

Smoke berikut memakai hasil build Core dan Worker serta `pg_dump` PostgreSQL 17 yang tersedia. Ia menjalankan migrasi dan Worker pada database sementara, memeriksa batas 29/30/31 pada disk, mengulang pembersihan set yang sempat terblokir, lalu memulihkan set baru ke database kedua untuk mencocokkan snapshot dan bundle. Skrip hanya melaporkan hasil tersamar. [Smoke Worker dan restore](../../tests/contract/fixtures/f01-10/verify-worker-retention.py)

```text
python -I tests/fixtures/f01-10/verify-worker-retention.py --core <core-api> --worker <core-worker> --pg-dump <pg_dump>
```

Pada 5 Desember 2026, Codex menjalankan perintah berikut di Windows x64 dengan Rust 1.100.0 pada basis `7346bf89c522d8b80e881e3e5e449cb65e65f875` dan perubahan F01-10 di worktree. Profil dev dan test memakai debug info level 0. Biner Core dan Worker yang dipakai smoke disalin ke `target/f01-10-runtime-7346bf8`.

```text
cargo test --locked --offline -p kemxtri-core-api --lib retention_tests --jobs 1
cargo build --locked --offline -p kemxtri-core-api -p kemxtri-core-worker --jobs 1
```

| Pemeriksaan | Hasil aktual tersamar |
| --- | --- |
| Unit Core | **4 lulus.** Umur dan kompatibilitas manifest legacy, publikasi terputus, retry pembersihan, dan perlindungan dump pengganti dari marker lama. |
| Biner Win64 | Core API SHA-256 `dc4d7a8f30f3e6becf8d3a07462452c145945ae2e493742e99296c58b5a995dd`. Worker SHA-256 `9593873128cae747f9e09d388f2189c0262aec2e505bdb3bdd00b7063af0690a`. |
| Penghapusan pada smoke | **Lulus.** Pada PostgreSQL 17.12 loopback, 16 set bertahan termasuk set umur 29 hari. Komponen set umur 30/31 hari terhapus dan bundle live yang dibagi dengan set umur 31 hari tetap cocok dengan checksum. File tidak dikenal dibiarkan, marker retry tetap tersedia, lalu pembersihan selesai setelah hambatan sintetis diangkat. |
| Restore pada smoke | **Lulus.** Satu set baru lolos verifikasi ukuran dan checksum, `pg_restore --exit-on-error --single-transaction` berhasil pada database terpisah, snapshot SQL sama, dan `verify-files` menemukan satu bundle dengan nol kerusakan. Bukti enkripsi CMS tetap berasal dari latihan F01-05 L21. |
| Log timing pada smoke | **Lulus untuk satu probe sehat.** Satu event dengan waktu kejadian masuk ke SQLite setelah request ID dicocokkan. Tidak ada marker sintetis di log. Uji SQLite terpisah di atas membuktikan batas umur dan penanganan entri terlambat. |

Pada basis yang sama, Codex menjalankan `python -I target/f01-10-runtime-7346bf8/verify-console-module.py`. Skrip lokal membuat paket Cargo sementara di luar workspace, memakai `Cargo.lock` repositori dan menyertakan langsung `backups.rs`, `state.rs`, Kernel, serta desktop-session. Perintah `cargo test --offline --manifest-path <temp>/Cargo.toml --jobs 1 backups::tests` meluluskan ketujuh uji, termasuk pemulihan penggantian satu tanggal, staging legacy terpotong pada tenggat, retry dan bundle bersama, serta penolakan pembersihan dari inventaris URL sebelumnya. Cakupan ini sebatas modul lokal. Pemanggilan IPC, klien terpasang, dan koneksi ke server lama masih perlu validasi terpasang. [Uji Console](../../apps/native/console/src-tauri/src/backups.rs)

Tindak lanjut review pada basis yang sama menambahkan regresi dump legacy tanpa marker transfer. `python -I target/f01-10-runtime-7346bf8/verify-sdk-export.py` mengonfirmasi generator Specta menghasilkan field opsional. `node target/f01-10-runtime-7346bf8/verify-sdk-type.cjs` lulus pada TypeScript 6.0.3 untuk respons v1 tanpa field, respons dengan checksum, dan respons dengan `null`. [Regresi Console](../../apps/native/console/src-tauri/src/backups.rs) · [Tipe SDK](../../packages/sdk/api-client/src/rpc/commands.gen.ts)

### Uji ulang setelah review staging

Codex mengulang perintah build, uji retensi Core, dan smoke yang tercantum di atas pada Windows x64 dengan Rust 1.100.0 dan PostgreSQL 17.12 loopback pada 5 Desember 2026. HEAD dan master lokal masih pada `7346bf89c522d8b80e881e3e5e449cb65e65f875`. Perbaikan berada di worktree. Biner uji disimpan terpisah di `target/f01-10-runtime-7346bf8-staging`. SHA-256 Core API `60fa0afce45d488460b8a0b32015e87ff237044a14f40e71a678076613cf5bfa` dan Worker `800a89f5b4a2a4b6a0efa336f908ec656eedb3d0770d6f97011f75ab7ce5a837`.

| Pemeriksaan | Hasil aktual tersamar |
| --- | --- |
| Uji Core dan build | **5 uji lulus** dan kedua biner selesai dibangun dengan satu job. |
| Publikasi saat pembersihan terblokir | **Lulus.** Worker menerbitkan backup hari itu saat file sintetis tidak dikenal memblokir staging set hari ke-31. Marker pensiun dan payload staging bertahan. Enam belas set terbit termasuk set hari ke-29. Set hari ke-30 dan ke-31 tidak tersedia. |
| Retry dan restore | **Lulus.** Worker menghapus staging dan marker setelah hambatan dilepas. Checksum bundle live tetap cocok. Set baru lolos pemeriksaan file, pemulihan PostgreSQL, pencocokan snapshot, dan `verify-files` dengan satu bundle utuh. |
| Log timing | **Lulus untuk satu probe sehat.** Satu event berstempel waktu masuk ke fixture SQLite dengan nol marker sintetis. |
| Modul Console | **10 uji standalone lulus** dengan `python -I target/f01-10-runtime-7346bf8/verify-console-module.py`. Set dari tanggal dengan marker gagal dipertahankan untuk retry, set kedaluwarsa dari tanggal lain dibersihkan, dan dua nama manifest sementara yang dikenal dihapus tepat pada tenggat konservatif. |

Run baru menguji retensi dan pemulihan set lokal. Bukti enkripsi CMS tetap berasal dari latihan F01-05 L21. Validasi klien terpasang dan lifecycle arsip terenkripsi masih menunggu bukti runtime. [Smoke staging](../../tests/contract/fixtures/f01-10/verify-worker-retention.py) · [Uji Console](../../apps/native/console/src-tauri/src/backups.rs)

### Uji ulang setelah perbaikan publikasi tertunda

Codex mengulang perintah uji, build satu job dan smoke di atas pada 5 Desember 2026, basis `7346bf89c522d8b80e881e3e5e449cb65e65f875` dengan perubahan di worktree. Lingkungan uji Windows x64, Rust 1.100.0, serta PostgreSQL 17.12 loopback. Biner terpisah disimpan di `target/f01-10-runtime-7346bf8-pending`. SHA-256 Core API `22ec8785f309ec23c458f23c6882c325c99fc2b4f97310e9737927114a46dd17` dan Worker `82cc3c499298c96d26791c4abfa5ab566d71910a8135184941b105da38023726`.

| Pemeriksaan | Hasil aktual tersamar |
| --- | --- |
| Uji Core dan build | **6 uji lulus** dan kedua biner selesai dibangun. Uji baru mempertahankan dump kanonis dari generasi berbeda sebelum cutoff konservatif dan menjaga dump staging ketika isi arsip belum cocok. |
| Uji modul | **17 uji standalone lulus**, terdiri dari 11 uji Console dan 6 uji rutin Core melalui `python -I target/f01-10-runtime-7346bf8/verify-retention-modules.py`. Saat marker penggantian masih ada, Console menghitung hanya pasangan dump dan manifest yang cocok. Set kedaluwarsa tidak ikut terhitung meski sweep belum memensiunkan marker. |
| Staging lintas tanggal dan pemulihan tanggal yang sama | **Lulus.** Saat Worker memublikasikan set baru dengan sweep sehat, dump, arsip, manifest tertunda dan marker sintetis dari staging tanggal sebelumnya tetap ada. Worker mengadopsi manifest legacy, memverifikasi arsip dan dump pengganti, lalu menerbitkan ulang generasi yang terputus pada tanggal yang sama. SHA-256 hasil publikasi sama dengan manifest. |
| Umur, retry, restore dan log timing | **Lulus.** Publikasi tetap berhasil saat expiry staging terblokir, 16 set bertahan termasuk set hari ke-29, hari 30/31 dipensiunkan, retry membersihkan staging dan restore lolos. Satu event timing berstempel waktu diterima dengan nol marker sintetis. |

Pembersihan staging mengikuti manifest dan komponen yang dapat diverifikasi. Staging terputus tanpa bukti kepemilikan yang cukup dipertahankan untuk pemeriksaan. [Bukti smoke](../../tests/contract/fixtures/f01-10/verify-worker-retention.py) · [Uji Console](../../apps/native/console/src-tauri/src/backups.rs) · [Uji Core](../../services/core/api/src/backups.rs)

### Tindak lanjut review pemindahan arsip dan dump

Staging lengkap kini dipertahankan ketika rename mengembalikan error. Retry memverifikasi dump dan isi arsip dari jalur staging atau kanonis sebelum menerbitkan manifest. Arsip generasi tidak terbit yang tergeser dipertahankan sampai tenggat konservatif tanggalnya. Pembersihan arsip itu memeriksa nama, tipe dan checksum bundle, dan mempertahankan entri yang tidak dikenal. Console memverifikasi checksum dump yang dihitung dalam status, termasuk penggantian legacy tanpa marker dengan ukuran yang sama. Pemeriksaan status IPC berjalan di thread pemblokiran, sedangkan penjadwal membaca waktu percobaan dari status tersimpan. [Publikasi dan pemulihan Core](../../services/core/api/src/backups.rs) · [Status Console](../../apps/native/console/src-tauri/src/backups.rs) · [IPC status](../../apps/native/console/src-tauri/src/commands/backups.rs)

Pada 5 Desember 2026, Codex menjalankan ulang uji Core, build satu job, dan smoke pada Windows x64 dengan Rust 1.100.0 dan PostgreSQL 17.12 loopback. Basis HEAD dan master lokal `7346bf89c522d8b80e881e3e5e449cb65e65f875` dengan perubahan di worktree. Biner disimpan di `target/f01-10-runtime-7346bf8-rename`. SHA-256 Core API `1d0f46b69155b6f982a5b4828f63f148016c2f4fd57149e6a2ad6e3b0d4396fb` dan Worker `397d71c478960bd9e2b27e6d1a21d698cc1a9165879cd089e5eccd51d325c0dd`.

| Pemeriksaan | Hasil aktual tersamar |
| --- | --- |
| Uji Core dan build | **8 uji lulus.** Kedua biner selesai dibangun. |
| Rename dan retry | **Lulus.** Worker memulihkan generasi yang sama sebelum dan sesudah rename arsip. Pada jalur publikasi baru, handle Windows sungguh memblokir rename dump. Staging dan manifest tertunda tetap tersedia dan retry menerbitkan dump yang sama setelah handle dilepas. |
| Umur, arsip dan restore | **Lulus.** Enam belas set bertahan termasuk hari ke-29. Set hari ke-30 dan ke-31 dipensiunkan. Staging parsial seukuran dump kanonis untuk hari ke-30 tidak menghalangi penghapusan set yang terverifikasi. Worker mempertahankan staging tanpa bukti kepemilikan, lalu membersihkan set staging yang terverifikasi pada retry. Restore PostgreSQL dan verifikasi bundle lulus. |
| Log timing | **Lulus untuk satu probe sehat.** Satu event berstempel waktu diterima dengan nol marker sintetis. |
| Modul Console dan rutin Core | **20 uji standalone lulus** melalui `python -I target/f01-10-runtime-7346bf8/verify-retention-modules.py`, mencakup 12 uji Console dan 8 rutin Core. Status Console memakai ulang checksum selama volume, ID berkas, ukuran, dan timestamp masih sama. Uji mengganti dump dengan ukuran dan waktu modifikasi yang sama dan membuktikan checksum berubah karena identitas berkas berbeda. Permintaan status pertama setelah cache berumur enam jam membaca ulang dump. |

Validasi status melalui IPC Console yang terpasang masih diperlukan. Pemeriksaan ukuran dan SHA-256 pada restore tetap membaca dump aktual. [Smoke Worker](../../tests/contract/fixtures/f01-10/verify-worker-retention.py) · [Uji Console](../../apps/native/console/src-tauri/src/backups.rs)

Pada tindak lanjut review, Codex menjalankan `python -I target/f01-10-runtime-7346bf8/verify-retention-modules.py` pada Windows x64 dengan Rust 1.100.0 pada basis `7346bf8` dan perubahan worktree. **21 uji standalone lulus**. Sembilan rutin Core mencakup penandaan arsip rangkap dengan tanggal sebelum promosi dump, lalu penghapusan arsip itu pada cutoff konservatif. Dua belas uji Console mencakup penghapusan set kanonis yang cocok pada tenggat persis sambil mempertahankan marker staging legacy yang rusak hingga cutoff konservatif. [Regresi Core](../../services/core/api/src/backups.rs) · [Regresi Console](../../apps/native/console/src-tauri/src/backups.rs)

Pada 5 Desember 2026, Codex mengulang perintah uji dan build satu job di atas pada basis `7346bf89c522d8b80e881e3e5e449cb65e65f875` dengan perubahan worktree. **Sembilan uji Core dan build Core/Worker lulus.** Biner berada di `target/f01-10-runtime-7346bf8-redundant`. SHA-256 Core API `7dcbb8f1d36b6ce2969e491c0b52d13b6ccc264078a8eb5bd6ad0036a4eeb55f` dan Worker `e4e62e85fa17c64caca4fc63280be0db5be9fe179e3b3c0083c70d306bb22c1a`.

**Smoke PostgreSQL 17.12 loopback lulus** dengan biner tersebut. Worker memindahkan arsip rangkap ke nama bertanggal sebelum menyelesaikan promosi dump. Uji Core membuktikan penghapusan arsip rangkap pada cutoff konservatif. Smoke juga mengonfirmasi staging lintas tanggal, pulih setelah Windows menolak rename dump, 16 set tersisa termasuk hari ke-29, pensiun hari ke-30/31, publikasi saat expiry terblokir, retry, restore, serta satu event timing dengan waktu kejadian dan nol marker sintetis. [Smoke terbaru](../../tests/contract/fixtures/f01-10/verify-worker-retention.py)

### Tindak lanjut staging tanpa manifest dan Core v1

Worker memakai direktori staging bertanggal Jakarta sebelum mulai menulis bundle atau dump. Pada cutoff konservatif, cleanup dapat menghapus komponen staging yang dikenal meski penulisan berhenti sebelum manifest, sambil mempertahankan entri yang tidak dikenal dan set yang masih memiliki marker tertunda atau pensiun. Folder lama tanpa bukti tanggal dan kepemilikan tetap perlu ditinjau operator. Console dapat memensiunkan manifest lama saat dump kanonis cocok dengan manifest staging aktif. [Staging Core](../../services/core/api/src/backups.rs) · [Pensiun generasi Console](../../apps/native/console/src-tauri/src/backups.rs)

Pada 5 Desember 2026, Codex menjalankan `python -I target/f01-10-runtime-7346bf8/verify-retention-modules.py` pada Windows x64 dengan Rust 1.100.0, basis `7346bf8` dengan perubahan worktree. **24 uji standalone, 10 uji Core, serta build Core/Worker satu job lulus** pada snapshot konsolidasi. Biner berada di `target/f01-10-runtime-7346bf8-consolidated`. SHA-256 Core API `ad7461b2e6b6041f71f2a06d0e5ac07ea0241663399042b99ed3affbecf308c9` dan Worker `bf1856a1629b58c4d071faa92b2a61f01885fbac90c2cc8b2b2a623b2b9ccefa`. Versi skrip smoke yang dipakai disalin ke direktori artefak dengan SHA-256 `e0685fcbffd6dcd312368fbcbc17e68259b5fb1aca2fb36f7045b5ba3ca024ab`.

**Smoke snapshot konsolidasi lulus pada PostgreSQL 17.12 loopback.** Staging tanpa manifest hari ke-31 terhapus sesudah marker pending yang memerlukan retry selesai. Smoke juga mencakup batas 29/30/31, publikasi saat expiry terblokir, pemulihan setelah Windows menolak rename dump, pemulihan PostgreSQL dan checksum bundle. Probe kesehatan memasukkan satu event timing dengan waktu kejadian dan nol marker sintetis.

Review setelah build menambahkan regresi manifest terpotong dan pemulihan Console. Worker menulis manifest ke nama sementara, lalu memublikasikan marker dengan rename. Setelah cutoff, cleanup mengenali manifest staging terpotong tanpa mengganggu marker pending atau pensiun. Console mempertahankan dump pengganti yang sudah cocok dengan stage aktif saat rollback copy kedaluwarsa. Saat rollback masih sah, dump yang lebih baru dipindah kembali ke staging sebelum dump lama dipulihkan. **24 uji standalone pada kode itu lulus**, mencakup 14 uji Console dan 10 rutin Core. Retensi mirror pada server v1 tanpa fingerprint tetap terbatas oleh bukti yang tersedia. [Uji lokal](../../apps/native/console/src-tauri/src/backups.rs)

Pada 5 Desember 2026, Codex mengulang build satu job dan smoke manifest terpotong di Windows x64, Rust 1.100.0 dan PostgreSQL 17.12 loopback, pada basis `7346bf89c522d8b80e881e3e5e449cb65e65f875` dengan perubahan worktree. **10 uji Core, build Core/Worker dan smoke lulus.** Setelah hambatan retry diangkat, Worker menghapus staging tanpa manifest serta staging dengan manifest terpotong pada hari ke-31. Smoke juga mencakup 29/30/31 hari, rename Windows, publikasi saat expiry terblokir, retry, restore dan satu event timing dengan nol marker sintetis. Biner beku disimpan di `target/f01-10-runtime-7346bf8-truncated`. SHA-256 Core API `b74acaac8bf19ac7c7b1c2b6330f99bc4f923cadfbfd9250e530335c8f6cc891`, Worker `7f5710cf9517ab3277b1c2b7ebfcac80f7c86d2edb8232ffc05bd670cbbae6bb`, dan skrip smoke yang diarsipkan `7d6b24bf8deb037f13d7f8936ddd749aed04f4ac62216ac7ad80326e2401c3ac`.

Pada tindak lanjut berikutnya, **25 uji standalone, 11 uji Core, build satu job Core/Worker dan smoke marker legacy rusak lulus** pada 5 Desember 2026. Basis HEAD dan master `7346bf89c522d8b80e881e3e5e449cb65e65f875` dengan perubahan worktree, Windows x64, Rust 1.100.0 dan PostgreSQL 17.12 loopback. Worker membersihkan staging legacy dengan manifest terpotong, memensiunkan marker pending yang rusak, dan meninggalkan dump kanonis yang belum terverifikasi. Smoke juga lulus untuk 29/30/31 hari, retry setelah rename Windows gagal, publikasi saat expiry terblokir, restore, dan probe log timing. Biner dan fixture disimpan di `target/f01-10-runtime-7346bf8-legacy-pending`. SHA-256 Core API `3ea145f54773a611247dc3b0d6c99aa7e083414596e7b75452548f9cf91dba49`, Worker `09ff41c231439b10f56ea4afc89053dc984e1428406eddeb3772d5d8dcd7f836`, dan skrip smoke `3bd8b9497c636dc2ce47aa1a21856e819957c77d743b7629c41cd34c84e4eafb`.

Tindak lanjut review setelah build itu lulus **27 uji standalone**, mencakup 14 uji Console dan 13 rutin Core, melalui `python -I target/f01-10-runtime-7346bf8/verify-retention-modules.py`. Console menyelesaikan publikasi offline setelah verifikasi dump dan semua bundle, baik dump pengganti masih di staging maupun sudah kanonis. Core membersihkan staging yang dibuktikan manifest setelah cutoff dan menjaga dump kanonis dari generasi berbeda. Timestamp yang bertentangan dengan tanggal Jakarta mengikuti cutoff konservatif pada kedua jalur. Smoke yang diperluas untuk retry generasi campuran menunggu build berikutnya. [Regresi Core](../../services/core/api/src/backups.rs) · [Regresi Console](../../apps/native/console/src-tauri/src/backups.rs) · [Smoke Worker](../../tests/contract/fixtures/f01-10/verify-worker-retention.py)

Tindak lanjut berikutnya lulus **28 uji standalone**, terdiri dari 14 modul Console dan 14 rutin Core, melalui perintah yang sama. Penanda kepemilikan yang terikat SHA-256 dump ikut dipindahkan bersama arsip pending dan dilepas sesudah dump berhasil dipromosikan. Pada cutoff, Worker dapat menghapus arsip pending yang cocok dengan manifest meski dump kanonis berasal dari generasi berbeda. Uji juga membuktikan bahwa satu nama dump legacy bertanggal cukup untuk membersihkan staging setelah cutoff, dengan tetap menjaga entri yang tidak dikenal dan membiarkan direktori yang masih dirujuk marker pending atau pensiun berada di tempatnya. Smoke yang diperluas memeriksa penanda arsip saat rename Windows terblokir dan saat retry expiry, dan belum dijalankan pada build baru. [Regresi Core](../../services/core/api/src/backups.rs) · [Smoke Worker](../../tests/contract/fixtures/f01-10/verify-worker-retention.py)

Regresi tambahan lulus pada basis `7346bf8` dengan perubahan worktree dan perintah standalone yang sama. **29 uji lulus**, terdiri dari 14 uji Console dan 15 rutin Core. Saat dump kanonis sudah tidak ada dan arsip kanonis berasal dari generasi lain, marker pending tetap tersedia hingga staging yang terverifikasi bersih. Regresi menahan satu file sintetis untuk membuktikan retry, lalu memastikan dump staging dan marker hilang tanpa menghapus arsip kanonis yang belum terverifikasi. [Regresi Core](../../services/core/api/src/backups.rs)

### Smoke konsolidasi kepemilikan arsip

Pada 5 Desember 2026, Codex menjalankan `cargo test --locked --offline -p kemxtri-core-api --lib retention_tests --jobs 1` dan `cargo build --locked --offline -p kemxtri-core-api -p kemxtri-core-worker --jobs 1` dengan profil debug info level 0. Basis HEAD dan master `7346bf89c522d8b80e881e3e5e449cb65e65f875` dengan perubahan worktree. **15 uji Core dan build lulus** di Windows x64 dengan Rust 1.100.0. Snapshot beku disimpan di `target/f01-10-runtime-7346bf8-archive-ownership`. SHA-256 Core API `e53eeac2b8c9e4cf4d691eff146aa7c27bee55973105ea286789164303c92187`, Worker `91e60188fe041793640fbf10245a0cd2fd02ef201929d14ba9b0d485f2fa2ff3`, dan skrip smoke `47a725f404ac6e3a82fa26cdf40a596b20b8f31bd291f08438c7ed7900693a9f`.

**Smoke lulus** dengan biner beku pada PostgreSQL 17.12 loopback. Saat Windows menolak rename dump, arsip pending menyimpan marker SHA-256 sampai retry menerbitkan set. Pada cutoff, Worker membersihkan staging dan arsip pending yang terbukti milik generasinya, mempertahankan dump dan arsip kanonis dari generasi lain, serta menghapus staging yang tidak memiliki manifest jika tanggalnya dapat dibuktikan. Smoke juga mengonfirmasi umur 29/30/31, publikasi saat expiry terblokir, restore PostgreSQL dan bundle, serta satu event timing dengan nol kecocokan marker sintetis. [Smoke Worker](../../tests/contract/fixtures/f01-10/verify-worker-retention.py)

Penerimaan runtime masih mencakup penyimpanan log yang akan dipakai dan lifecycle cadangan terenkripsi di lokasi pemulihan. Terima entri log pada hari 2 dengan waktu kejadian hari 0 dan verifikasi penghapusan pada hari 30 dari kejadian. Buat cadangan terenkripsi pada hari 1 dan verifikasi penghapusan pada hari 31 berdasarkan waktu asli, termasuk penyimpanan pemulihan yang tercakup. Ulangi setelah retry dan verifikasi pemulihan cadangan yang masih aktif. [Data pilot](../../tests/contract/fixtures/f01-10/pilot.json) · [Skenario UAT 30 hari](../architecture/TEST-AND-UAT-PLAN.md#masa-simpan-data-operasional-pilot)

Penerimaan penuh menunggu kontrol retensi yang operasional, F01-07, keputusan O-14, akses unduhan privat, dan validasi klien yang terpasang. Bukti F01-05 dapat dipakai untuk langkah enkripsi dan pemulihan, kompatibilitas dasar serta pemilik jadwal.
