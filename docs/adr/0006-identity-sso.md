# ADR 0006 · SSO, login native dan otorisasi

| Status dalam blueprint | Tanggal baseline | Pemilik tindak lanjut usulan |
| --- | --- | --- |
| Proposed | 2026-12-05 | Identity dan keamanan |

## Konteks

Satu akun mengakses aplikasi web dan Windows dengan izin efektif serta assignment yang berbeda per organizer.

## Keputusan dalam blueprint

Pusatkan identitas. Gunakan pola OAuth/OIDC teruji, cookie sesi web host-only dan login native melalui browser sistem dengan PKCE. Wajibkan MFA untuk seluruh staf Console/Studio dan izin organizer ke rekening/payout.

## Keputusan implementasi

Jawaban A pada pertanyaan 2 semula menetapkan layanan OpenID Connect (OIDC) terkelola. Pada 5 Desember 2026 pengguna menggantinya: login web dan Windows selama pilot memakai IdP OIDC yang di-host sendiri pada Hostinger VPS KVM 2 dengan data di Indonesia. Zitadel Cloud tidak dipilih. KEMXTRI mengoperasikan layanan login, termasuk TLS, SMTP, backup dan restore, pemantauan serta pembaruan. Core tetap memeriksa membership, peran dan izin per Activity. [Rancangan IdP self-hosted](../reference/f01-06/SELF-HOSTED-IDP.md)

| Aplikasi | Kapan pengguna harus login ulang |
| --- | --- |
| Main | Ketika mencapai 7 hari sejak login pembeli. |
| Organizer, Team, Console dan Studio | Ketika mencapai 8 jam sejak login atau 30 menit sejak aktivitas pengguna terakhir, mana yang tercapai lebih dahulu. Aktivitas selama sesi tidak memperpanjang batas 8 jam. |

Jawaban A pada pertanyaan 3 menetapkan MFA berbasis passkey dengan PIN atau biometrik untuk seluruh staf Console/Studio dan pengguna organizer yang dapat mengubah rekening tujuan atau mengajukan pencairan. Pengguna mendaftarkan passkey cadangan pada perangkat lain atau kunci keamanan. Jika seluruh faktor hilang, petugas KEMXTRI memverifikasi pemilik akun dan mencabut sesi serta faktor lama. Akses sensitif dapat dibuka kembali setelah pengguna mendaftarkan MFA baru sesuai kebijakan tersebut. [Kebijakan MFA dan pemulihan](../security/SECURITY-AND-PRIVACY.md#mfa-dan-pemulihan-akses)

## Pilihan dan batas penerapan

Email/password dan Google tersedia untuk akun. Usul perangkat lunak IdP adalah Zitadel self-hosted. Ketersediaan lokasi Indonesia pada saat setup, lokasi backup penyedia VPS, instalasi dan verifikasi konfigurasinya masih menjadi tindak lanjut O-05. Atas keputusan pengguna pada 6 Desember 2026, acceptance di instans nyata dipindah dari F01-06 ke gerbang [G-VPS](../business/TASKS.md#g-vps), yang wajib lulus sebelum cutover atau pilot dan sebelum deploy produksi apa pun.

## Konsekuensi

Callback dan sesi perlu isolasi per aplikasi. Keanggotaan serta approval organizer harus diperiksa setelah login dan pada tindakan yang dilindungi.

## Validasi dan tindak lanjut

Uji redirect allowlist, rotasi dan pencabutan sesi, penolakan MFA yang belum terpenuhi serta izin dua organizer milik satu akun.

[§9.1](../../KEMXTRI.md#91-identity-model) · [§9.2](../../KEMXTRI.md#92-authorization) · [§9.3](../../KEMXTRI.md#93-login-and-sso) · [§23.2](../../KEMXTRI.md#232-daftar-keputusan-terbuka) · [Register keputusan](../business/ROADMAP-AND-DECISIONS.md#keputusan-arsitektur)

[Indeks dokumen](../README.md) · [Sumber KEMXTRI 1.1.0-draft.78](../../KEMXTRI.md)
