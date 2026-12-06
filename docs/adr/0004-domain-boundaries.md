# ADR 0004 · Kepemilikan domain dan lapisan Core

| Status dalam blueprint | Tanggal baseline | Pemilik tindak lanjut usulan |
| --- | --- | --- |
| Proposed | 2026-12-05 | Engineering Core dan pemilik modul |

## Konteks

Akses langsung ke data modul lain membuat invariant sulit diuji dan mudah dilanggar saat operasi berlangsung bersamaan.

## Keputusan dalam blueprint

Domain memegang invariant, application memegang use case/port, infrastructure memasok adapter dan transport memetakan permintaan. Workflow mengorkestrasi antar-modul melalui antarmuka. Shared kernel menyimpan primitive stabil.

## Pilihan dan batas penerapan

Gunakan facade sinkron bila keputusan harus segera tersedia. Gunakan event berversi bagi efek lanjutan. Ekstraksi domain credential terpisah memerlukan ADR baru bila berkembang.

## Konsekuensi

Pemilik fitur jelas. Perjalanan loket dan gate memerlukan koordinasi Ticketing, Wristbands dan Access tanpa siklus dependensi.

## Validasi dan tindak lanjut

Uji aturan domain, kontrak antar-modul, persaingan dua perintah dan boundary akses schema masing-masing.

[§7](../../KEMXTRI.md#7-core-services-and-clean-architecture) · [§7.3](../../KEMXTRI.md#73-shared-kernel-platform-and-workflows) · [§8](../../KEMXTRI.md#8-business-modules-and-boundaries) · [§14.1](../../KEMXTRI.md#141-database-ownership) · [Register keputusan](../business/ROADMAP-AND-DECISIONS.md#keputusan-arsitektur)

[Indeks dokumen](../README.md) · [Sumber KEMXTRI 1.1.0-draft.78](../../KEMXTRI.md)
