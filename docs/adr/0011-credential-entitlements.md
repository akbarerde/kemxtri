# ADR 0011 · Registry credential dan hak pada tiket

| Status dalam blueprint | Tanggal baseline | Pemilik tindak lanjut usulan |
| --- | --- | --- |
| Proposed | 2026-12-05 | Ticketing, Wristbands dan Access |

## Konteks

Satu orang dapat mengganti gelang tanpa mendapat hak masuk tambahan. Loket dan gate mengambil keputusan yang berbeda.

## Keputusan dalam blueprint

Ticketing memiliki e-ticket per pemegang dan penukaran awal. Access memiliki credential, binding dan hak masuk/zona. Gelang QR aktif dan terikat merujuk pada tiket semula. Redemption memiliki entitlement benefit.

## Pilihan dan batas penerapan

Model konseptual entitlement dapat digunakan lintas fitur. Simpan grant akses, konsumsi benefit dan transaksi POS di domain pemiliknya.

## Konsekuensi

Pemakaian, check-in dan sisa kuota bertahan setelah penggantian. Riwayat binding harus dapat ditelusuri. Nomor identitas lengkap dikelola sesuai tujuan dan tenggat.

## Validasi dan tindak lanjut

Uji dua akun untuk satu identitas, dua loket untuk satu tiket, dua gate untuk satu hak, serta penggantian setelah pemakaian kuota zona.

[§13.1](../../KEMXTRI.md#131-common-credential-and-entitlement-model) · [§13.2](../../KEMXTRI.md#132-ticket-marketplace) · [§13.4](../../KEMXTRI.md#134-redemption) · [§13.5](../../KEMXTRI.md#135-gate-access) · [§14.1](../../KEMXTRI.md#141-database-ownership) · [Register keputusan](../business/ROADMAP-AND-DECISIONS.md#keputusan-arsitektur)

[Indeks dokumen](../README.md) · [Sumber KEMXTRI 1.1.0-draft.78](../../KEMXTRI.md)
