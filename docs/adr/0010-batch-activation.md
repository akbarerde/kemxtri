# ADR 0010 · Konfirmasi penerimaan pesanan dan aktivasi batch

| Status dalam blueprint | Tanggal baseline | Pemilik tindak lanjut usulan |
| --- | --- | --- |
| Proposed | 2026-12-05 | Fulfillment, Wristbands dan operasi organizer |

## Konteks

Satu pesanan dapat dibagi ke beberapa kiriman. Tracking kurir sendiri belum membuktikan seluruh item layak dipakai.

## Keputusan dalam blueprint

Satu penerima ditunjuk per pesanan dengan izin Activity. Setelah seluruh jumlah layak terpenuhi, kirim challenge enam digit ke email terverifikasi penerima dan aktifkan batch yang layak dalam satu transaksi konfirmasi.

## Pilihan dan batas penerapan

Catat penerimaan per kiriman untuk bukti parsial. Keputusan aktivasi memakai seluruh item yang masih dipesan setelah pembatalan.

## Konsekuensi

Pergantian penerima atau alokasi membatalkan challenge aktif, kecuali perubahan yang hanya menyangkut unit pengganti kerusakan penyimpanan ([F04-08](#pengganti-kerusakan-penyimpanan-f04-08)). Unit ber-QR yang dicabut tetap tertolak meski batch aktif.

## Pengganti kerusakan penyimpanan (F04-08)

Keputusan pengguna 6 Desember 2026 (opsi A), diteruskan koordinator rilis. Pengganti untuk gelang yang rusak di penyimpanan organizer mempunyai jalur aktivasi sendiri di luar challenge pesanan:

- Pengganti yang tiba sesudah penerimaan pesanan asal dikonfirmasi langsung aktif begitu petugas berizin pada Activity mencatatnya diterima dalam kondisi layak. Tidak ada kode enam digit baru.
- Pengganti yang tiba sebelum konfirmasi tetap belum aktif dan menjadi aktif sesudah konfirmasi pesanan asal tersimpan.
- Setiap aktivasi tercatat di audit beserta pelaku, waktu, pesanan dan unitnya.
- Jalur ini hanya berlaku bagi pengganti berpenanda yang diterima dari alokasi kiriman tersimpan, lolos QC dan berada di batch tersendiri. Core memeriksa izin pelaku saat pencatatan dan saat pengulangan. Unit dan batch yang dicabut tetap tertolak. Pada pelepasan, unit dari batch yang dicabut dikeluarkan dan ditangani terpisah, tanpa menggagalkan konfirmasi pesanan asal.

Konsekuensinya, pengaman jalur sesudah konfirmasi adalah izin efektif petugas dan audit, tanpa pemeriksaan kode di email.

**Pengecualian challenge.** Instruksi koordinator rilis 6 Desember 2026, bukan keputusan pengguna langsung, agar pengganti tidak menahan pesanan asal: perubahan yang hanya menyangkut unit pengganti kerusakan penyimpanan, termasuk alokasi kirimannya serta pencabutan batch atau UID pengganti, tidak membatalkan kode konfirmasi pesanan asal yang sudah terbit. Pergantian penerima dan perubahan alokasi yang juga menyangkut unit pesanan asal tetap membatalkannya. Laporan rusak di penyimpanan atas unit asal bukan perubahan alokasi dan kode tetap berlaku.

Salinan acuan [§12.7](../../KEMXTRI.md#127-receipt-confirmation-and-batch-activation) belum memuat bagian F04-08 ini. [Daftar keputusan](../business/ROADMAP-AND-DECISIONS.md#keputusan-produk-saat-implementasi)

## Validasi dan tindak lanjut

Uji kiriman 600+400, ganti penerima, kode kedaluwarsa, resend, permintaan serentak hingga satu konfirmasi, serta item batal yang tetap dicabut. Untuk pengganti kerusakan penyimpanan, uji kedatangan sebelum dan sesudah konfirmasi, petugas tanpa izin, pengulangan pencatatan dan satu audit per aktivasi. Pastikan juga kode yang sudah terbit tetap berlaku sesudah perubahan khusus pengganti.

[§12.6](../../KEMXTRI.md#126-independent-state-machines) · [§12.7](../../KEMXTRI.md#127-receipt-confirmation-and-batch-activation) · [§16.3](../../KEMXTRI.md#163-resend) · [Register keputusan](../business/ROADMAP-AND-DECISIONS.md#keputusan-arsitektur)

[Indeks dokumen](../README.md) · [Sumber KEMXTRI 1.1.0-draft.78](../../KEMXTRI.md)
