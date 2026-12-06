# ERD logis KEMXTRI

Delapan diagram memetakan relasi yang diperlukan oleh keputusan produk. Nama tabel dan atribut adalah usulan implementasi. PK menandai primary key, FK menandai referensi logis, dan UK menandai nilai unik. Pada notasi crow’s foot, `||` berarti tepat satu, `o|` berarti nol atau satu, `o{` berarti nol atau lebih, dan `|{` berarti satu atau lebih.

## Model dan batas kepemilikan

Modul pemilik menjaga invariant setiap agregat. Kardinalitas mencakup riwayat, sehingga batas pada record aktif dijelaskan sesudah gambar. Referensi lintas schema dapat diwujudkan melalui kontrak modul. Foreign key fisik lintas schema memerlukan kesepakatan untuk relasi yang stabil. [§14.1](../../KEMXTRI.md#141-database-ownership) · [§14.2](../../KEMXTRI.md#142-conventions)

### Organizer, keanggotaan dan Activity

```mermaid
erDiagram
    users ||--o{ memberships : memiliki
    organizers ||--o{ memberships : menaungi
    organizers ||--o{ verification_requests : mengajukan
    organizers ||--o{ activities : menyelenggarakan
    memberships ||--o{ assignments : menerima
    activities ||--o{ assignments : membatasi
    users {
        uuid id PK
        string public_ref UK
    }
    organizers {
        uuid id PK
        string kind
        string verification_status
    }
    memberships {
        uuid id PK
        uuid user_id FK
        uuid organizer_id FK
    }
    assignments {
        uuid id PK
        uuid membership_id FK
        uuid activity_id FK
        string scope
    }
    verification_requests {
        uuid id PK
        uuid organizer_id FK
        timestamp submitted_at
        timestamp review_due_at
    }
    activities {
        uuid id PK
        uuid organizer_id FK
        string timezone
        timestamp scheduled_start_at
        timestamp actual_started_at
        timestamp actual_completed_at
    }
```

Satu User dapat memegang beberapa membership organizer. Satu pengajuan menyimpan riwayat putaran dan paling banyak satu banding. Role dihubungkan melalui membership_roles dan role_permissions. Penugasan internal dan petugas sengketa perlu scope tersendiri. Hubungan assignments pada gambar menunjukkan penugasan operasional organizer.

### Pesanan gelang, desain dan produksi

```mermaid
erDiagram
    orders ||--|{ order_items : mencakup
    order_items ||--o{ artwork_approvals : menyimpan
    design_revisions ||--o{ artwork_approvals : disetujui
    print_template_revisions ||--o{ artwork_approvals : mendasari
    order_items ||--o{ uid_capacity_reservations : mencadangkan
    order_items ||--o{ batches : dipenuhi
    batches ||--o{ units : menghasilkan
    batches ||--o{ production_jobs : dikerjakan
    orders {
        uuid id PK
        uuid organizer_id FK
        uuid activity_id FK
        uuid receiver_user_id FK
    }
    order_items {
        uuid id PK
        uuid order_id FK
        uuid variant_id FK
        int quantity
        bigint unit_price_minor
    }
    design_revisions {
        uuid id PK
        string asset_hash
    }
    print_template_revisions {
        uuid id PK
        string template_hash
    }
    artwork_approvals {
        uuid id PK
        uuid order_item_id FK
        uuid design_revision_id FK
        uuid template_revision_id FK
        string preview_hash
    }
    uid_capacity_reservations {
        uuid id PK
        uuid order_item_id FK
        string namespace_key
        int quantity
    }
    batches {
        uuid id PK
        uuid order_item_id FK
        string status
    }
    units {
        uuid id PK
        uuid batch_id FK
        string qr_uid UK
        string sequence_number
    }
    production_jobs {
        uuid id PK
        uuid batch_id FK
        string status
    }
```

Submodel ini menggambarkan pesanan gelang yang diajukan, termasuk item tanpa QR. Persetujuan menyebut revisi desain, template dan pratinjau yang sama. Beberapa jenis fitur dalam satu item diperiksa terhadap ruang penomoran yang disepakati. Kapasitas cadangan dan nomor unit yang akhirnya dicetak mempunyai siklus berbeda.

### Kiriman, pemeriksaan dan aktivasi

```mermaid
erDiagram
    orders ||--o{ shipments : dipisah
    shipments ||--|{ shipment_items : memuat
    order_items ||--o{ shipment_items : dialokasikan
    shipment_items ||--o{ shipment_unit_allocations : merinci
    units ||--o{ shipment_unit_allocations : dilacak
    shipment_items ||--o{ shipment_inspections : diperiksa
    orders ||--o{ activation_challenges : meminta
    orders ||--o| receipt_confirmations : dikonfirmasi
    activation_challenges ||--o| receipt_confirmations : dikonsumsi
    orders {
        uuid id PK
    }
    order_items {
        uuid id PK
    }
    shipments {
        uuid id PK
        uuid order_id FK
        string waybill_ref
    }
    shipment_items {
        uuid id PK
        uuid shipment_id FK
        uuid order_item_id FK
        int planned_quantity
    }
    shipment_unit_allocations {
        uuid id PK
        uuid shipment_item_id FK
        uuid unit_id FK
    }
    units {
        uuid id PK
    }
    shipment_inspections {
        uuid id PK
        uuid shipment_item_id FK
        uuid receiver_user_id FK
        int received_quantity
        int fit_quantity
    }
    activation_challenges {
        uuid id PK
        uuid order_id FK
        uuid receiver_user_id FK
        string allocation_version
        timestamp expires_at
    }
    receipt_confirmations {
        uuid id PK
        uuid order_id FK
        uuid challenge_id FK
        timestamp confirmed_at
    }
```

Satu item boleh tersebar di beberapa kiriman. Alokasi unit diperlukan saat gelang ber-QR. Satu kiriman dapat memuat beberapa item. Simpan jejak koreksi pemeriksaan dan kunci idempoten. Hanya jumlah layak terkini per item yang berkontribusi pada satu konfirmasi final per pesanan.

### Reservasi, keunikan identitas dan e-ticket

```mermaid
erDiagram
    users ||--o{ reservations : memesan
    activities ||--o{ reservations : menerima
    activities ||--o{ ticket_types : menawarkan
    reservations ||--|{ activity_holder_claims : mencadangkan
    ticket_types ||--o{ activity_holder_claims : menentukan
    ticket_holders ||--o{ activity_holder_claims : menempati
    activity_holder_claims ||--|{ holder_claim_keys : mengenali
    activity_holder_claims ||--o| tickets : diterbitkan
    activities {
        uuid id PK
    }
    users {
        uuid id PK
    }
    ticket_types {
        uuid id PK
        uuid activity_id FK
    }
    reservations {
        uuid id PK
        uuid activity_id FK
        uuid buyer_user_id FK
        timestamp instructions_available_at
        timestamp expires_at
    }
    ticket_holders {
        uuid id PK
        string full_name
        string identity_type
        string issuing_country
    }
    activity_holder_claims {
        uuid id PK
        uuid reservation_id FK
        uuid activity_id FK
        uuid holder_id FK
        uuid ticket_type_id FK
        string status
    }
    holder_claim_keys {
        uuid id PK
        uuid claim_id FK
        string protected_match_key
        string protected_identity_number
        string issuing_country
        boolean current_reference
    }
    tickets {
        uuid id PK
        uuid claim_id FK
        uuid activity_id FK
        bigint issuance_sequence
        string public_ref UK
    }
```

Setiap e-ticket diterbitkan dari satu klaim untuk tepat satu Ticket Holder dengan nama lengkap, jenis dan nomor identitas. Setiap alias menyimpan kunci pencocokan terlindungi. Nomor lengkap yang masih diperlukan di loket disimpan terlindungi dan dapat dihapus per tiket serta per alias pada tenggatnya. Satu akun pembeli dapat membayar untuk beberapa pemegang. Pembelian ulang yang sah memperoleh klaim baru dan riwayat lama tetap dapat dirujuk.

### Penukaran, riwayat gelang dan grant akses

```mermaid
erDiagram
    tickets ||--o| counter_exchanges : ditukar
    units ||--o| counter_exchanges : diserahkan
    tickets ||--o{ ticket_wristband_bindings : ditautkan
    units ||--o{ ticket_wristband_bindings : dipakai
    units o|--o| credentials : mendaftarkan
    tickets o|--|| credentials : mendaftarkan
    tickets ||--o{ access_grants : memperoleh
    gates ||--o{ scan_logs : mencatat
    access_grants o|--o{ scan_logs : dinilai
    scan_logs ||--o| gate_checkin_corrections : dikoreksi
    tickets {
        uuid id PK
    }
    units {
        uuid id PK
    }
    counter_exchanges {
        uuid id PK
        uuid ticket_id FK
        uuid initial_unit_id FK
        uuid operator_id FK
    }
    ticket_wristband_bindings {
        uuid id PK
        uuid ticket_id FK
        uuid unit_id FK
        timestamp started_at
        timestamp ended_at
    }
    credentials {
        uuid id PK
        string registry_ref UK
        string status
    }
    access_grants {
        uuid id PK
        uuid ticket_id FK
        string scope
        int allowed_visits
        int used_visits
    }
    gates {
        uuid id PK
        uuid activity_id FK
        string scope
    }
    scan_logs {
        uuid id PK
        uuid gate_id FK
        uuid grant_id FK
        string operation_id
        string outcome
        string reason_code
    }
    gate_checkin_corrections {
        uuid id PK
        uuid original_scan_id FK, UK
        uuid supervisor_id FK
        string dispute_ref
        string reason
        timestamp corrected_at
    }
```

Registry mempunyai jenis credential. Setiap baris merujuk ke satu sumber sesuai jenisnya, yaitu e-ticket atau unit ber-QR. Pemindaian ditolak dapat dicatat tanpa grant. Catatan penukaran awal dan binding baru saat penggantian tetap terpisah. Sisa kunjungan dan hak venue mengikuti tiket, sehingga penggantian unit tidak mereset pemakaian.

Blokir sementara pada QR gelang harus dapat ditelusuri ke laporan kerusakan dan ikatan gelang saat laporan diverifikasi. Penolakan satu laporan hanya mengakhiri blokir terkait. Gate memeriksa ikatan yang masih aktif, pencabutan QR, blokir lain dan grant pada e-ticket. [Aturan QR gelang rusak setelah check-in](../business/BUSINESS-RULES.md#qr-gelang-rusak-setelah-check-in)

Satu check-in berhasil dapat memiliki paling banyak satu koreksi. Core memeriksa penugasan supervisor terhadap gate dan Activity scan asal, lalu menyimpan koreksi dan memulihkan hak dalam satu transaksi. Bila koreksi berasal dari sengketa sinkronisasi, referensi kasus menghubungkan keputusan supervisor dengan scan yang dipersoalkan. Laporan dari gate lain dapat merujuk ke kejadian yang sama. [Data kasus dan koreksi](DATA-DICTIONARY.md#data-perangkat-fase-09)

### Pembayaran, refund dan saldo per Activity

```mermaid
erDiagram
    orders o|--o{ payments : ditagih
    reservations o|--o{ payments : ditagih
    payments ||--o{ payment_attempts : mencatat
    payment_attempts ||--o{ refunds : dikembalikan
    tickets o|--o{ refunds : menjelaskan
    activities ||--o{ refund_funding_requests : menagih
    refund_funding_requests o|--o{ refund_funding_transfers : menerima
    activities ||--o{ activity_balance_entries : membukukan
    activities ||--o{ payout_requests : membatasi
    orders {
        uuid id PK
    }
    reservations {
        uuid id PK
    }
    payments {
        uuid id PK
        uuid order_id FK
        uuid reservation_id FK
        string currency
    }
    payment_attempts {
        uuid id PK
        uuid payment_id FK
        string provider_txn_ref
        timestamp provider_paid_at
        bigint amount_minor
    }
    refunds {
        uuid id PK
        uuid payment_attempt_id FK
        uuid ticket_id FK
        string reason
        bigint approved_minor
        string provider_ref
    }
    refund_funding_requests {
        uuid id PK
        uuid activity_id FK
        string payment_ref UK
        bigint required_minor
        string currency
        timestamp first_notice_delivered_at
        timestamp due_at
    }
    refund_funding_transfers {
        uuid id PK
        uuid funding_request_id FK
        string provider
        string merchant_ref
        string provider_txn_ref
        bigint amount_minor
        string currency
        timestamp provider_paid_at
        timestamp available_at
    }
    tickets {
        uuid id PK
    }
    activities {
        uuid id PK
    }
    activity_balance_entries {
        uuid id PK
        uuid activity_id FK
        string business_ref
        bigint amount_minor
        timestamp available_at
    }
    payout_requests {
        uuid id PK
        uuid activity_id FK
        bigint amount_minor
        string status
    }
```

Setiap pembayaran merujuk ke satu sumber tagihan. Diagram ini mencakup pesanan gelang dan reservasi tiket. Fase 08 menambahkan penjualan POS digital sebagai sumber ketiga. Satu penerimaan provider dapat menjadi sumber beberapa refund sah. Hubungan refund ke tiket bersifat opsional, misalnya untuk transaksi surplus atau pesanan yang gagal menerbitkan tiket. Referensi Activity dan jurnal menghubungkan setoran, pencairan serta alokasi refund. [Metode pembayaran POS](#pembayaran-retur-dan-kas-per-sesi-pos)

Untuk penjualan tiket, referensi bisnis pada jurnal menghubungkan bagian organizer yang dibulatkan dengan transaksi pembayaran asal. Bagian KEMXTRI merujuk ke transaksi yang sama untuk rekonsiliasi, termasuk saat bernilai negatif. Hanya bagian organizer masuk ke hasil penjualan organizer pada Activity tersebut. [Aturan pembagian hasil](../business/BUSINESS-RULES.md#bagian-penjualan-tiket-per-transaksi)

Satu tagihan kekurangan dapat menerima beberapa transfer. Referensi pembayaran mengidentifikasi tagihan. Kombinasi penyedia, rekening merchant dan referensi transaksi mengidentifikasi satu transfer. Sampai cocok, transfer dapat disimpan tanpa kaitan ke tagihan. Setelah cocok dan dana tersedia, jurnal mengkredit saldo refund Activity satu kali untuk transfer tersebut. [Aturan setoran](../business/BUSINESS-RULES.md#pencocokan-setoran-per-tagihan)

### Katalog, harga dan stok POS

```mermaid
erDiagram
    organizers ||--o{ pos_products : memiliki
    organizers ||--o{ pos_promotions : mengatur
    organizers ||--o{ activities : menyelenggarakan
    activities ||--o{ pos_activity_prices : menerapkan
    pos_products ||--o{ pos_activity_prices : dihargai
    pos_activity_prices ||--o{ pos_product_promotions : memenuhi_syarat
    pos_promotions ||--o{ pos_product_promotions : berlaku_untuk
    activities ||--o{ outlets : menaungi
    outlets ||--o{ pos_outlet_stocks : menyimpan
    pos_products ||--o{ pos_outlet_stocks : disediakan
    outlets ||--o{ terminals : memiliki
    terminals ||--o{ cashier_sessions : melayani
    cashier_sessions ||--o{ sales : mencatat
    sales ||--|{ sale_items : merinci
    pos_products ||--o{ sale_items : dijual
    pos_promotions o|--o{ sale_items : diterapkan
    organizers {
        uuid id PK
    }
    activities {
        uuid id PK
        uuid organizer_id FK
    }
    pos_products {
        uuid id PK
        uuid organizer_id FK
        string name
    }
    pos_activity_prices {
        uuid activity_id PK, FK
        uuid product_id PK, FK
        bigint base_price_minor
        string currency
        string charge_rule_ref
    }
    pos_promotions {
        uuid id PK
        uuid organizer_id FK
        string discount_kind
        bigint amount_minor
        string currency
        decimal percent_rate
        boolean active
    }
    pos_product_promotions {
        uuid activity_id PK, FK
        uuid product_id PK, FK
        uuid promotion_id PK, FK
    }
    outlets {
        uuid id PK
        uuid activity_id FK
    }
    pos_outlet_stocks {
        uuid outlet_id PK, FK
        uuid product_id PK, FK
        int on_hand_quantity
    }
    terminals {
        uuid id PK
        uuid outlet_id FK
    }
    cashier_sessions {
        uuid id PK
        uuid terminal_id FK
        uuid cashier_id FK
    }
    sales {
        uuid id PK
        uuid cashier_session_id FK
        string operation_id
        string status
        bigint total_minor
        string currency
    }
    sale_items {
        uuid id PK
        uuid sale_id FK
        uuid product_id FK
        string product_name_at_sale
        int quantity
        bigint base_unit_price_minor
        uuid promotion_id FK
        bigint line_discount_minor
        bigint included_tax_minor
        bigint included_service_fee_minor
        bigint line_total_minor
        string currency
    }
```

Pasangan `(activity_id, product_id)` memiliki satu harga dasar yang berlaku. Pasangan `(outlet_id, product_id)` memiliki satu saldo fisik. Outlet merujuk ke Activity, dan produk harus milik organizer yang menyelenggarakannya. Terminal dan sesi kasir memberi lokasi untuk setiap penjualan. Hitung stok tersedia dari saldo fisik dikurangi jumlah yang masih dialokasikan untuk penjualan outlet yang menunggu hasil. Baris penjualan menyimpan produk, kuantitas, harga satuan dan mata uang saat transaksi. Referensi pembayaran dikaitkan dengan penjualan untuk rekonsiliasi. [Aturan POS](../business/BUSINESS-RULES.md#katalog-harga-dasar-dan-stok-pos)

Harga dasar menyimpan harga menu inklusif. Acuan aturan komponen menentukan rincian pajak dan biaya layanan yang berlaku. Setiap promo milik organizer bertipe nominal atau persentase. Pemetaan ke pasangan Activity dan produk dapat memuat beberapa promo yang memenuhi syarat dari organizer yang sama. Setiap baris penjualan merujuk ke nol atau satu promo terpilih. Potongan, pajak, biaya layanan dan total pada baris adalah nominal untuk seluruh kuantitas baris itu. Total penjualan sama dengan jumlah total baris. [Aturan promo dan struk](../business/BUSINESS-RULES.md#harga-menu-promo-dan-struk-pos)

### Pembayaran, retur dan kas per sesi POS

```mermaid
erDiagram
    cashier_sessions ||--o{ sales : menjual
    sales o|--o| payments : menagih
    sales ||--|{ sale_items : merinci
    sales ||--o{ pos_returns : menjadi_asal
    cashier_sessions ||--o{ pos_returns : memproses
    pos_returns ||--|{ pos_return_items : merinci
    sale_items ||--o{ pos_return_items : dikembalikan
    refunds o|--o| pos_returns : mengembalikan_dana
    cashier_sessions ||--o{ pos_cash_movements : membukukan
    cashier_sessions {
        uuid id PK
        bigint opening_cash_minor
        bigint counted_closing_cash_minor
        uuid variance_reviewed_by FK
        timestamp variance_reviewed_at
        string variance_review_note
    }
    sales {
        uuid id PK
        string tender_method
        bigint cash_received_minor
        bigint change_given_minor
    }
    payments {
        uuid id PK
        uuid sale_id FK
    }
    pos_returns {
        uuid id PK
        uuid sale_id FK
        uuid processing_session_id FK
        string operation_ref UK
        uuid approved_by FK
        timestamp approved_at
        bigint refund_total_minor
        string refund_status
        uuid digital_refund_id FK
    }
    pos_return_items {
        uuid id PK
        uuid pos_return_id FK
        uuid sale_item_id FK
        int quantity
        bigint refund_amount_minor
        int received_quantity
        int saleable_quantity
    }
    pos_cash_movements {
        uuid id PK
        uuid cashier_session_id FK
        string source_ref
        string movement_kind
        bigint amount_minor
        timestamp occurred_at
    }
```

Satu struk digital memiliki satu tagihan di `payments`. Percobaan dan hasil kanal merujuk ke tagihan itu. Refund digital merujuk ke pembayaran asal melalui `refunds` dan ke satu retur barang melalui `digital_refund_id`. Untuk tunai, penjualan mencatat nilai diterima serta kembaliannya. Setiap mutasi laci merujuk ke penjualan, retur atau alasan mutasi kas pada sesi yang benar. Hitungan fisik, waktu dan hasil peninjauan selisih disimpan bersama sesi.

Setiap baris retur harus berasal dari struk yang dirujuk. Sesi pelaksana dan supervisor yang menyetujui harus berada dalam lingkup outlet asal. Dua permintaan yang bertumpang tindih memeriksa dan mencadangkan sisa kuantitas serta sisa nominal baris secara atomik. Jumlah layak jual paling banyak sebesar jumlah yang diterima. Catatan penambahan stok merujuk ke baris retur agar pengulangan tidak menambah saldo dua kali. [Aturan pembayaran, retur dan kas](../business/BUSINESS-RULES.md#pembayaran-retur-dan-kas-per-sesi-pos)

## Constraint yang harus bertahan saat transaksi serentak

| Lingkup | Invariant dan kunci yang diusulkan |
| --- | --- |
| Tenant | Referensi Activity, resource, assignment dan organizer harus cocok. Gunakan constraint majemuk bila diperlukan. |
| Identitas | Satu kombinasi Activity dan kunci identitas terlindungi hanya boleh dimiliki satu klaim aktif. NIK dipakai bila tersedia. Paspor memakai negara penerbit dan nomor. Selama klaim aktif, alias paspor lama serta baru tetap mencegah duplikasi. |
| Penerbitan | Unik pada `(activity_id, issuance_sequence)` dan satu tiket per klaim. Cadangkan kuota dan seluruh identitas rombongan atau lepaskan bersama. |
| Penukaran | Unik pada e-ticket untuk penukaran awal. Maksimal satu binding aktif per tiket dan per unit. Satu laporan hanya selesai dengan satu pengganti. |
| Grant | Satu hak venue per e-ticket melintasi semua pintu. Batas zona per tiket dan zona berlaku di semua gate zona itu. Koreksi hanya sekali untuk check-in asal. |
| Produksi | Ruang UID tidak melebihi kapasitas. Barang yang pernah memasuki produksi fisik membatasi pembatalan. UID dicabut tetap ditolak sesudah batch lain/asal diaktifkan. |
| Penomoran gelang | Untuk item dengan nomor cetak, pasangan item pesanan dan nomor cetak lengkap harus unik di seluruh batch milik item itu. Item dapat ditelusuri melalui batch. Untuk unit ber-QR, keunikan berlaku pada kode pindai lengkap di seluruh registry gelang. [Aturan penomoran](../business/BUSINESS-RULES.md#penomoran-gelang) |
| Penerimaan | Maksimal satu konfirmasi final per pesanan dan satu pemakaian per challenge. Aktivasi, konfirmasi, dan outbox satu transaksi. Hanya penerima dan alokasi yang masih berlaku dapat mengonfirmasi. Alokasi itu tidak mencakup [unit pengganti kerusakan penyimpanan](../business/BUSINESS-RULES.md#ongkir-penggantian-stok-rusak). |
| Keuangan | Referensi transaksi provider berbeda disimpan terpisah. Penuhi satu kali. Satu kewajiban surplus per transaksi surplus. Kunci refund per alasan/objek, alokasi ongkir dan batas saldo diperiksa atomik. |
| POS online | Seluruh terminal outlet bersaing atas saldo produk yang sama. Alokasi serentak tidak boleh melebihi stok tersedia. Finalisasi penjualan, penutupan alokasi dan pengurangan saldo fisik terjadi satu kali per operasi. |
| Retur dan kas POS | Batasi kuantitas dan nominal retur ke sisa baris struk. Referensi refund digital hanya dapat ditautkan ke satu retur. Pasangan jenis mutasi dan referensi kejadian kas hanya dibukukan sekali. Setiap unit layak jual yang diterima kembali menambah stok satu kali di outlet asal. |
| Privasi | Hubungkan kasus ke tiket dan jenis data. Tanggal asal penghapusan tetap dapat diperiksa setelah penundaan selesai. Nomor lengkap dapat dihapus independen dari referensi tiket. |

## Relasi pendukung dan fase selanjutnya

Catatan pemeriksaan merujuk ke satu tiket, operator, hasil, jenis bukti dan waktu. Laporan gelang merujuk ke tiket, unit, pelapor serta persetujuan/pengganti bila ada. Peninjauan penghentian Activity mencatat kelompok hak program, keputusan per tiket dan alokasi kewajibannya. Outbox, inbox, audit dan idempotensi memakai referensi operasi/agregat.

Fase 07 menghubungkan campaign/voucher dengan entitlement dan log pemakaian. Fase 08 menghubungkan outlet, terminal, sesi kasir, sale dan sale item dengan pembayaran. Pada Fase 09, data lokal dibatasi oleh pasangan perangkat terdaftar dan penugasan petugas. Draf keranjang merujuk ke outlet di penugasan. Untuk permintaan yang sudah dikirim, ID operasi asal menghubungkan catatan perangkat dengan hasil di Core. [Data perangkat Fase 09](DATA-DICTIONARY.md#data-perangkat-fase-09) · [§13.3](../../KEMXTRI.md#133-point-of-sale) · [§13.4](../../KEMXTRI.md#134-redemption) · [§14.1](../../KEMXTRI.md#141-database-ownership) · [§17](../../KEMXTRI.md#17-events-workflows-and-reliability) · [§22](../../KEMXTRI.md#22-implementation-roadmap-and-acceptance-criteria)

[Indeks dokumen](../README.md) · [Sumber KEMXTRI 1.1.0-draft.78](../../KEMXTRI.md)
