# ADR 0007 · REST, OpenAPI dan SDK terbangkit

| Status dalam blueprint | Tanggal baseline | Pemilik tindak lanjut usulan |
| --- | --- | --- |
| Proposed | 2026-12-05 | Engineering API dan aplikasi |

## Konteks

Main, Organizer, Team dan aplikasi Windows memerlukan format payload, error dan hasil retry yang konsisten.

## Keputusan dalam blueprint

Usulkan REST berversi dengan OpenAPI code-first dari Rust, snapshot kontrak, generator TypeScript dan pemeriksaan drift di CI. Kontrak event lintas consumer berversi terpisah.

## Pilihan dan batas penerapan

Frontend web dapat memakai proxy same-origin. Native memakai base HTTPS terkonfigurasi. Utoipa atau generator setara perlu dipilih dan diuji.

## Konsekuensi

Perubahan kontrak perlu pemeriksaan kompatibilitas dan pembaruan SDK. Error dan idempotency key dapat diproses konsisten oleh tiap klien.

## Validasi dan tindak lanjut

Uji schema response, perubahan breaking, payload berbeda memakai key yang sama dan representasi error tanpa detail internal.

[§15.1](../../KEMXTRI.md#151-http-conventions) · [§15.2](../../KEMXTRI.md#152-contract-management) · [§21](../../KEMXTRI.md#21-development-conventions-and-testing) · [Register keputusan](../business/ROADMAP-AND-DECISIONS.md#keputusan-arsitektur)

[Indeks dokumen](../README.md) · [Sumber KEMXTRI 1.1.0-draft.78](../../KEMXTRI.md)
