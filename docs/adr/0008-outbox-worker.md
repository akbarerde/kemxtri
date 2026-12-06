# ADR 0008 · Transactional outbox, worker dan idempotensi

| Status dalam blueprint | Tanggal baseline | Pemilik tindak lanjut usulan |
| --- | --- | --- |
| Proposed | 2026-12-05 | Engineering Core dan platform |

## Konteks

Konfirmasi bayar, ekspor, email, aktivasi dan refund dapat diproses ulang ketika provider lambat atau worker berhenti.

## Keputusan dalam blueprint

Tulis state lokal dan outbox di transaksi yang sama. Jalankan consumer idempoten dengan inbox/deduplikasi, job lease, retry, backoff dan replay terkontrol. Lakukan panggilan jaringan di luar transaksi database.

## Pilihan dan batas penerapan

Gunakan interface sinkron untuk pemeriksaan yang memerlukan hasil langsung. Untuk efek di luar database, simpan pekerjaan durable serta rekonsiliasi dengan referensi stabil.

## Konsekuensi

Satu event dapat disampaikan lebih dari sekali. Setiap efek harus memiliki kunci bisnis atau referensi yang dapat dicocokkan.

## Validasi dan tindak lanjut

Simulasikan crash sebelum/sesudah call provider, ulangi event lama sesudah item batal dan cocokkan hasil pemenuhan serta refund.

[Bukti PostgreSQL, Worker, dan replay klien F01-08](../evidence/F01-08-RELIABILITY-EVIDENCE.md)

[§12.5](../../KEMXTRI.md#125-production-package-and-csv) · [§15.2](../../KEMXTRI.md#152-contract-management) · [§17](../../KEMXTRI.md#17-events-workflows-and-reliability) · [Register keputusan](../business/ROADMAP-AND-DECISIONS.md#keputusan-arsitektur)

[Indeks dokumen](../README.md) · [Sumber KEMXTRI 1.1.0-draft.78](../../KEMXTRI.md)
