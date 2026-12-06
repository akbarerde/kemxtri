# Kamus data KEMXTRI

Kamus ini menjelaskan arti data penting, pemiliknya, satuan dan batas penggunaannya. Inventaris tabel berasal dari §14.1. Atribut dan entitas pelengkap di bawah adalah rancangan logis untuk memenuhi aturan produk.

## Inventaris schema

| Schema | Illustrative tables |
| --- | --- |
| `identity` | `users`, `user_credentials`, `user_oauth_accounts`, `user_sessions` |
| `organizers` | `organizers`, `personal_profiles`, `organization_profiles`, `memberships`, `roles`, `permissions`, `role_permissions`, `membership_roles`, `addresses`, `bank_accounts`, `verification_requests`, `verification_documents`, `assignments` |
| `activities` | `activities`, `venues`, `schedules`, `media` |
| `catalog` | `products`, `product_variants`, `product_features`, `price_rules`, `print_templates`, `print_template_revisions` |
| `commerce` | `carts`, `cart_items`, `orders`, `order_items`, `invoices` |
| `wristbands` | `designs`, `design_revisions`, `artwork_approvals`, `uid_capacity_reservations`, `batches`, `units`, `production_jobs`, `reprint_records`, `activation_challenges`, `receipt_confirmations` |
| `ticketing` | `ticket_types`, `reservations`, `ticket_holders`, `activity_holder_claims`, `tickets`, `counter_exchanges` |
| `pos` | `outlets`, `terminals`, `cashier_sessions`, `sales`, `sale_items` |
| `redemption` | `campaigns`, `vouchers`, `entitlements`, `redemption_logs` |
| `access` | `credentials`, `ticket_wristband_bindings`, `access_grants`, `gates`, `policies`, `scan_logs` |
| `payments` | `payments`, `payment_attempts`, `refunds`, `activity_balance_entries`, `payout_requests`, `settlements`, `provider_events` |
| `fulfillment` | `shipping_quotes`, `shipments`, `shipment_items`, `tracking_events` |
| `notifications` | `templates`, `deliveries` |
| `reporting` | Derived read models and export jobs as needed |
| `audit` | `audit_logs` |
| `system` | `outbox_events`, `inbox_events`, `jobs`, `idempotency_keys` |

