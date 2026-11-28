CREATE TABLE finance_accounts (
    id TEXT PRIMARY KEY NOT NULL,
    code TEXT NOT NULL CHECK (length(code) BETWEEN 1 AND 20),
    code_key TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 80),
    account_type TEXT NOT NULL CHECK (account_type IN ('asset', 'liability', 'equity', 'revenue', 'expense')),
    normal_balance TEXT NOT NULL CHECK (normal_balance IN ('debit', 'credit')),
    parent_id TEXT REFERENCES finance_accounts (id),
    cash_bank INTEGER NOT NULL CHECK (cash_bank IN (0, 1) AND (cash_bank = 0 OR account_type = 'asset')),
    active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    role TEXT UNIQUE CHECK (role IN (
        'cash', 'bank', 'receivable', 'inventory', 'vat_in', 'payable',
        'unbilled_payable', 'vat_out', 'owner_equity', 'retained_earnings',
        'opening_balance', 'sales', 'cogs'
    )),
    CHECK (role IS NULL OR active = 1)
) STRICT;
CREATE INDEX finance_accounts_parent ON finance_accounts (parent_id);

CREATE TABLE finance_entries (
    id TEXT PRIMARY KEY NOT NULL,
    number TEXT NOT NULL UNIQUE,
    date TEXT NOT NULL,
    memo TEXT NOT NULL CHECK (length(memo) <= 200),
    source TEXT NOT NULL,
    source_id TEXT,
    status TEXT NOT NULL CHECK (status IN ('draft', 'posted', 'reversed')),
    reversal_of TEXT UNIQUE REFERENCES finance_entries (id),
    deleted INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1)),
    CHECK ((source = 'manual') = (source_id IS NULL)),
    CHECK (status != 'draft' OR (source = 'manual' AND reversal_of IS NULL)),
    CHECK (deleted = 0 OR status = 'draft')
) STRICT;
CREATE INDEX finance_entries_date ON finance_entries (date, id);
CREATE UNIQUE INDEX finance_entry_by_source ON finance_entries (source, source_id)
    WHERE reversal_of IS NULL AND source_id IS NOT NULL AND source != 'opening';
CREATE UNIQUE INDEX finance_current_opening ON finance_entries (source_id)
    WHERE source = 'opening' AND status = 'posted' AND reversal_of IS NULL;

CREATE TABLE finance_entry_lines (
    entry_id TEXT NOT NULL REFERENCES finance_entries (id),
    position INTEGER NOT NULL,
    account_id TEXT REFERENCES finance_accounts (id) ON DELETE SET NULL,
    debit_sen INTEGER NOT NULL,
    credit_sen INTEGER NOT NULL,
    memo TEXT NOT NULL CHECK (length(memo) <= 120),
    PRIMARY KEY (entry_id, position),
    CHECK (debit_sen >= 0 AND credit_sen >= 0 AND (debit_sen = 0) <> (credit_sen = 0))
) STRICT;
CREATE INDEX finance_entry_lines_account ON finance_entry_lines (account_id, entry_id);

CREATE TABLE finance_transfers (
    id TEXT PRIMARY KEY NOT NULL,
    number TEXT NOT NULL UNIQUE,
    date TEXT NOT NULL,
    from_account_id TEXT NOT NULL REFERENCES finance_accounts (id),
    to_account_id TEXT NOT NULL REFERENCES finance_accounts (id),
    amount_sen INTEGER NOT NULL CHECK (amount_sen > 0),
    memo TEXT NOT NULL CHECK (length(memo) <= 200),
    entry_id TEXT NOT NULL UNIQUE REFERENCES finance_entries (id),
    status TEXT NOT NULL CHECK (status IN ('posted', 'void')),
    CHECK (from_account_id <> to_account_id)
) STRICT;
CREATE INDEX finance_transfers_date ON finance_transfers (date, id);

