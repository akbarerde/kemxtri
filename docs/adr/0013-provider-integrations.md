# ADR 0013 · Adapter Xendit, Biteship dan Resend

| Status dalam blueprint | Tanggal baseline | Pemilik tindak lanjut usulan |
| --- | --- | --- |
| Proposed | 2026-12-05 | Integrasi, keuangan dan fulfillment |

## Konteks

Provider memiliki konsep keberhasilan, referensi, notifikasi dan waktu pemrosesan yang berbeda.

## Keputusan dalam blueprint

Letakkan adapter pembayaran pada Payments, kurir pada Fulfillment dan email pada Notifications. Core memvalidasi webhook dan menyimpan penerimaan durable. Simpan referensi stabil serta rekonsiliasi hasil tak pasti.

## Pilihan dan batas penerapan

Kontrak per produk, versi, kanal, settlement, cara autentikasi dan dukungan sandbox memerlukan validasi O-10/O-16. Kelayakan kanal tunggal dan rombongan dibuktikan terpisah.

## Konsekuensi

Pencairan dan pengembalian memerlukan pencocokan transaksi per Activity. Tracking tidak memicu aktivasi. Email tertunda mengikuti aturan challenge dan deduplikasi.

## Validasi dan tindak lanjut

Uji notifikasi duplikat/terbalik, dua pembayaran berbeda, beberapa refund per pembayaran pada hari berbeda, retry booking dan send ulang challenge.

[§16](../../KEMXTRI.md#16-external-integrations) · [§16.1](../../KEMXTRI.md#161-xendit) · [§16.2](../../KEMXTRI.md#162-biteship) · [§16.3](../../KEMXTRI.md#163-resend) · [§16.4](../../KEMXTRI.md#164-webhooks) · [§23.2](../../KEMXTRI.md#232-daftar-keputusan-terbuka) · [Register keputusan](../business/ROADMAP-AND-DECISIONS.md#keputusan-arsitektur)

[Indeks dokumen](../README.md) · [Sumber KEMXTRI 1.1.0-draft.78](../../KEMXTRI.md)
