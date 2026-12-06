# ADR 0005 · PostgreSQL, schema domain dan isolasi tenant

| Status dalam blueprint | Tanggal baseline | Pemilik tindak lanjut usulan |
| --- | --- | --- |
| Proposed | 2026-12-05 | Engineering data dan Core |

## Konteks

Satu pengguna dapat mengelola beberapa organizer. Klaim peserta, stok, grant dan saldo harus benar ketika permintaan bersaing.

## Keputusan dalam blueprint

Gunakan PostgreSQL/SQLx dengan schema per domain. Scope data milik tenant dapat ditelusuri ke organizer dan Activity. Gunakan constraint, transaksi dan otorisasi aplikasi. Reporting membaca proyeksi.

## Pilihan dan batas penerapan

RLS dapat menambah perlindungan setelah konteks transaksi dan pool terbukti aman. Foreign key lintas schema dipertimbangkan untuk relasi stabil yang disepakati.

## Konsekuensi

Keputusan akses dan keuangan menggunakan state otoritatif. Migrasi lintas modul serta perubahan historis memerlukan koordinasi.

## Validasi dan tindak lanjut

Uji lintas tenant, uniqueness klaim aktif dan binding, persaingan pencairan, rollback/restore serta RLS bila digunakan.

[§9.1](../../KEMXTRI.md#91-identity-model) · [§14.1](../../KEMXTRI.md#141-database-ownership) · [§14.2](../../KEMXTRI.md#142-conventions) · [§14.3](../../KEMXTRI.md#143-data-isolation-and-read-models) · [Register keputusan](../business/ROADMAP-AND-DECISIONS.md#keputusan-arsitektur)

[Indeks dokumen](../README.md) · [Sumber KEMXTRI 1.1.0-draft.78](../../KEMXTRI.md)
