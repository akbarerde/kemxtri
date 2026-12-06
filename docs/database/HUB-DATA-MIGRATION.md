# Migrasi data Hub F01-03

Migrasi `hub_data` berjalan setelah migrasi Hub lama. Setiap versi lama tetap tercatat di `public.schema_migrations`. Satu transaksi menambah skema dan FK, mengisi referensi akun, memasang proyeksi dan audit, lalu mencatat versi baru. Tabel asal tetap menjadi jalur tulis Hub. Klien lama menggunakan API dan RPC yang sama. Jalankan migrasi dengan versi server yang mengenali `hub_data`. Pemulihan ke executable lama memerlukan pemulihan cadangan dari sebelum migrasi karena pemeriksaan versi lama menolak modul yang belum dikenal.

| Skema tujuan | Sumber, ID dan pemilik data |
| --- | --- |
| `identity` | `accounts.users.id` berpasangan satu-ke-satu dengan `identity.user_refs.id`. UUID lama dalam bentuk kanonis dipertahankan. ID teks lain mendapat UUID tersimpan. Pendaftaran berikutnya mengisi relasi dalam transaksi yang sama. Hub Auth masih memiliki akun, kredensial, Google subject, sesi, link dan percobaan login. Proyeksi identitas berisi referensi dan status. |
| `organizers` | `organizer.profiles.user_id` menunjuk akun. `legacy_profile_refs` menyajikan relasi akun dan versi. Hub Organizer masih memiliki profil lama. Membership Core memerlukan bukti organizer dan izin eksplisit. F02-01 menangani penetapan dan pemindahan profil bisnis yang terverifikasi. |
| `activities` | Core memiliki Activity baru dengan kombinasi `organizer_id, id` yang unik. Hub lama tidak mempunyai Activity. Nama proyek, alamat, tanggal dan akun pengubah tidak menetapkan relasi ini. |
| `catalog` | `organizer.price_tables.version` mengidentifikasi tabel harga yang diterbitkan. Hub Organizer tetap menulis draf dan publikasi. SKU dan saldo inventaris internal tetap dimiliki Inventory. |
| `commerce` | `sales.orders.id` dan referensi baris, penawaran, serta invoice ERP tetap dimiliki Sales. `legacy_erp_orders` menyajikan fakta pesanan lama dengan ID asal. `purchasing.orders` tetap menjadi dokumen pengadaan internal. Pesanan gelang Core memerlukan organizer dan Activity yang sah. |
| `wristbands` | `studio.projects.id`, `studio.wristbands.id`, ID proses/ekspor, versi bundel, lock dan ID/kunci registri kode tetap dimiliki Studio. Proyeksi proyek, gelang, dan kode memakai ID asal. Bundel proyek lokal dan aset dipertahankan melalui jalur Studio. |
| `ticketing` | Core memiliki kuota, klaim, tiket dan penukaran. Hub lama tidak mencatat entitas tersebut. |
| `pos` | Core memiliki penjualan outlet, terminal dan sesi kasir. Penjualan internal di `sales` adalah ERP dengan siklus quotation/order/delivery/invoice tersendiri. |
| `redemption` | Core memiliki benefit, hak dan penukaran benefit. Hub lama tidak mencatat entitas tersebut. |
| `access` | Core memiliki binding, grant, gate dan scan. Registri kode cetak Studio tetap menjadi sumber kode lama, tanpa pemberian hak masuk. |
| `payments` | Pembayaran ERP memakai `sales.payments.id` dan `purchasing.payments.id`. Buku besar di `finance` memakai ID akun, entri dan baris; transfer dan biaya tetap milik Finance. Proyeksi menyimpan integer `*_sen` sumber. Saldo Activity Core memerlukan transaksi dan mata uang yang terverifikasi. |
| `fulfillment` | `sales.deliveries.id` dan baris pengiriman ERP tetap milik Sales. `legacy_erp_deliveries` membawa referensi pesanan ERP. Shipment gelang Core memerlukan alokasi dan pemeriksaan tersendiri. |
| `notifications` | Hub Auth masih mengirim email melalui jalur lama. Core memiliki template dan histori pengiriman baru. |
| `reporting` | Laporan ERP dihitung oleh use case Hub dari Inventory, Sales, Purchasing, Finance dan Studio. Laporan Core memakai proyeksi yang diotorisasi. |
| `audit` | Audit baru mencatat pelaku, operasi, kunci target, waktu, alasan dan hasil. Kolom `changed_by` dan `changed_at_ms` pada sumber tetap menyimpan atribusi perubahan terakhir versi lama. |
| `system` | `system.settings` dan `system.idempotency` tetap menjadi sumber pengaturan dan replay RPC. `system.legacy_tenant_reviews` menyajikan antrean pemeriksaan berdasarkan profil, proyek, dan pesanan sumber. Outbox/inbox/job ada di F01-08. |

