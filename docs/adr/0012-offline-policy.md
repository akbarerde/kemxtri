# ADR 0012 · Operasi online pilot dan batas offline

| Status dalam blueprint | Tanggal baseline | Pemilik tindak lanjut usulan |
| --- | --- | --- |
| Proposed | 2026-12-05 | Operasi lapangan dan platform |

## Konteks

Dua perangkat terputus dapat mencoba memakai satu hak yang sama. Petugas membutuhkan satu keputusan yang dapat diterapkan di pintu.

## Keputusan dalam blueprint

Pilot loket/gate menunggu keputusan online Core. Respons belum sampai ditampilkan sebagai menunggu dan diminta kembali dengan ID semula. Operasi offline lanjutan mengikuti Fase 09 dan keputusan O-13.

## Pilihan dan batas penerapan

Sumber mengusulkan data assignment minimum, policy snapshot, antrean lokal, foreground sync dan rekonsiliasi. Pilihan yang dievaluasi pada Fase 09 mencakup persiapan saja, akses sementara ke zona tertentu, atau penjualan tunai terbatas.

## Keputusan implementasi

Pertanyaan 19 menetapkan persiapan saja. Saat terputus, perangkat terdaftar boleh menampilkan data minimum untuk petugas, Activity dan titik tugas yang penugasannya masih berlaku. Kasir boleh menyiapkan draf keranjang. Penyerahan gelang, akses venue/zona, pemakaian benefit, pembayaran termasuk tunai, dan retur menunggu konfirmasi online Core. [Aturan operasi offline](../business/BUSINESS-RULES.md#operasi-saat-koneksi-terputus-pada-fase-09)

Pertanyaan 20 menetapkan pencocokan otomatis oleh Core dengan ID operasi asal. Supervisor setempat memeriksa hasil yang disengketakan sesuai penugasan Activity dan titik terkait. Koreksi gate memerlukan izin pada gate check-in asal, alasan dan verifikasi bahwa peserta belum lewat. Catatan koreksi merujuk pada hasil asal. Kedua keputusan menutup O-13. [Rekonsiliasi dan sengketa](../business/BUSINESS-RULES.md#rekonsiliasi-dan-sengketa-setelah-koneksi-pulih)

## Konsekuensi

Jika jaringan putus, antrean fisik di loket dan gate harus menunggu. Draf POS tetap dapat dikerjakan tanpa mengalokasikan stok. Permintaan yang sudah dikirim dapat ditelusuri kembali dengan ID operasi asal, termasuk bila respons hilang sesudah Core mencatat hasil.

## Validasi dan tindak lanjut

Uji respons hilang sebelum/sesudah commit, beban serentak 1.500 peserta/30 menit dan pemulihan ≤5 menit dengan RPO 0 untuk hasil terkonfirmasi.

Untuk Fase 09, uji batas penugasan dan masa berlaku data lokal, persiapan keranjang, penahanan tindakan pada dua perangkat terputus, pencocokan hasil saat aplikasi dibuka kembali, sengketa lintas gate dan koreksi berulang. [Uji operasi offline](../architecture/TEST-AND-UAT-PLAN.md#operasi-saat-koneksi-terputus-pada-fase-09) · [Uji rekonsiliasi dan sengketa](../architecture/TEST-AND-UAT-PLAN.md#rekonsiliasi-dan-sengketa-setelah-koneksi-pulih)

[§18](../../KEMXTRI.md#18-offline-operations) · [§20](../../KEMXTRI.md#20-infrastructure-and-deployment) · [§22](../../KEMXTRI.md#22-implementation-roadmap-and-acceptance-criteria) · [§23.2](../../KEMXTRI.md#232-daftar-keputusan-terbuka) · [Register keputusan](../business/ROADMAP-AND-DECISIONS.md#keputusan-arsitektur)

[Indeks dokumen](../README.md) · [Sumber KEMXTRI 1.1.0-draft.78](../../KEMXTRI.md)
