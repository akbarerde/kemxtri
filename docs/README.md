# Dokumentasi KEMXTRI

Paket ini menjabarkan blueprint KEMXTRI versi **1.1.0-draft.78**, 5 Desember 2026. Rilis pertama menghubungkan pesanan gelang, penjualan e-ticket bernama, penukaran di loket dan pemeriksaan gelang di gate. Alur keuangannya mencakup pembayaran, refund, setoran dan pencairan per Activity.

Dokumen dikelompokkan sesuai [KEMXTRI.md §5.1](../KEMXTRI.md#51-master-project-tree): `architecture/`, `business/`, `database/`, `security/`, `runbooks/` dan `adr/`, ditambah `evidence/` (bukti tugas), `fixtures/` dan `reference/` (acuan bukti). Peta jalur lama ke baru untuk cabang yang dibuat sebelum restrukturisasi R-01 ada di [R-01-PATH-MAP](architecture/R-01-PATH-MAP.md); dokumen tugas baru `F0x-*.md` ditempatkan di `evidence/`.

## Pilih dokumen sesuai pekerjaan

| Dokumen | Gunakan untuk |
| --- | --- |
| [BRD — kebutuhan bisnis](business/BRD.md) | Menilai masalah, pihak yang terlibat, batas pilot, delapan kebutuhan bisnis dan ukuran penerimaannya. |
| [PRD — kebutuhan produk](business/PRD.md) | Menemukan perjalanan pengguna, 23 kebutuhan fungsional dan dua kebutuhan nonfungsional, fase serta bukti per kebutuhan. |
| [Tugas implementasi](business/TASKS.md) | Memulai dari [kondisi monorepo](business/TASKS.md#kondisi-awal-monorepo), mengikuti [urutan migrasi](business/TASKS.md#urutan-migrasi) dan menjalankan 76 tugas dengan prasyarat, kriteria selesai, skenario UAT dan tindak lanjut rilis. |
| [Thread implementasi](business/IMPLEMENTATION-THREADS.md) | Membuka thread kerja dan review untuk setiap ID tugas. |
| [ERD — model data logis](database/ERD.md) | Membaca delapan diagram relasi serta batas keunikan untuk tenant, pesanan, identitas, gelang, hak, keuangan serta penjualan, stok dan retur POS. |
| [Kamus data](database/DATA-DICTIONARY.md) | Menelusuri 16 schema, arti data penting, tipe, satuan, scope serta siklus data. |
| [Aturan bisnis dan perhitungan](business/BUSINESS-RULES.md) | Memutus kasus tarif, kapasitas UID, pembatalan, penerbitan, refund, penggantian gelang, transaksi POS dan sengketa setelah koneksi pulih. |
| [Arsitektur solusi](architecture/ARCHITECTURE.md) | Mengidentifikasi klien, modul pemilik, batas transaksi, infrastruktur dan kewajiban worker. |
| [API dan integrasi](architecture/API-AND-INTEGRATIONS.md) | Meninjau rute usulan, operasi idempoten, event serta bukti kontrak Xendit, Biteship dan Resend. |
| [Keamanan dan privasi](security/SECURITY-AND-PRIVACY.md) | Menentukan izin, bukti loket, masa simpan identitas dan penundaan terkait sengketa. |
| [SOP operasional](runbooks/STANDARD-OPERATING-PROCEDURES.md) | Menjalankan verifikasi, produksi, pengiriman, loket/gate, penutupan keuangan dan pemulihan layanan. |
| [Rencana uji dan UAT](architecture/TEST-AND-UAT-PLAN.md) | Menjalankan 134 skenario sumber beserta skenario tambahan dari wawancara, mengumpulkan bukti dan mengukur beban serta pemulihan di perangkat. |
| [Roadmap dan keputusan](business/ROADMAP-AND-DECISIONS.md) | Menelusuri sembilan fase, 11 keputusan wawancara lanjutan, 20 jawaban wawancara kesiapan implementasi, tindak lanjut per fase dan 14 ADR. |
| [Blueprint KEMXTRI](../KEMXTRI.md) | Membaca redaksi sumber lengkap, termasuk 90 keputusan wawancara awal, contoh, status keputusan dan glosarium. |
| [Peta jalur R-01](architecture/R-01-PATH-MAP.md) | Me-rebase cabang lama: awalan path, nama crate/package dan perintah lama ke baru. |
| [Runbook produksi](runbooks/PRODUCTION-DEPLOYMENT.md), [go-live](runbooks/GO-LIVE.md), [penyedia identitas](runbooks/IDENTITY-PROVIDER.md) | Men-deploy, memulihkan dan memindahkan data ke server. |

## Cara menelusuri satu keputusan

Mulai dari kebutuhan bisnis (BR), ikuti kebutuhan fungsional (FR) atau nonfungsional (NFR), lalu buka UAT. Tautan pada tiap kebutuhan juga menuju bagian blueprint terkait. ID BR, FR, NFR dan UAT merupakan penomoran lokal paket ini.

| Pertanyaan | Dari tujuan ke aturan dan bukti |
| --- | --- |
| Bolehkah dua akun membeli untuk peserta yang sama dalam satu Activity? | [Penjualan tiket bernama](business/BRD.md#br-03) → [reservasi dan penerbitan](business/PRD.md#fr-11) → [keunikan identitas dalam ERD](database/ERD.md#constraint-yang-harus-bertahan-saat-transaksi-serentak). |
| Kapan kiriman 600 dan 400 gelang dapat dipakai di loket? | [Pesanan sampai stok layak](business/BRD.md#br-02) → [aktivasi satu pesanan](business/PRD.md#fr-09) → [UAT-035](architecture/TEST-AND-UAT-PLAN.md#uat-035). |
| Siapa lebih dulu menerima refund ketika dua tiket lunas bersamaan? | [Hak pengembalian](business/BRD.md#br-05) → [saldo dan prioritas](business/PRD.md#fr-18) → [UAT-130](architecture/TEST-AND-UAT-PLAN.md#uat-130). |
| Apa yang terjadi jika loket sudah mencatat penukaran tetapi perangkat belum mendapat jawaban? | [Keandalan pilot](business/BRD.md#br-07) → [pemulihan operasi](business/PRD.md#nfr-02) → [UAT-101](architecture/TEST-AND-UAT-PLAN.md#uat-101). |

## Batas pilot dan status keputusan

**Wawancara kesiapan implementasi selesai.** Seluruh 20 keputusan sudah dicatat. Core mencocokkan hasil operasi yang tertunda secara otomatis. Sengketa di lapangan ditinjau oleh supervisor yang berizin pada titik tindakan asal. Sembilan tindak lanjut di register mencantumkan usulan penanggung jawab dan tenggat menurut fase, termasuk pemilihan penyedia identitas, persetujuan nominal anggaran dan pengujian lapangan. Evaluasi domain hanya diperlukan jika ada rencana migrasi. [Hasil wawancara](business/ROADMAP-AND-DECISIONS.md#wawancara-kesiapan-implementasi) · [Tindak lanjut per fase](business/ROADMAP-AND-DECISIONS.md#tindak-lanjut-yang-masih-terbuka)

Pilot online selesai pada Fase 06 setelah alur fisik dan digital, keuangan, beban serta pemulihan diuji. Redemption mengikuti Fase 07, POS Fase 08, dan sinkronisasi offline serta operasi lanjutan Fase 09. Nama tabel/rute dan pembagian fase merupakan usulan implementasi. Penanggung jawab mencatat bukti kelayakan provider, hasil cetak dan uji lapangan sesuai register. Pilot memakai satu plafon Fase 01–06 yang nominalnya perlu disetujui sebelum pengeluaran pertama. [Anggaran pilot](business/BRD.md#anggaran-pilot) · [§20](../KEMXTRI.md#20-infrastructure-and-deployment) · [§22](../KEMXTRI.md#22-implementation-roadmap-and-acceptance-criteria) · [Register keputusan](business/ROADMAP-AND-DECISIONS.md)

Di antara 14 catatan arsitektur, satu berstatus *Accepted* (0014, layout repositori R-01), dua *Accepted direction*, satu *Proposed baseline* dan sepuluh *Proposed*. Status tersebut dipertahankan dari blueprint. [Daftar ADR](business/ROADMAP-AND-DECISIONS.md#keputusan-arsitektur)

## Sumber dan pemeliharaan

Salinan acuan tersimpan dalam [KEMXTRI.md](../KEMXTRI.md). SHA-256 berkas sumber adalah `5301B2F6CD9326A4699FF6D0F749699693423EA9A8ACDB6F1EAD2883B782D2EC`. Jika aturan berubah, perbarui versi acuan, kebutuhan terkait, aturan/diagram yang terdampak dan kasus UAT yang menguji hasilnya. Untuk penggunaan istilah seperti Activity, Ticket Holder, credential dan entitlement, lihat [glosarium blueprint](../KEMXTRI.md#25-glossary).
