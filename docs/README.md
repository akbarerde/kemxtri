# Dokumentasi KEMXTRI

Paket ini menjabarkan blueprint KEMXTRI versi **1.1.0-draft.78**, 5 Desember 2026. Rilis pertama menghubungkan pesanan gelang, penjualan e-ticket bernama, penukaran di loket dan pemeriksaan gelang di gate. Alur keuangannya mencakup pembayaran, refund, setoran dan pencairan per Activity.

## Pilih dokumen sesuai pekerjaan

| Dokumen | Gunakan untuk |
| --- | --- |
| [BRD — kebutuhan bisnis](BRD.md) | Menilai masalah, pihak yang terlibat, batas pilot, delapan kebutuhan bisnis dan ukuran penerimaannya. |
| [PRD — kebutuhan produk](PRD.md) | Menemukan perjalanan pengguna, 23 kebutuhan fungsional dan dua kebutuhan nonfungsional, fase serta bukti per kebutuhan. |
| [Tugas implementasi](TASKS.md) | Memulai dari [kondisi monorepo](TASKS.md#kondisi-awal-monorepo), mengikuti [urutan migrasi](TASKS.md#urutan-migrasi) dan menjalankan 76 tugas dengan prasyarat, kriteria selesai, skenario UAT dan tindak lanjut rilis. |
| [Thread implementasi](IMPLEMENTATION-THREADS.md) | Membuka thread kerja dan review untuk setiap ID tugas. |
| [ERD — model data logis](ERD.md) | Membaca delapan diagram relasi serta batas keunikan untuk tenant, pesanan, identitas, gelang, hak, keuangan serta penjualan, stok dan retur POS. |
| [Kamus data](DATA-DICTIONARY.md) | Menelusuri 16 schema, arti data penting, tipe, satuan, scope serta siklus data. |
| [Aturan bisnis dan perhitungan](BUSINESS-RULES.md) | Memutus kasus tarif, kapasitas UID, pembatalan, penerbitan, refund, penggantian gelang, transaksi POS dan sengketa setelah koneksi pulih. |
| [Arsitektur solusi](ARCHITECTURE.md) | Mengidentifikasi klien, modul pemilik, batas transaksi, infrastruktur dan kewajiban worker. |
| [API dan integrasi](API-AND-INTEGRATIONS.md) | Meninjau rute usulan, operasi idempoten, event serta bukti kontrak Xendit, Biteship dan Resend. |
| [Keamanan dan privasi](SECURITY-AND-PRIVACY.md) | Menentukan izin, bukti loket, masa simpan identitas dan penundaan terkait sengketa. |
| [SOP operasional](STANDARD-OPERATING-PROCEDURES.md) | Menjalankan verifikasi, produksi, pengiriman, loket/gate, penutupan keuangan dan pemulihan layanan. |
| [Rencana uji dan UAT](TEST-AND-UAT-PLAN.md) | Menjalankan 134 skenario sumber beserta skenario tambahan dari wawancara, mengumpulkan bukti dan mengukur beban serta pemulihan di perangkat. |
| [Roadmap dan keputusan](ROADMAP-AND-DECISIONS.md) | Menelusuri sembilan fase, 11 keputusan wawancara lanjutan, 20 jawaban wawancara kesiapan implementasi, tindak lanjut per fase dan 13 ADR. |
| [Blueprint KEMXTRI](KEMXTRI.md) | Membaca redaksi sumber lengkap, termasuk 90 keputusan wawancara awal, contoh, status keputusan dan glosarium. |

## Cara menelusuri satu keputusan

Mulai dari kebutuhan bisnis (BR), ikuti kebutuhan fungsional (FR) atau nonfungsional (NFR), lalu buka UAT. Tautan pada tiap kebutuhan juga menuju bagian blueprint terkait. ID BR, FR, NFR dan UAT merupakan penomoran lokal paket ini.

| Pertanyaan | Dari tujuan ke aturan dan bukti |
| --- | --- |
| Bolehkah dua akun membeli untuk peserta yang sama dalam satu Activity? | [Penjualan tiket bernama](BRD.md#br-03) → [reservasi dan penerbitan](PRD.md#fr-11) → [keunikan identitas dalam ERD](ERD.md#constraint-yang-harus-bertahan-saat-transaksi-serentak). |
| Kapan kiriman 600 dan 400 gelang dapat dipakai di loket? | [Pesanan sampai stok layak](BRD.md#br-02) → [aktivasi satu pesanan](PRD.md#fr-09) → [UAT-035](TEST-AND-UAT-PLAN.md#uat-035). |
| Siapa lebih dulu menerima refund ketika dua tiket lunas bersamaan? | [Hak pengembalian](BRD.md#br-05) → [saldo dan prioritas](PRD.md#fr-18) → [UAT-130](TEST-AND-UAT-PLAN.md#uat-130). |
| Apa yang terjadi jika loket sudah mencatat penukaran tetapi perangkat belum mendapat jawaban? | [Keandalan pilot](BRD.md#br-07) → [pemulihan operasi](PRD.md#nfr-02) → [UAT-101](TEST-AND-UAT-PLAN.md#uat-101). |

## Batas pilot dan status keputusan

**Wawancara kesiapan implementasi selesai.** Seluruh 20 keputusan sudah dicatat. Core mencocokkan hasil operasi yang tertunda secara otomatis. Sengketa di lapangan ditinjau oleh supervisor yang berizin pada titik tindakan asal. Sembilan tindak lanjut di register mencantumkan usulan penanggung jawab dan tenggat menurut fase, termasuk pemilihan penyedia identitas, persetujuan nominal anggaran dan pengujian lapangan. Evaluasi domain hanya diperlukan jika ada rencana migrasi. [Hasil wawancara](ROADMAP-AND-DECISIONS.md#wawancara-kesiapan-implementasi) · [Tindak lanjut per fase](ROADMAP-AND-DECISIONS.md#tindak-lanjut-yang-masih-terbuka)

Pilot online selesai pada Fase 06 setelah alur fisik dan digital, keuangan, beban serta pemulihan diuji. Redemption mengikuti Fase 07, POS Fase 08, dan sinkronisasi offline serta operasi lanjutan Fase 09. Nama tabel/rute dan pembagian fase merupakan usulan implementasi. Penanggung jawab mencatat bukti kelayakan provider, hasil cetak dan uji lapangan sesuai register. Pilot memakai satu plafon Fase 01–06 yang nominalnya perlu disetujui sebelum pengeluaran pertama. [Anggaran pilot](BRD.md#anggaran-pilot) · [§20](KEMXTRI.md#20-infrastructure-and-deployment) · [§22](KEMXTRI.md#22-implementation-roadmap-and-acceptance-criteria) · [Register keputusan](ROADMAP-AND-DECISIONS.md)

Di antara 13 catatan arsitektur, dua berstatus *Accepted direction*, satu *Proposed baseline* dan sepuluh *Proposed*. Status tersebut dipertahankan dari blueprint. [Daftar ADR](ROADMAP-AND-DECISIONS.md#keputusan-arsitektur)

## Sumber dan pemeliharaan

Salinan acuan tersimpan dalam [KEMXTRI.md](KEMXTRI.md). SHA-256 berkas sumber adalah `9108AF0CD7AD3638A8A7A7880AA6A870EE5D9875BCAAA64FF9286A4A4227F859`. Jika aturan berubah, perbarui versi acuan, kebutuhan terkait, aturan/diagram yang terdampak dan kasus UAT yang menguji hasilnya. Untuk penggunaan istilah seperti Activity, Ticket Holder, credential dan entitlement, lihat [glosarium blueprint](KEMXTRI.md#25-glossary).
