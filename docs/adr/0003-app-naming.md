# ADR 0003 · Nama aplikasi dan peruntukan

| Status dalam blueprint | Tanggal baseline | Pemilik tindak lanjut usulan |
| --- | --- | --- |
| Proposed baseline | 2026-12-05 | Produk dan platform |

## Konteks

Audiens publik, pengelola organizer, petugas lapangan, verifikasi dan produksi memiliki kebutuhan akses berbeda.

## Keputusan dalam blueprint

Gunakan Main, Auth, Organizer, Team, Console, Studio dan Core sebagai baseline nama. Pertahankan host awal `kemxtri.com`, `auth.kemxtri.com`, `app.kemxtri.com` dan `pwa.kemxtri.com`.

## Keputusan implementasi

Jawaban A pada pertanyaan 1 wawancara kesiapan implementasi menetapkan nama internal `main` dan direktori `apps/web/main` untuk aplikasi publik. O-01 ditutup. Aplikasi ini melayani katalog Activity, pembelian, e-ticket dan refund.

Jawaban A pada pertanyaan 6 menetapkan pembagian tugas produksi dan menutup O-03. Console menangani peninjauan pesanan dan pemantauan pengiriman. Studio menangani persiapan, pencetakan dan pemeriksaan fisik. Petugas QC berizin yang berbeda dari operator cetak batch meluluskan hasil di Studio. Tim pemenuhan menggunakan hasil tersebut di Console. [FR-07](../business/PRD.md#fr-07)

## Pilihan dan batas penerapan

Host alternatif bermerek organizer/team disebut dalam blueprint. Evaluasi migrasi bila ada kebutuhan branding yang nyata.

## Konsekuensi

Gunakan `main` saat menyiapkan struktur aplikasi publik dan saat merujuknya dalam dokumentasi. Perubahan domain branding mengikuti O-02.

## Validasi dan tindak lanjut

Cocokkan target login dan scope dengan aplikasi. Uji otorisasi pelulus di Studio serta ketersediaan hasil QC di Console sebelum pilot produksi. [Uji kelulusan QC](../architecture/TEST-AND-UAT-PLAN.md#kelulusan-qc-batch)

[§2](../../KEMXTRI.md#2-architecture-decisions) · [§3](../../KEMXTRI.md#3-application-ecosystem) · [§23.2](../../KEMXTRI.md#232-daftar-keputusan-terbuka) · [Register keputusan](../business/ROADMAP-AND-DECISIONS.md#keputusan-arsitektur)

[Indeks dokumen](../README.md) · [Sumber KEMXTRI 1.1.0-draft.78](../../KEMXTRI.md)
