# Thread implementasi KEMXTRI

Setiap tugas mempunyai satu thread T3 Code dengan model Sol 6.2 dan reasoning High. Tautan tugas membuka kriteria penerimaan di backlog. Tautan thread membuka pekerjaan beserta hasil pengujian dan review di lingkungan T3 proyek.

Setiap branch tugas mengikuti pola `impl/f01-02`. Saat prasyarat telah masuk ke `master` lokal, branch tugas disinkronkan sebelum integrasi. Persiapan dengan fixture sintetis dapat berjalan lebih awal. Thread ditandai selesai di T3 setelah review lulus, bukti penerimaan tersedia dan commit sudah masuk ke `master`. [Panduan penggunaan backlog](TASKS.md#cara-memakai-daftar-ini)

## Fase 01 · Fondasi

| Tugas | Thread |
| --- | --- |
| [F01-01](TASKS.md#f01-01) | [F01-01 · Setujui plafon pilot sebelum pengeluaran pertama](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:5e0ed1981945ed315032536f904d0edfdadaa7a3e728b2e330750885023bc50d) |
| [F01-02](TASKS.md#f01-02) | [F01-02 · Migrasikan workspace dan jalur build dari Hub ke Core](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:80ed5de2713ee1c3b1996dc41cf205e3fbe3089d926107a4efe0afbb525cd672) |
| [F01-03](TASKS.md#f01-03) | [F01-03 · Migrasikan data Hub dan terapkan isolasi tenant serta audit](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:6f8e11cd49af7ebdb1936a959b277b555cd1ff4157e3fb6ced8e5c875474fd79) |
| [F01-04](TASKS.md#f01-04) | [F01-04 · Tambahkan kontrak Core dan SDK sambil menjaga klien RPC](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:981826fa5e5b1f653f6078694aa74a9a3ec9183a600a7e725755d3fd67b0649b) |
| [F01-05](TASKS.md#f01-05) | [F01-05 · Alihkan deployment, backup dan pemantauan per layanan](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:dba6e44eb917797eca014fb0a3b553f7bbdd496ce24fc995848e39656d12387f) |
| [F01-06](TASKS.md#f01-06) | [F01-06 · Tautkan akun lama ke OIDC dan migrasikan sesi per aplikasi](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:c1bede8a8945e5a4dd5eb812da1c75c7445699ebdd2a97eecf6683fdbf2a7d96) |
| [F01-07](TASKS.md#f01-07) | [F01-07 · Petakan peran lama ke izin efektif dan MFA](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:72f19219b4f4955127e0ea0229e3d6c927a02eb31436692b8062674fc317c30d) |
| [F01-08](TASKS.md#f01-08) | [F01-08 · Perluas idempotensi RPC dan pindahkan pekerjaan tahan gangguan ke Worker](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:6c2d7c2708fd81a9481a3db0332a3f6b079cafaf93c82b95c0e8e637368ffaa5) |
| [F01-09](TASKS.md#f01-09) | [F01-09 · Satukan pengiriman Resend yang ada di jalur notifikasi](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:e1b8c254491c065670410c2251449915d24ae1c05c9236559500f9e00891eed7) |
| [F01-10](TASKS.md#f01-10) | [F01-10 · Siapkan kontrol data nyata dan lingkungan pengujian](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:d96405cee3f27d708524c5d690050b57ab57ffccd47dbf104ffff329d0bc3552) |

## Fase 02 · Organizer dan Activity

| Tugas | Thread |
| --- | --- |
| [F02-01](TASKS.md#f02-01) | [F02-01 · Migrasikan profil per pengguna ke membership organizer](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:63e6b8ab23b922e2e35797d0ca198987ec57b8ec4b2b55d66d80944d94f1107d) |
| [F02-02](TASKS.md#f02-02) | [F02-02 · Bangun formulir Personal dan Organization](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:f3744e298cda19eec83f85e965842d3a1539ba7b0643ee10438d2a18ea72937b) |
| [F02-03](TASKS.md#f02-03) | [F02-03 · Operasikan antrean verifikasi beserta kalender WIB](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:f3d422ce5e23eaea00d9621b5ae8b1ce443b3c6a7f140ee6a97085573a3bb6df) |
| [F02-04](TASKS.md#f02-04) | [F02-04 · Tangani banding dan simpan riwayat keputusan](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:2e8d35be9948cf882db086017fcbc3939181646fbe8e3b5a06bd8ee53e6d2b4d) |
| [F02-05](TASKS.md#f02-05) | [F02-05 · Bangun Activity privat dan publikasi sesuai izin](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:5b3be7390a1a017a3039122fb81eb92ff3298c4761d27d9085c8c6885495a43b) |
| [F02-06](TASKS.md#f02-06) | [F02-06 · Catat mulai dan selesai aktual Activity](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:682c642f5588a6e4f0a936d052fb136a378ab718f5662dbef2d28e82a33f8ea1) |
| [F02-07](TASKS.md#f02-07) | [F02-07 · Terapkan penghapusan data onboarding dan profil](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:5cf75f93284e10d5297864d0c089894626fa0491557dbbd9c48627d4b5f70ceb) |

## Fase 03 · Pemesanan gelang

| Tugas | Thread |
| --- | --- |
| [F03-01](TASKS.md#f03-01) | [F03-01 · Validasi katalog dan template menggunakan printer](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:9583f38ad2c917952197499c47ceaafe9898a6e5fb1e255b71ef1152fc5c9b26) |
| [F03-02](TASKS.md#f03-02) | [F03-02 · Hubungkan editor Organizer ke pratinjau dan persetujuan Studio](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:81fe1ddb1d40291e8bd63dc34e6e89ee0f307768e18200070f6468b919a63dd3) |
| [F03-03](TASKS.md#f03-03) | [F03-03 · Cadangkan kapasitas UID dengan memperhitungkan kode Studio lama](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:84a7bece71643a5269e9758fa5ee043de4bd080bae35e2db5a11ccbe67c553da) |
| [F03-04](TASKS.md#f03-04) | [F03-04 · Bangun keranjang, ongkir Biteship dan invoice](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:271ffee28d2642e62ae02df8c0f24e3807b67ea65409c347e6f73b10b2ca9d5a) |
| [F03-05](TASKS.md#f03-05) | [F03-05 · Verifikasi pembayaran Xendit dan tangani surplus](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:e4e48c9fd1d90aa0e5668101a257ff87f6558396d8cd54fd3d6888cee7fe8369) |
| [F03-06](TASKS.md#f03-06) | [F03-06 · Putuskan pemenuhan saat konfirmasi terlambat](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:0d018dcf9542c34ba734504e9d3bf1acd2b34282c2305c54f07622745f939af8) |
| [F03-07](TASKS.md#f03-07) | [F03-07 · Batalkan pesanan sebelum produksi fisik](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:b9053831b265be9d5202b7e90f26aedff77fe82ad1e51f24290826ad8cb10c50) |
| [F03-08](TASKS.md#f03-08) | [F03-08 · Batalkan satu item dan hitung ulang ongkir](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:0a403b94100c9723b565e7ce51972821e7a04229c3f2533b9c8e6cdfa7f1d6ab) |

## Fase 04 · Produksi, pengiriman dan aktivasi

| Tugas | Thread |
| --- | --- |
| [F04-01](TASKS.md#f04-01) | [F04-01 · Alihkan penerbitan UID resmi dari Studio ke batch Core](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:7b9cb329df2b48de42291d527d9e249ea6404be34ec6204171fb629fbfdc12aa) |
| [F04-02](TASKS.md#f04-02) | [F04-02 · Gunakan manifest Core pada jalur cetak Studio yang ada](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:0692a1c417977af0ff308061a83aff8474caa43425951847c968e4d583c4ea18) |
| [F04-03](TASKS.md#f04-03) | [F04-03 · Laksanakan QC dan cetak ulang terkontrol](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:ffd078daa2ea74d3a8bb78111a82ea2f2aebc1f99b616ddb10b7cb386e03e100) |
| [F04-04](TASKS.md#f04-04) | [F04-04 · Alokasikan batch dan lacak kiriman terpisah](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:1bcfcbc04a2356d3d351277e371be4598d8dd853ca7c3f1cab1b298d4ecb1851) |
| [F04-05](TASKS.md#f04-05) | [F04-05 · Catat penerimaan fisik dan selisih per item](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:e93fa10eb3c227a2e7ee9c487eb6f691fa7d0e3d4967a2270bb9a44d9bb8cf8f) |
| [F04-06](TASKS.md#f04-06) | [F04-06 · Selesaikan susulan dan penggantian sebelum penerimaan](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:b095d1902e59a7995480e35202a8b958c6210d9b5d746999e71e07b3266eaa17) |
| [F04-07](TASKS.md#f04-07) | [F04-07 · Konfirmasikan penerimaan dan aktifkan pesanan](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:49c051a845b0d3ab77b4d2099199d7639a255f5a8ac04f8ef33c807d2942b4cc) |
| [F04-08](TASKS.md#f04-08) | [F04-08 · Tangani stok rusak saat disimpan organizer](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:9eaf8dbca953d10c48c1affea11a1e9e4afbc9225172f538924fc459089021f0) |

## Fase 05 · Marketplace tiket dan keuangan Activity

| Tugas | Thread |
| --- | --- |
| [F05-01](TASKS.md#f05-01) | [F05-01 · Ubah Main dari halaman pengantar menjadi marketplace Activity](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:78be583f75e419185610ade35b34ed3f036fbf12a9b2e5802b2077ee044da71e) |
| [F05-02](TASKS.md#f05-02) | [F05-02 · Buktikan kanal pembayaran dan refund tiket](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:10c23c6c0ac078d39e66919a3afe25b15653ef4fc8511a6e3cc2a89ae6d79f6e) |
| [F05-03](TASKS.md#f05-03) | [F05-03 · Ikat satu e-ticket ke satu Ticket Holder](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:7960b34c43b28032bce9b185c59e5ec1a29e7d1ec6a4dca414ff074865ddedd0) |
| [F05-04](TASKS.md#f05-04) | [F05-04 · Validasi kanal penerbit identitas untuk loket](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:e7228463bb313b0e39aac8cbfdd02880f569e75fdb6f06dfb8ecfae811285ca3) |
| [F05-05](TASKS.md#f05-05) | [F05-05 · Reservasikan kuota dan terbitkan rombongan secara atomik](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:8fdf038c6b98251fc786bfba3ed7bbaa786e300bede5510556796f456ba045ad) |
| [F05-06](TASKS.md#f05-06) | [F05-06 · Pulihkan reservasi saat hasil pembayaran datang terlambat](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:5ba4de67bce7327d00aa93d0fafc32bfe69ad786b8f9c529cf4306e06cd9ec1b) |
| [F05-07](TASKS.md#f05-07) | [F05-07 · Kirim e-ticket dan terapkan tampilan data per peran](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:5a96fb2eb005db7c1dee6680afba9130c3b3cc1adfe27ab48d63d9f6e2b5f680) |
| [F05-08](TASKS.md#f05-08) | [F05-08 · Bangun buku dana per Activity dengan referensi ke transaksi asal](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:9d54ab9b7383b12b496779f37dfda65afa4652ca41c4c4dc9b2c6595060a7e21) |
| [F05-09](TASKS.md#f05-09) | [F05-09 · Proses refund sukarela dan pembelian ulang](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:d745c1e7176c96850a25ae3fc799739c9ffec5bdf9fb31c64f5a4448c7079de4) |
| [F05-10](TASKS.md#f05-10) | [F05-10 · Otomatiskan refund bila Activity dibatalkan sebelum mulai](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:992d880d6c580e8fdbeeeab46527b95cb88748e81c910365ed2786ded9803b92) |
| [F05-11](TASKS.md#f05-11) | [F05-11 · Tinjau penghentian permanen setelah mulai](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:6a107dc08b406c7b78f8fd0b1ab222cb347e6b1d5376a282382d324d6f01b740) |
| [F05-12](TASKS.md#f05-12) | [F05-12 · Batasi pencairan dan sisihkan kewajiban refund](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:01bdd177520bd8e323359f44488987a3e6f78a854fe53b37a07019c4bf6cb1a0) |
| [F05-13](TASKS.md#f05-13) | [F05-13 · Danai antrean refund per e-ticket](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:741d2feee22f44452e6016e5710ed04841d2b58f142e016d7cd1e35be33f4bd3) |
| [F05-14](TASKS.md#f05-14) | [F05-14 · Rekonsiliasi setoran kekurangan dan tangani sengketa](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:d400a70fab6aa541047eecc6a960976132d57a9c7be4b0775fa23ca4164bd65c) |
| [F05-15](TASKS.md#f05-15) | [F05-15 · Buktikan kesiapan penjualan tiket riil](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:0aaa1bea1e69b8d8904eac3ac750fe886ccf1795760ff4f35996ebe9f3b85df6) |

## Fase 06 · Loket, gate dan penerimaan pilot

| Tugas | Thread |
| --- | --- |
| [F06-01](TASKS.md#f06-01) | [F06-01 · Bangun loket online di aplikasi Team](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:d662dd9a1de006d67f899da3e9c001095f5c30ce67cae45f88f4c1dc4ac74aff) |
| [F06-02](TASKS.md#f06-02) | [F06-02 · Verifikasi pemegang dan tangani perubahan paspor](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:b803a1fdc5b618c258c3adb6a3f7859ed9e211e93794525cedd395acb9a1302f) |
| [F06-03](TASKS.md#f06-03) | [F06-03 · Tukar e-ticket dengan satu gelang secara atomik](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:5ca3ed333bedfe9fd6e7c8d015ffebe0470fd4fd355a5703143478aa8629c435) |
| [F06-04](TASKS.md#f06-04) | [F06-04 · Terapkan gate venue, check-out dan aturan zona](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:783e36f3ca57b2ace5801efcb3ee7a55d0e104016459e6124fc2734faab789fe) |
| [F06-05](TASKS.md#f06-05) | [F06-05 · Koreksi check-in ketika peserta belum melewati gate](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:cb498bc61c5735bb9f927cf662dd3d0e1045b8cf6fc9e40f78d5fa010d6841b6) |
| [F06-06](TASKS.md#f06-06) | [F06-06 · Ganti gelang rusak sebelum atau sesudah check-in](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:4ccf848a3a69850a5f8ed5975ac89d995bd0d064bbf0ee0dfa5e2080a3062521) |
| [F06-07](TASKS.md#f06-07) | [F06-07 · Ganti gelang hilang dan pungut tarif sekali](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:940ac8a0f891020b541a717f18fef22ef1f0b8b4d6a1865f880b71416823901a) |
| [F06-08](TASKS.md#f06-08) | [F06-08 · Catat pemeriksaan loket dan jalankan jadwal penghapusan](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:85615e29102d0999aac9086fb99f064111894d1e4515bb16497257ca36381f6a) |
| [F06-09](TASKS.md#f06-09) | [F06-09 · Kelola penundaan dan pelepasan retensi per tiket](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:0c6b862dab758169b5e20eae1ba25e8382ae54fc861d75ae1c8b62d5522a8b1f) |
| [F06-10](TASKS.md#f06-10) | [F06-10 · Ukur beban puncak dan waktu respons di perangkat](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:084f9d750980958298fde6acb9beb422d84c129cde0f9efbc7abceecdb0793a2) |
| [F06-11](TASKS.md#f06-11) | [F06-11 · Pulihkan loket dan gate saat gangguan puncak](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:4195995822880f142d42a5ac854c73e43458eb166b382ce2eb953ddf67e3844c) |
| [F06-12](TASKS.md#f06-12) | [F06-12 · Rekam keputusan penerimaan pilot Fase 01–06](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:e117cebbadd918156161ce48e670a393505a34f1042c422e5838602b74a9990e) |

## Fase 07 · Benefit

| Tugas | Thread |
| --- | --- |
| [F07-01](TASKS.md#f07-01) | [F07-01 · Konfigurasikan benefit, voucher dan titik penukaran](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:3350d08836749535550c995d37907a925ac945eae848b063bb5af46532ff6082) |
| [F07-02](TASKS.md#f07-02) | [F07-02 · Tukarkan benefit online secara atomik](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:fa79a42def226433f9e27440750ff673e4d627601566ece74d19b5f46855a57c) |
| [F07-03](TASKS.md#f07-03) | [F07-03 · Balikkan pemakaian yang sah dan audit titik penukaran](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:9146419aac46527e8e044460d30fbb9c7229601a8d190a5f6f143022b28c657e) |

## Fase 08 · Point of Sale

| Tugas | Thread |
| --- | --- |
| [F08-01](TASKS.md#f08-01) | [F08-01 · Bangun katalog POS organizer dan saldo stok per outlet](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:5cfd7a7b7a1010ed4c0632aae9ba3594de76ab8131846090eb5453cf39c130bf) |
| [F08-02](TASKS.md#f08-02) | [F08-02 · Hitung harga menu, promo dan rincian struk](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:d334a5f6a290a95f491af6efbcd1efc56ff96d3ac5e6688e4eb09f7e097ad2a5) |
| [F08-03](TASKS.md#f08-03) | [F08-03 · Buka sesi dan cadangkan stok sebelum pembayaran](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:0a2b3ad0072db58689f5e7fbd799bedbde4a987410bd13414cb8a30a4af76d05) |
| [F08-04](TASKS.md#f08-04) | [F08-04 · Uji kanal digital yang akan ditawarkan di outlet](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:db40b08f28301c13d8d484fb9775ce98fccb4cafa33ade68a8dac7327ea2084b) |
| [F08-05](TASKS.md#f08-05) | [F08-05 · Terima pembayaran dan terbitkan struk](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:d7ec95327cd22898006c8d122871c6fb992069ba13c6cec0ae5f155b721d5d30) |
| [F08-06](TASKS.md#f08-06) | [F08-06 · Proses retur barang dan refund pada metode asal](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:65a5a1b235e49be89ab7f12cebdb0ef0800a941f42681b305d0740be5d24885f) |
| [F08-07](TASKS.md#f08-07) | [F08-07 · Tutup kasir dan rekonsiliasi tunai serta digital](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:e1fef4853b2cc251db58e5479fe1169e5bbbf4992ffec48907b307efe16b350b) |

## Fase 09 · Operasi lanjutan

| Tugas | Thread |
| --- | --- |
| [F09-01](TASKS.md#f09-01) | [F09-01 · Daftarkan perangkat dan batasi data lokal](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:fac345b43366662c0a7398004d479163b013052f33d2e4332fc77c9d5d562487) |
| [F09-02](TASKS.md#f09-02) | [F09-02 · Sediakan persiapan saja saat offline](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:4711f8497924d04b72953c96c91f0bb5877934086d1991689307807e42a76a1c) |
| [F09-03](TASKS.md#f09-03) | [F09-03 · Sinkronkan antrean dan cocokkan hasil otomatis](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:ccbc008e798f88d7666b9c153eae4976245012332c6e749ba2073342757394f0) |
| [F09-04](TASKS.md#f09-04) | [F09-04 · Selesaikan sengketa di titik tindakan asal](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:079837cd0f764946e5536e23c1928b4b98492ba2292b0ced438c5e3bc99f88b7) |
| [F09-05](TASKS.md#f09-05) | [F09-05 · Perluas laporan operasional per organizer dan Activity](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:eb5db3d3f1487f7c835c9b27fcc49dfa6fab8abcea6f3fe1cb6209203be19520) |
| [F09-06](TASKS.md#f09-06) | [F09-06 · Otomatiskan settlement dan uji skala operasi](t3-thread://v2/cd66508e-9d50-4538-8cd8-5f09de8aee91/mcp:launch:184361fa1413b6eb9efed4511bcb112df9c188ce883b2295d845ece3c1ed6015) |
