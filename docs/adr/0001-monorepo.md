# ADR 0001 · Monorepo dengan aplikasi web dan native terpisah

| Status dalam blueprint | Tanggal baseline | Pemilik tindak lanjut usulan |
| --- | --- | --- |
| Accepted direction | 2026-12-05 | Engineering dan platform |

## Konteks

Aplikasi mempunyai sasaran rilis dan hak akses berbeda, tetapi memakai kontrak API, komponen dan konvensi yang berkaitan.

## Keputusan dalam blueprint

Tempatkan web di `apps/web`, native di `apps/native`, backend di `services/core` dan artefak bersama pada packages/contracts. Gunakan workspace pnpm dan Cargo dengan batas paket eksplisit.

## Pilihan dan batas penerapan

Pembagian klien menjadi workspace dalam satu repositori memungkinkan rilis per aplikasi. Pemisahan repositori akan memerlukan koordinasi versi kontrak lintas repositori.

## Konsekuensi

Perubahan lintas aplikasi dapat ditelusuri bersama. CI perlu menjalankan pemeriksaan terhadap aplikasi dan paket yang terdampak serta menguji hasil rilis Windows.

## Validasi dan tindak lanjut

Buktikan build dan pengujian per target, kontrak/SDK konsisten dan lingkungan lokal Fase 01 dapat direproduksi.

[§2](../../KEMXTRI.md#2-architecture-decisions) · [§5](../../KEMXTRI.md#5-monorepo-structure) · [§6.5](../../KEMXTRI.md#65-shared-package-rules) · [Register keputusan](../business/ROADMAP-AND-DECISIONS.md#keputusan-arsitektur)

[Indeks dokumen](../README.md) · [Sumber KEMXTRI 1.1.0-draft.78](../../KEMXTRI.md)