Proyeksi lama mengikuti sumber secara langsung, sehingga impor dan penulisan Hub berikutnya tidak membuat salinan yang tertinggal. Proyeksi menggunakan izin tabel asal. Waktu kejadian baru memakai `TIMESTAMPTZ`. Konversi waktu profil mempertahankan milidetik dari epoch. Nilai keuangan mempertahankan satuan dan tanda versi sumber.

Antrean pemeriksaan menyediakan jenis sumber, ID dan alasan. Profil pengguna belum membuktikan izin atas organizer. Relasi proyek ke customer atau sales order adalah tautan ERP. Antrean juga menandai kode Studio yang proyek atau gelangnya hilang, atau yang proyeknya berbeda dari proyek gelang. Akses ke baris registri memakai izin pada tabel sumber. Bukti untuk menetapkan relasi adalah pasangan ID sumber dengan organizer dan Activity yang dikonfirmasi pemilik data, serta membership yang berhak.

Repositori `kemxtri_organizer::tenant` memeriksa akun, membership dan izin saat membaca atau mencabut penugasan. Kondisi baca dan tulis mengikat ID penugasan ke organizer, Activity, cakupan dan titik tugas. Scope Activity membatasi target ke pasangan organizer dan Activity yang dipilih. Scope penugasan juga membatasi cakupan dan titik tugas ke penugasan aktif milik pelaku. Pengujian dua tenant memanggil repositori secara langsung dengan akun fixture. Handler Core berbasis sesi untuk kedua operasi tersebut merupakan pekerjaan integrasi endpoint. Pemeriksaan izin menahan lock hingga transaksi selesai. Role platform tidak memberi izin tenant secara otomatis.

Trigger audit mencatat perubahan pada akun, Organizer, Activity, Studio dan tabel ERP yang memiliki primary key. Referensi target menyimpan kunci baris dan generasi tabel. `import --wipe` menaikkan generasi tiap tabel yang direset dalam transaksi yang sama dan mencatat generasi itu pada event reset. ID lama yang dipakai kembali mengarah ke target audit yang berbeda. Migrasi Studio versi 7 memberi tiap entri registri referensi audit UUID yang unik dan menjaga kode cetak di sumber. Operasi RPC memakai pelaku sesi dan nama command. Perubahan SQL tanpa konteks pelaku dicatat atas login database (`session_user`), dengan atribusi historis tetap tersimpan pada baris sumber. Penolakan scope tercatat sebelum operasi. Kegagalan atau rollback membatalkan audit sukses bersama perubahan bisnis. Pemilik basis data memiliki hak untuk mengubah data audit.

Pendaftaran email mencatat `anonymous:registration` dengan alasan `email_registration_pending_verification` dan ID akun baru sebagai target. Verifikasi email dan reset memakai ID akun lokal dari token yang telah dikonsumsi. Google memakai ID akun lokal dan alasan `google_account_link` atau `google_account_creation`. Check-in Studio memakai ID pelaku sesi dan alasan `studio_check_in`, termasuk saat lock proyek dilepas.

## Pemeriksaan PostgreSQL 17

Gunakan empat database sementara. Untuk tiap perintah, arahkan `KEMXTRI_F01_03_DATABASE_URL` ke database yang disebut. Gunakan `pg_dump -Fc` pada database sumber sintetis dan `pg_restore --exit-on-error` ke database hasil restore.

| Database | Perintah |
| --- | --- |
| Sumber sintetis | `cargo test --locked -p kemxtri-core-api --test f01_03_hub_data prepare_legacy_copy -- --ignored` |
| Hasil restore sumber sintetis | `cargo test --locked -p kemxtri-core-api --test f01_03_hub_data upgrade_legacy_copy -- --ignored` |
| Kosong | `cargo test --locked -p kemxtri-core-api --test f01_03_hub_data empty_tenants_and_rollback -- --ignored` |
| Kosong untuk reset impor | `cargo test --locked -p kemxtri-core-api --lib f01_03_import_wipe_preserves_projections_and_audit -- --ignored` |

### Bukti fixture diperluas

Pengujian Windows pada PostgreSQL 17.12 memakai executable Hub lama dari build lokal dengan SHA-256 `dc1059d144cb0338c7bdc5597d739b3f38b7f3a0595172efac200c5bda756363`. Executable itu menjalankan impor mitra dan kode serta mencatat Studio v6, Organizer v2 dan tujuh modul lain pada v1. Fixture memperluas jalur pembayaran penjualan, tagihan dan pembayaran pembelian, inventaris, produksi serta kunci RPC aktif.

