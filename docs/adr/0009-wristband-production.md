# ADR 0009 · Persetujuan desain, UID dan paket produksi

| Status dalam blueprint | Tanggal baseline | Pemilik tindak lanjut usulan |
| --- | --- | --- |
| Proposed | 2026-12-05 | Studio, produksi dan Wristbands |

## Konteks

Barang fisik dan QR yang sudah dikirim sulit ditarik kembali. Tim harus mengetahui revisi mana yang disetujui dan unit mana yang boleh hidup.

## Keputusan dalam blueprint

Simpan revisi/preview dan hash immutable. Cadangkan kapasitas QR untuk semua item sebelum invoice. Bentuk unit persisten, lalu ekspor manifest dan CSV stabil. Perubahan tampilan perlu persetujuan organizer.

## Keputusan implementasi

Jawaban A pada pertanyaan 7 menetapkan satu rentang nomor cetak per item pesanan. Saat produksi dibagi, tiap batch memakai bagian dari rentang tersebut. Item lain boleh memakai kembali rentang nomor cetak yang sama. Nilai pindai QR gelang lengkap unik di seluruh KEMXTRI. Simpan bentuk kapital prefix yang telah ditampilkan pada pratinjau dan pertahankan lebar bagian angka pada ekspor. [Aturan penomoran](../business/BUSINESS-RULES.md#penomoran-gelang)

## Pilihan dan batas penerapan

O-07 masih memerlukan bukti uji pembangkitan UID, benturan kode akhir dan batas kapasitas saat beberapa checkout bersamaan. Untuk cacat di QC, pemakaian UID lama hanya sah setelah unit cacat dimusnahkan dan dicatat.

## Konsekuensi

Produksi dan pembatalan perlu guard yang sama. Reprint dan penggantian dalam pengiriman memiliki perlakuan UID berbeda. Dimensi cetak harus dibuktikan dengan fixture O-06.

## Validasi dan tindak lanjut

Cocokkan hasil cetak dengan preview, batas digit, nol depan, jumlah CSV dan keterbacaan QR. Uji retry ekspor, tabrakan ruang dan reprint.

[§12.2](../../KEMXTRI.md#122-order-flow) · [§12.3](../../KEMXTRI.md#123-design-editor-document-model) · [§12.4](../../KEMXTRI.md#124-number-and-uid-generation) · [§12.5](../../KEMXTRI.md#125-production-package-and-csv) · [§23.2](../../KEMXTRI.md#232-daftar-keputusan-terbuka) · [Register keputusan](../business/ROADMAP-AND-DECISIONS.md#keputusan-arsitektur)

[Indeks dokumen](../README.md) · [Sumber KEMXTRI 1.1.0-draft.78](../../KEMXTRI.md)