CREATE TABLE finance_expenses (
    id TEXT PRIMARY KEY NOT NULL,
    number TEXT NOT NULL UNIQUE,
    date TEXT NOT NULL,
    expense_account_id TEXT REFERENCES finance_accounts (id) ON DELETE SET NULL,
    paid_from_id TEXT REFERENCES finance_accounts (id) ON DELETE SET NULL,
    amount_sen INTEGER NOT NULL DEFAULT 0 CHECK (amount_sen >= 0),
    vat_bp INTEGER CHECK (vat_bp BETWEEN 0 AND 10000),
    supplier_id TEXT,
    supplier_code TEXT,
    supplier_name TEXT,
    reference TEXT NOT NULL DEFAULT '' CHECK (length(reference) <= 60),
    notes TEXT NOT NULL DEFAULT '' CHECK (length(notes) <= 500),
    entry_id TEXT UNIQUE REFERENCES finance_entries (id),
    status TEXT NOT NULL CHECK (status IN ('draft', 'posted', 'void')),
    deleted INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1)),
    CHECK ((status = 'draft') = (entry_id IS NULL)),
    CHECK (deleted = 0 OR status = 'draft'),
    CHECK ((supplier_id IS NULL) = (supplier_code IS NULL) AND
           (supplier_id IS NULL) = (supplier_name IS NULL))
) STRICT;
CREATE INDEX finance_expenses_date ON finance_expenses (date, id);
CREATE INDEX finance_expenses_supplier ON finance_expenses (supplier_id);

CREATE VIEW finance_posted_lines AS
    SELECT e.id AS entry_id, e.number, e.date, e.memo AS entry_memo, e.source,
           l.account_id, l.position, l.debit_sen, l.credit_sen, l.memo
    FROM finance_entry_lines l JOIN finance_entries e ON e.id = l.entry_id
    WHERE e.status IN ('posted', 'reversed');

WITH seed(code, name, account_type, normal_balance, cash_bank, role) AS (VALUES
    ('1-1100', 'Kas', 'asset', 'debit', 1, 'cash'),
    ('1-1200', 'Bank', 'asset', 'debit', 1, 'bank'),
    ('1-1300', 'Piutang Usaha', 'asset', 'debit', 0, 'receivable'),
    ('1-1400', 'Persediaan', 'asset', 'debit', 0, 'inventory'),
    ('1-1500', 'PPN Masukan', 'asset', 'debit', 0, 'vat_in'),
    ('1-1600', 'Uang Muka Pembelian', 'asset', 'debit', 0, NULL),
    ('1-2100', 'Aset Tetap', 'asset', 'debit', 0, NULL),
    ('1-2200', 'Akumulasi Penyusutan', 'asset', 'credit', 0, NULL),
    ('2-1100', 'Utang Usaha', 'liability', 'credit', 0, 'payable'),
    ('2-1110', 'Utang Pembelian Belum Ditagih', 'liability', 'credit', 0, 'unbilled_payable'),
    ('2-1200', 'PPN Keluaran', 'liability', 'credit', 0, 'vat_out'),
    ('2-1300', 'Utang Lain-lain', 'liability', 'credit', 0, NULL),
    ('3-1000', 'Modal Pemilik', 'equity', 'credit', 0, 'owner_equity'),
    ('3-2000', 'Prive', 'equity', 'debit', 0, NULL),
    ('3-3000', 'Laba Ditahan', 'equity', 'credit', 0, 'retained_earnings'),
    ('3-9000', 'Ekuitas Saldo Awal', 'equity', 'credit', 0, 'opening_balance'),
    ('4-1000', 'Penjualan', 'revenue', 'credit', 0, 'sales'),
    ('4-9000', 'Pendapatan Lain-lain', 'revenue', 'credit', 0, NULL),
    ('5-1000', 'Harga Pokok Penjualan', 'expense', 'debit', 0, 'cogs'),
    ('6-1100', 'Beban Gaji', 'expense', 'debit', 0, NULL),
    ('6-1200', 'Beban Sewa', 'expense', 'debit', 0, NULL),
    ('6-1300', 'Beban Listrik, Air & Internet', 'expense', 'debit', 0, NULL),
    ('6-1400', 'Beban Transportasi', 'expense', 'debit', 0, NULL),
    ('6-1500', 'Beban Perlengkapan', 'expense', 'debit', 0, NULL),
    ('6-1600', 'Beban Pemeliharaan', 'expense', 'debit', 0, NULL),
    ('6-1700', 'Beban Penyusutan', 'expense', 'debit', 0, NULL),
    ('6-1900', 'Beban Lain-lain', 'expense', 'debit', 0, NULL),
    ('7-1000', 'Beban Administrasi Bank', 'expense', 'debit', 0, NULL)
)
INSERT INTO finance_accounts (id, code, code_key, name, account_type, normal_balance, cash_bank, role)
SELECT '00000000-0000-4000-8000-0000000' || replace(code, '-', ''),
       code, lower(code), name, account_type, normal_balance, cash_bank, role
FROM seed;