Ekspor logis per tabel mencakup 46 tabel dan 82 baris, termasuk riwayat migrasi. Salinan database dibuat dari template database legacy. Setelah kandidat berjalan, 46 checksum tabel sumber cocok dengan mengabaikan dua entri migrasi baru dan kolom referensi audit yang ditambahkan. SHA-256 manifest checksum `2df2c3a4613771f6a4def516e71746d06c6f7d25bc7242f606a18ecc56733bb3`. Referensi akun, pesanan, proyek dan pengiriman cocok. Pembayaran penjualan dan pembelian masing-masing tetap `150000` dan `200000` sen. Saldo akun kas dan ekuitas tetap `9007199254740993` dan `-9007199254740993` sen. Startup kandidat mencatat Studio v7 dan Hub Data v1. Startup ulang tidak menambah versi. Uji ini melengkapi latihan `pg_dump` dan `pg_restore` pada fixture versi lama.

Untuk penerimaan pada salinan tersamar Hub lama, catat versi sumber dan bandingkan jumlah baris, referensi akun/pesanan/proyek, saldo per akun dan checksum baris pada kedua sisi migrasi. Penyembunyian data harus mempertahankan kesetaraan ID yang dirujuk dan nominal persis.

### Bukti restore salinan tersamar

Sumber uji adalah **Hub versi lama nonproduksi, populasi sintetis, salinan melalui penyamaran**. Salinan diambil dari database Studio v6 dengan riwayat dan SHA-256 executable yang tercatat di atas. Checksum 46 tabel dan 82 baris pada database sumber tetap sama. Fixture salinan menyisipkan satu tautan reset sintetis dan menanam penanda buatan pada 20 baris. Penyamaran memakai alias konsisten untuk akun, profil, mitra dan proyek, mengosongkan kata sandi serta subjek OAuth, dan mengganti hash sesi serta tautan dengan penanda inert. ID relasi dan nominal dipertahankan.

`pg_dump -Fc` menghasilkan dump dengan SHA-256 `2e103fdca33a5fe8dde0e85f5c7c822ac5e755877f10620d890cff0a725e5aa6`. Pemindaian menemukan nol penanda pada sumber tersamar, dump yang didekode, hasil restore dan hasil migrasi. `pg_restore` ke database kosong lulus. Checksum 46 tabel dan 83 baris, relasi akun, pesanan, proyek serta pengiriman, dan saldo per akun cocok di ketiga tahap. Startup kandidat mencatat Studio v7 dan Hub Data v1. Startup ulang melewati versi yang sudah tercatat. Manifest pembanding memiliki SHA-256 `373a100a97005936d36d3f03fb968d7bf3b3e2c75bbf0d77f335674e0c07b286`.

Cakupan bukti adalah populasi sintetis yang dijalankan dengan Hub versi lama. Uji gabungan jalur API dan klien bergantung pada hasil F01-02 di `master`. [Kriteria F01-03](../business/TASKS.md#f01-03)

### Uji gabungan dengan Core

Pada basis `fca0e9ec6474bc8b8b208ef81e91c35de9c5b9fc` di Windows, build `kemxtri-core-api` dan `kemxtri-core-worker` lulus. API menerapkan migrasi pada dump tersamar di atas dengan PostgreSQL 17.12 dan role runtime non-superuser. Semua 46 checksum, 83 baris, referensi dan saldo cocok. Startup berikutnya melanjutkan dari histori terakhir, dan Worker tersambung tanpa menambah versi migrasi. Keempat uji PostgreSQL pada tabel perintah di atas lulus, termasuk rollback transaksi, retry, isolasi dua tenant dan kedua cabang reset impor.

Fixture F01-02 berhasil lewat endpoint lama Core. Sesi Organizer berlaku setelah verifikasi dan berakhir saat logout. Replay RPC Console menghasilkan satu mutasi `F01-STOCK`, 12 lembar dan nilai Rp30.000. Quote 100 gelang bernilai Rp165.000. Probe Studio F01-02 membuka kembali bundel dan mencetak ulang halaman dengan SHA-256 render pembanding. Bundel yang sama berhasil di-check-in, di-replay dan diunduh identik lewat Core. Audit mencatat pelaku pada verifikasi akun, mutasi stok dan pelepasan lock Studio. Impor, `--wipe` dan verifikasi fixture `partners,codes` lewat CLI Core melaporkan nol selisih.

Uji koreksi audit menjalankan dua impor Inventory atas sumber berbeda yang memakai ID mutasi `41`. Audit membedakan keduanya dengan generasi tabel. Perubahan SQL di antaranya tercatat atas login pemeliharaan. Restore ke database kosong milik akun bootstrap memulihkan kepemilikan objek, lalu menjalankan grant runbook. Role layanan non-superuser berhasil menerapkan migrasi setelah pemeriksaan izin pada database rollback.