Setiap modul memiliki migrasi, query dan invariant atas schema miliknya. Identity global dan katalog publik memiliki cakupan berbeda dari data milik tenant. Perubahan lintas modul memakai antarmuka yang disepakati. [§14.1](../../KEMXTRI.md#141-database-ownership) · [§14.3](../../KEMXTRI.md#143-data-isolation-and-read-models)

## Konvensi penyimpanan

| Data | Representasi usulan | Aturan baca dan tulis |
| --- | --- | --- |
| ID internal dan referensi publik | UUID, UUIDv7 apabila tervalidasi, dan referensi publik tersendiri bila dibutuhkan | Identitas URL atau QR tetap melalui pemeriksaan kepemilikan dan izin. SQL memakai `snake_case`. |
| Uang | Integer dalam unit minor dan kode mata uang | Validasi pemetaan IDR tiap provider. Simpan fakta asal, penyesuaian dan alokasi per komponen. |
| Waktu | `TIMESTAMPTZ` untuk waktu kejadian UTC, zona waktu dan kalender proses disimpan bila relevan | Jadwal/refund sukarela tiket memakai zona Activity. Untuk tenggat verifikasi organizer dan setoran kekurangan dana, gunakan kalender kerja bersama dalam WIB (`Asia/Jakarta`). [Aturan kalender](../business/BUSINESS-RULES.md#kalender-kerja-pilot) |
| Dimensi desain | mm untuk ukuran/posisi fisik, pt untuk teks sesuai model sumber, JSONB berversi dan hash aset | Kaitkan persetujuan serta hasil produksi dengan revisi yang ditampilkan kepada organizer. |
| UID QR dan serial cetak | Teks yang menjaga nol di depan sesuai lebar pilihan, maksimal 10 digit pada UID QR dan 6 pada serial cetak. Prefix opsional hingga 4 karakter A–Z atau 0–9. | Serial cetak unik per item pesanan lintas batch. Kode QR gelang lengkap unik secara global. Simpan rentang, cadangan kapasitas dan status UID yang diterbitkan/dicabut. [Aturan penomoran](../business/BUSINESS-RULES.md#penomoran-gelang) |
| Tenant | `organizer_id` langsung atau dapat ditelusuri tanpa ambiguitas, serta `activity_id` bila relevan | Validasi pasangan tenant dan resource pada setiap command. Proyeksi laporan dapat tertunda. |

[§12.3](../../KEMXTRI.md#123-design-editor-document-model) · [§12.4](../../KEMXTRI.md#124-number-and-uid-generation) · [§14.2](../../KEMXTRI.md#142-conventions) · [§14.3](../../KEMXTRI.md#143-data-isolation-and-read-models)

## Atribut bisnis yang menentukan keputusan

| Entitas dan data | Arti dan syarat | Dipakai oleh |
| --- | --- | --- |
| Organizer · `kind`, status pengajuan, revision, `submitted_at`, `review_due_at` | Personal/Organization. Simpan hasil, waktu, alasan dan petugas per putaran. Banding merujuk pengajuan dan keputusan asal. | Verifikasi, SLA dan akses publikasi |
| Profil Organization · nomor telepon perusahaan dan NIB | Nomor telepon perusahaan adalah kontak perusahaan. NIB adalah Nomor Induk Berusaha. Keduanya isian terpisah. | Formulir verifikasi organizer |
| Bukti pengajuan organizer · jenis bukti, referensi dokumen privat, pengajuan asal | Bukti rekening harus sesuai nama pemohon Personal atau nama perusahaan untuk Organization. Lampiran NPWP pribadi/badan wajib tersedia saat pengajuan. Daftar bukti per jenis ada di [FR-02](../business/PRD.md#fr-02). | Pemeriksaan kelengkapan dan peninjauan |
| Activity · jadwal/zona, `actual_started_at`, `actual_completed_at` | Catat pelaku tindakan aktual dan waktu pertama yang sah. Penutupan resmi juga dapat berasal dari pembatalan. | Tenggat sukarela, pembatalan/penghentian, pencairan dan retensi |
| Order gelang · penerima, harga, ongkir, alamat/layanan, invoice dan tenggat | Snapshot harga satuan, jumlah dan revisi per item. Simpan penyesuaian terpisah dari tagihan asal. | Checkout, tarif terlambat dan refund |
| Item desain · variant, `design_revision_id`, `template_revision_id`, asset/preview hash | Bukti apa yang dilihat pengguna serta artwork yang masuk ke mesin. | Studio, QC dan reprint |
| Cadangan UID · ruang, kuantitas, status, masa berlaku | Reservasi seluruh kuantitas untuk semua ruang sebelum tagihan gelang ber-QR. | Checkout dan produksi |
| Batch/unit · status batch, serial, UID, revokasi unit, referensi pengganti | Unit tanpa fitur dapat tidak memiliki nomor/UID. Setelah revokasi, registry tetap menolak unit lama. | Produksi, manifest, loket dan gate |
| Pemeriksaan QC · batch, operator cetak, petugas QC, waktu, hasil | Keputusan mengacu pada batch yang diperiksa secara fisik. Petugas yang meluluskan harus berizin serta berbeda dari operator cetak. Hasil lulus membuka alokasi kiriman. | Studio, Console dan pemenuhan |
| Shipment item · jumlah rencana, diterima dan layak | Hitung per kiriman dan per item. Kerusakan termasuk diterima, hanya unit layak memenuhi pesanan. | Penerima dan fulfillment |
| Challenge · verifier terproteksi, penerima, alokasi, expiry, upaya, consumed | Enam digit dengan nol depan, masa berlaku 15 menit, lima upaya per challenge dan cooldown 60 detik. | Penerimaan lengkap dan aktivasi |
| Reservation · pembeli, kuota jenis/Activity, waktu instruksi dan `expires_at` | Semua peserta dialokasikan bersama. Hitungan 15 menit dimulai saat instruksi tersedia. | Ticketing dan Payments |
| Ticket Holder · nama lengkap, jenis identitas, nomor terlindungi, negara paspor | Gunakan NIK bila dimiliki. Untuk peserta tanpa NIK, paspor dan negara penerbit membentuk acuan. Pemegang dapat hadir tanpa akun. | Klaim identitas dan pemeriksaan loket |
| Identitas pada tampilan setelah pembelian · nama, referensi e-ticket, status penukaran | Bentuk tampilan menurut peran. Pesanan pembeli dapat menyertakan maksimal empat karakter terakhir nomor yang masih tersedia. Daftar organizer menyembunyikan seluruh nomor. | [Tampilan data dan pemberitahuan](../security/SECURITY-AND-PRIVACY.md#tampilan-data-dan-pemberitahuan-pilot) |
| Klaim aktif · Activity, ref pemegang, kunci pencocokan, status | NIK atau pasangan negara/nomor paspor. Setelah pembaruan, acuan lama dan baru tetap menunjuk klaim yang sama selama aktif. | Deteksi duplikasi dan pembelian ulang |
| E-ticket · ref, klaim, `issuance_sequence`, jenis dan snapshot hak | Satu urutan unik dan permanen per Activity. Simpan harga setelah diskon, fee, penjual, program, zona/periode/limit, tarif kehilangan dan kebijakan saat dibeli. | Bukti pembelian, hak akses dan urutan refund |
| Exchange dan binding · ticket, unit, actor, `started_at`, `ended_at` | Satu penukaran awal. Riwayat berakhir ketika gelang diganti. Hanya satu binding aktif di kedua sisi. | Loket dan Access |
| Grant dan scan · scope tiket/zona, periode, batas, pemakaian, operasi, alasan | Hak venue satu per tiket. Gate zona berbagi hitungan per zona. Simpan koreksi berkaitan dengan check-in asal. | Otorisasi masuk dan audit |
| Payment attempt · transaksi provider, order, mata uang, nominal, `provider_paid_at` | Referensi provider terverifikasi membedakan dua penerimaan dari webhook duplikat. | Pemenuhan dan rekonsiliasi |
| Pembagian penjualan tiket · Activity, pembayaran asal, total tiket setelah diskon, biaya layanan, bruto, biaya pemrosesan aktual, neto dan bagian masing-masing pihak | Simpan bagian organizer setelah pembulatan per transaksi dan bagian KEMXTRI dengan tanda positif, nol atau negatif. Jumlah kedua bagian sama dengan dana neto transaksi. | [Rekonsiliasi penjualan per Activity](../business/BUSINESS-RULES.md#bagian-penjualan-tiket-per-transaksi) |
| Refund · pembayaran asal, alasan, e-ticket/item bila relevan, nominal, referensi provider dan status | Bedakan disetujui, menunggu dana, dikirim dan dikonfirmasi. Rinci selisih harga/ongkir per komponen. | Keuangan dan informasi pembeli |
| Tagihan kekurangan dana refund · Activity, referensi pembayaran unik, nominal tagihan, pemberitahuan pertama yang berhasil dan tenggat | Satu referensi tetap per tagihan, termasuk untuk pengingat dan setoran bertahap. Sisa dihitung dari tagihan dan jumlah semua transfer berhasil yang telah cocok. | Tampilan organizer dan rekonsiliasi Tim Keuangan KEMXTRI |
| Saldo dan setoran · referensi tagihan, identitas penyedia dan rekening merchant, referensi transaksi penyedia, nominal, mata uang, waktu transfer berhasil dan waktu dana tersedia | Satu transfer dapat melunasi sebagian tagihan. Referensi transaksi mencegah penghitungan ganda. Waktu berhasil menentukan ketepatan setoran. Waktu tersedia menentukan kemampuan mendanai refund. | [Pencocokan setoran per tagihan](../business/BUSINESS-RULES.md#pencocokan-setoran-per-tagihan) |
| Payout · Activity, jumlah, pelaku, saldo/plafon saat otorisasi, referensi proses | Jumlah berhasil dan dalam proses sama-sama mengurangi sisa plafon. | Keuangan dan audit |

## Entitas pelengkap dalam model logis

| Nama usulan | Granularitas | Kaitannya dengan inventaris sumber |
| --- | --- | --- |
| `holder_claim_keys` | Satu alias identitas terlindungi untuk satu klaim | Merinci `activity_holder_claims` agar paspor lama dan baru tetap dapat diperiksa. |
| `shipment_unit_allocations` | Satu unit QR dalam satu alokasi item kiriman | Melengkapi `shipment_items` untuk mencocokkan daftar UID dengan hasil pindai unik. |
| `shipment_inspections` | Satu pencatatan pemeriksaan untuk item suatu kiriman | Simpan petugas, waktu, jumlah, surat jalan, selisih dan referensi bukti kerusakan fisik. |
| Catatan identitas dan penundaan | Satu hasil pemeriksaan, atau satu keputusan per kasus/tiket/jenis data | Nomor lengkap dan catatan memiliki tenggat terpisah, termasuk nomor paspor lama/baru. |
| Kanal verifikasi penerbit | Satu entri untuk tiap kanal resmi dan tujuan yang diuji pada jenis dokumen penerbit | Simpan aplikasi atau portal resmi, negara penerbit bila relevan, tanggal dan hasil uji. Petugas merujuk daftar ini ketika memeriksa bukti digital atau bukti penghubung paspor. [Kanal verifikasi penerbit](../architecture/API-AND-INTEGRATIONS.md#kanal-verifikasi-identitas-penerbit) |
| Laporan penggantian gelang | Satu kasus per kejadian dengan unit lama dan maksimal satu penggantinya | Simpan alasan hilang/rusak, verifikasi, persetujuan yang diperlukan, biaya atau penungguan stok. |
| Peninjauan program dan alokasi refund | Satu peninjauan per kejadian, keputusan per kelompok hak, kewajiban per e-ticket | Catat alasan, persentase, dana tersedia dan kunci pengiriman sehingga retry memberi hasil semula. |
| `refund_funding_requests` dan `refund_funding_transfers` | Satu tagihan per kekurangan, satu transfer per transaksi penyedia | Tagihan merujuk ke Activity. Beberapa transfer dapat memakai referensi tagihan yang sama. Transfer yang belum cocok menunggu pemeriksaan sebelum membukukan dana ke saldo Activity. |
| `pos_products` | Satu produk katalog POS milik satu organizer | Item penjualan merujuk ke produk dan menyimpan nama serta harga saat transaksi. |
| `pos_activity_prices` | Satu harga menu per Activity dan produk, termasuk pajak dan biaya layanan wajib yang berlaku | Produk dan Activity harus berada pada organizer yang sama. Seluruh outlet Activity memakai harga ini. Acuan aturan komponen menentukan rincian pada struk. |
| `pos_promotions` dan `pos_product_promotions` | Satu definisi promo milik organizer, dengan satu pemetaan untuk tiap kombinasi promo, Activity dan produk yang berhak | Jenis nominal memakai nilai per unit dan mata uang produk. Jenis persentase memakai angka desimal eksak. Core membandingkan nilai potongan dan menerapkan satu promo terbesar yang berlaku. |
| Rincian harga pada `sale_items` | Satu harga menu satuan dan kuantitas, satu referensi promo opsional, potongan seluruh baris, pajak serta biaya yang termasuk, dan total baris | Total baris sama dengan harga menu satuan dikali kuantitas dikurangi potongan baris. Nilai saat transaksi dipakai kembali untuk struk. [Aturan harga dan promo](../business/BUSINESS-RULES.md#harga-menu-promo-dan-struk-pos) |
| `pos_outlet_stocks` | Satu saldo fisik per outlet dan produk | Seluruh terminal outlet memakai saldo yang sama. Kuantitas yang masih dialokasikan mengurangi stok tersedia. [Model data POS](ERD.md#katalog-harga-dan-stok-pos) |
| Pembayaran pada `sales` dan `payments` | Satu metode untuk seluruh nilai terutang pada struk | Tunai mencatat nilai yang diterima dan kembalian. Untuk digital, tagihan POS merujuk ke penjualan, lalu menyimpan percobaan dan referensi kanal melalui model pembayaran. |
| `pos_returns` dan `pos_return_items` | Satu retur per operasi dan satu baris per item struk yang dikembalikan pada operasi itu | Catat struk asal, sesi pelaksana, supervisor, jumlah, nominal berdasarkan nilai dibayar, jumlah diterima dan jumlah layak jual. Refund digital terhubung ke transaksi pembayaran asal. |
| `pos_cash_movements` dan `cashier_sessions` | Satu mutasi per kejadian uang fisik dan satu hitungan akhir per sesi | Mutasi menyimpan sumber, arah, jumlah dan waktu. Saldo awal, mutasi dan hitungan fisik menghasilkan selisih yang diperiksa supervisor outlet. Transaksi digital masuk rekonsiliasi kanal. [Model retur dan kas sesi](ERD.md#pembayaran-retur-dan-kas-per-sesi-pos) |

## Data perangkat Fase 09

| Objek | Isi minimum dan pemakaian |
| --- | --- |
| Registrasi perangkat dan salinan penugasan | Referensi perangkat, petugas dan penugasan yang mencakup Activity serta titik tugas. Core menyimpan status registrasi dan pencabutan. Perangkat menyimpan versi kebijakan, batas waktu berlaku dan penanda sinkronisasi untuk membatasi akses lokal. |
| Draf keranjang outlet | Referensi draf, penugasan, produk dan jumlah. Draf hanya menjadi penjualan setelah kasir melanjutkan secara online dan Core memeriksa harga, promo serta stok. |
| Permintaan terkirim yang menunggu hasil | ID operasi semula, jenis tindakan, referensi penugasan dan status terakhir yang diketahui perangkat. Setelah otorisasi diperiksa kembali, ID ini menghubungkan antrean perangkat dengan hasil Core. [Aturan akses perangkat](../security/SECURITY-AND-PRIVACY.md#akses-perangkat-offline-fase-09) |
| Sengketa sinkronisasi di Core | Referensi kasus, operasi yang dipersoalkan, operasi terkait bila berbeda, Activity, titik asal, pelapor, waktu laporan dan alasan. Simpan status pemeriksaan, temuan, supervisor, waktu keputusan serta referensi koreksi bila disetujui. Percobaan mengirim laporan yang sama memakai referensi yang sama. |
| Koreksi check-in | Satu koreksi yang berlaku per check-in asal. Simpan referensi scan, supervisor berizin, alasan, waktu serta referensi kasus bila koreksi berasal dari sengketa. Scan awal tetap dapat ditelusuri. [Aturan rekonsiliasi dan sengketa](../business/BUSINESS-RULES.md#rekonsiliasi-dan-sengketa-setelah-koneksi-pulih) |

## Status transaksi

| Aggregate | State baseline |
| --- | --- |
| Order | `PENDING_PAYMENT`, `CONFIRMED`, `COMPLETED`, `CANCELLED` |
| Payment attempt | `PENDING`, `PAID`, `FAILED`, `EXPIRED`. Setiap transaksi provider yang berbeda memiliki catatan sendiri. |
| Refund | Permintaan, proses provider, hasil dan rekonsiliasi dicatat terpisah dari attempt yang dibayar. |
| Production job | `QUEUED`, `IN_REVIEW`, `REVISION_REQUIRED`, `AWAITING_ORGANIZER_APPROVAL`, `APPROVED`, `IN_PRODUCTION`, `QUALITY_CHECK`, `COMPLETED`, `CANCELLED` |
| Shipment | `PENDING`, `BOOKED`, `IN_TRANSIT`, `DELIVERED`, `FAILED`, `CANCELLED` |
| Batch | `GENERATED`, `INACTIVE`, `ACTIVE`, `REVOKED` |

Status pesanan yang tampil menggabungkan pembayaran, produksi, kiriman dan penerimaan. Simpan riwayat transisi yang menentukan hak, termasuk awal produksi fisik dan konsumsi hak masuk. Tabel status sumber memberi baseline agregat gelang. [§12.6](../../KEMXTRI.md#126-independent-state-machines)

## Data yang harus dapat dihapus

Nomor NIK/paspor lengkap pada data operasional e-ticket dan catatan pemeriksaan loket mempunyai pemicu penghapusan masing-masing. Untuk salinan verifikasi, profil pembeli dan rekening lama, gunakan waktu penyelesaian proses terkait. Untuk ekspor yang dapat dibuat ulang, log teknis tersamar dan cadangan, gunakan waktu pembuatan atau kejadian sesuai objek. Nama lengkap tidak perlu disalin ke event umum, ekspor produksi atau pembaca gate. [Retensi identitas dan catatan loket](../security/SECURITY-AND-PRIVACY.md#retensi-nomor-lengkap-dan-catatan-loket) · [Masa simpan data operasional](../security/SECURITY-AND-PRIVACY.md#masa-simpan-data-operasional-pilot) · [Glosarium sumber](../../KEMXTRI.md#25-glossary)

[Indeks dokumen](../README.md) · [Sumber KEMXTRI 1.1.0-draft.78](../../KEMXTRI.md)
