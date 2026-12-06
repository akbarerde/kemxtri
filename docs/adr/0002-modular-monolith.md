# ADR 0002 · Multi-Crate Modular Monolith

| Status dalam blueprint | Tanggal baseline | Pemilik tindak lanjut usulan |
| --- | --- | --- |
| Accepted direction | 2026-12-05 | Engineering Core |

## Konteks

Checkout, otorisasi, produksi dan akses membutuhkan konsistensi lintas fungsi sekaligus kepemilikan domain yang jelas.

## Keputusan dalam blueprint

Jalankan satu backend logis dengan crate per modul bisnis. Pisahkan proses API Axum dan worker. Keduanya memakai library domain yang sama. Komunikasi lokal melalui application interface dan event.

## Pilihan dan batas penerapan

Microservices, Kafka dan Kubernetes tercantum sebagai kemungkinan bila skala atau kebutuhan berikutnya mendukung keputusan tersendiri.

## Konsekuensi

Transaksi kritis dapat dikoordinasikan dalam PostgreSQL dan worker dapat diskalakan sendiri. Perubahan modul memerlukan disiplin dependensi crate dan migrasi bersama.

## Validasi dan tindak lanjut

Uji satu alur lintas modul, pemulihan worker, serta tidak adanya ketergantungan crate melingkar.

[§2](../../KEMXTRI.md#2-architecture-decisions) · [§7.1](../../KEMXTRI.md#71-runtime-composition) · [§7.3](../../KEMXTRI.md#73-shared-kernel-platform-and-workflows) · [§17](../../KEMXTRI.md#17-events-workflows-and-reliability) · [Register keputusan](../business/ROADMAP-AND-DECISIONS.md#keputusan-arsitektur)

[Indeks dokumen](../README.md) · [Sumber KEMXTRI 1.1.0-draft.78](../../KEMXTRI.md)
