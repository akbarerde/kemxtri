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

Pergantian penerima atau alokasi membatalkan challenge aktif. Unit ber-QR yang dicabut tetap tertolak meski batch aktif.

## Validasi dan tindak lanjut

Uji kiriman 600+400, ganti penerima, kode kedaluwarsa, resend, permintaan serentak hingga satu konfirmasi, serta item batal yang tetap dicabut.

[§12.6](../KEMXTRI.md#126-independent-state-machines) · [§12.7](../KEMXTRI.md#127-receipt-confirmation-and-batch-activation) · [§16.3](../KEMXTRI.md#163-resend) · [Register keputusan](../ROADMAP-AND-DECISIONS.md#keputusan-arsitektur)

[Indeks dokumen](../README.md) · [Sumber KEMXTRI 1.1.0-draft.78](../KEMXTRI.md)
