-- Final shape of Console's SQLite schema, with audit columns and a version
-- on the records people edit (accounts, expenses, manual journal drafts).

CREATE TABLE finance.accounts (
    id TEXT PRIMARY KEY,
    code TEXT NOT NULL CHECK (length(code) BETWEEN 1 AND 20),
    code_key TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 80),
    account_type TEXT NOT NULL CHECK (account_type IN ('asset', 'liability', 'equity', 'revenue', 'expense')),
    normal_balance TEXT NOT NULL CHECK (normal_balance IN ('debit', 'credit')),
    parent_id TEXT REFERENCES finance.accounts (id),
    cash_bank BOOLEAN NOT NULL CHECK (NOT cash_bank OR account_type = 'asset'),
    active BOOLEAN NOT NULL DEFAULT TRUE,
    role TEXT UNIQUE CHECK (role IN (
        'cash', 'bank', 'receivable', 'inventory', 'vat_in', 'payable',
        'unbilled_payable', 'vat_out', 'owner_equity', 'retained_earnings',
        'opening_balance', 'sales', 'cogs'
    )),
    version BIGINT NOT NULL DEFAULT 1,
    changed_by TEXT NOT NULL,
    changed_at_ms BIGINT NOT NULL,
    CHECK (role IS NULL OR active)
);
CREATE INDEX finance_accounts_parent ON finance.accounts (parent_id);

CREATE TABLE finance.entries (
    id TEXT PRIMARY KEY,
    number TEXT NOT NULL UNIQUE,
    date TEXT NOT NULL,
    memo TEXT NOT NULL CHECK (length(memo) <= 200),
    source TEXT NOT NULL,
    source_id TEXT,
    status TEXT NOT NULL CHECK (status IN ('draft', 'posted', 'reversed')),
    reversal_of TEXT UNIQUE REFERENCES finance.entries (id),
    deleted BOOLEAN NOT NULL DEFAULT FALSE,
    version BIGINT NOT NULL DEFAULT 1,
    changed_by TEXT NOT NULL,
    changed_at_ms BIGINT NOT NULL,
    CHECK ((source = 'manual') = (source_id IS NULL)),
    CHECK (status != 'draft' OR (source = 'manual' AND reversal_of IS NULL)),
    CHECK (NOT deleted OR status = 'draft')
);
CREATE INDEX finance_entries_date ON finance.entries (date, id);
CREATE UNIQUE INDEX finance_entry_by_source ON finance.entries (source, source_id)
    WHERE reversal_of IS NULL AND source_id IS NOT NULL AND source != 'opening';
CREATE UNIQUE INDEX finance_current_opening ON finance.entries (source_id)
    WHERE source = 'opening' AND status = 'posted' AND reversal_of IS NULL;

CREATE TABLE finance.entry_lines (
    entry_id TEXT NOT NULL REFERENCES finance.entries (id),
    position BIGINT NOT NULL,
    account_id TEXT REFERENCES finance.accounts (id) ON DELETE SET NULL,
    debit_sen BIGINT NOT NULL,
    credit_sen BIGINT NOT NULL,
    memo TEXT NOT NULL CHECK (length(memo) <= 120),
    changed_by TEXT NOT NULL,
    changed_at_ms BIGINT NOT NULL,
    PRIMARY KEY (entry_id, position),
    CHECK (debit_sen >= 0 AND credit_sen >= 0 AND (debit_sen = 0) <> (credit_sen = 0))
);
CREATE INDEX finance_entry_lines_account ON finance.entry_lines (account_id, entry_id);

CREATE TABLE finance.transfers (
    id TEXT PRIMARY KEY,
    number TEXT NOT NULL UNIQUE,
    date TEXT NOT NULL,
    from_account_id TEXT NOT NULL REFERENCES finance.accounts (id),
    to_account_id TEXT NOT NULL REFERENCES finance.accounts (id),
    amount_sen BIGINT NOT NULL CHECK (amount_sen > 0),
    memo TEXT NOT NULL CHECK (length(memo) <= 200),
    entry_id TEXT NOT NULL UNIQUE REFERENCES finance.entries (id),
    status TEXT NOT NULL CHECK (status IN ('posted', 'void')),
    changed_by TEXT NOT NULL,
    changed_at_ms BIGINT NOT NULL,
    CHECK (from_account_id <> to_account_id)
);
CREATE INDEX finance_transfers_date ON finance.transfers (date, id);

CREATE TABLE finance.expenses (
    id TEXT PRIMARY KEY,
    number TEXT NOT NULL UNIQUE,
    date TEXT NOT NULL,
    expense_account_id TEXT REFERENCES finance.accounts (id) ON DELETE SET NULL,
    paid_from_id TEXT REFERENCES finance.accounts (id) ON DELETE SET NULL,
    amount_sen BIGINT NOT NULL DEFAULT 0 CHECK (amount_sen >= 0),
    vat_bp BIGINT CHECK (vat_bp BETWEEN 0 AND 10000),
    supplier_id TEXT,
    supplier_code TEXT,
    supplier_name TEXT,
    reference TEXT NOT NULL DEFAULT '' CHECK (length(reference) <= 60),
    notes TEXT NOT NULL DEFAULT '' CHECK (length(notes) <= 500),
    entry_id TEXT UNIQUE REFERENCES finance.entries (id),
    status TEXT NOT NULL CHECK (status IN ('draft', 'posted', 'void')),
    deleted BOOLEAN NOT NULL DEFAULT FALSE,
    version BIGINT NOT NULL DEFAULT 1,
    changed_by TEXT NOT NULL,
    changed_at_ms BIGINT NOT NULL,
    CHECK ((status = 'draft') = (entry_id IS NULL)),
    CHECK (NOT deleted OR status = 'draft'),
    CHECK ((supplier_id IS NULL) = (supplier_code IS NULL) AND
           (supplier_id IS NULL) = (supplier_name IS NULL))
);
CREATE INDEX finance_expenses_date ON finance.expenses (date, id);
CREATE INDEX finance_expenses_supplier ON finance.expenses (supplier_id);

CREATE VIEW finance.posted_lines AS
    SELECT e.id AS entry_id, e.number, e.date, e.memo AS entry_memo, e.source,
           l.account_id, l.position, l.debit_sen, l.credit_sen, l.memo
    FROM finance.entry_lines l JOIN finance.entries e ON e.id = l.entry_id
    WHERE e.status IN ('posted', 'reversed');

WITH seed(code, name, account_type, normal_balance, cash_bank, role) AS (VALUES
    ('1-1100', 'Kas', 'asset', 'debit', TRUE, 'cash'),
    ('1-1200', 'Bank', 'asset', 'debit', TRUE, 'bank'),
    ('1-1300', 'Piutang Usaha', 'asset', 'debit', FALSE, 'receivable'),
    ('1-1400', 'Persediaan', 'asset', 'debit', FALSE, 'inventory'),
    ('1-1500', 'PPN Masukan', 'asset', 'debit', FALSE, 'vat_in'),
    ('1-1600', 'Uang Muka Pembelian', 'asset', 'debit', FALSE, NULL),
    ('1-2100', 'Aset Tetap', 'asset', 'debit', FALSE, NULL),
    ('1-2200', 'Akumulasi Penyusutan', 'asset', 'credit', FALSE, NULL),
    ('2-1100', 'Utang Usaha', 'liability', 'credit', FALSE, 'payable'),
    ('2-1110', 'Utang Pembelian Belum Ditagih', 'liability', 'credit', FALSE, 'unbilled_payable'),
    ('2-1200', 'PPN Keluaran', 'liability', 'credit', FALSE, 'vat_out'),
    ('2-1300', 'Utang Lain-lain', 'liability', 'credit', FALSE, NULL),
    ('3-1000', 'Modal Pemilik', 'equity', 'credit', FALSE, 'owner_equity'),
    ('3-2000', 'Prive', 'equity', 'debit', FALSE, NULL),
    ('3-3000', 'Laba Ditahan', 'equity', 'credit', FALSE, 'retained_earnings'),
    ('3-9000', 'Ekuitas Saldo Awal', 'equity', 'credit', FALSE, 'opening_balance'),
    ('4-1000', 'Penjualan', 'revenue', 'credit', FALSE, 'sales'),
    ('4-9000', 'Pendapatan Lain-lain', 'revenue', 'credit', FALSE, NULL),
    ('5-1000', 'Harga Pokok Penjualan', 'expense', 'debit', FALSE, 'cogs'),
    ('6-1100', 'Beban Gaji', 'expense', 'debit', FALSE, NULL),
    ('6-1200', 'Beban Sewa', 'expense', 'debit', FALSE, NULL),
    ('6-1300', 'Beban Listrik, Air & Internet', 'expense', 'debit', FALSE, NULL),
    ('6-1400', 'Beban Transportasi', 'expense', 'debit', FALSE, NULL),
    ('6-1500', 'Beban Perlengkapan', 'expense', 'debit', FALSE, NULL),
    ('6-1600', 'Beban Pemeliharaan', 'expense', 'debit', FALSE, NULL),
    ('6-1700', 'Beban Penyusutan', 'expense', 'debit', FALSE, NULL),
    ('6-1900', 'Beban Lain-lain', 'expense', 'debit', FALSE, NULL),
    ('7-1000', 'Beban Administrasi Bank', 'expense', 'debit', FALSE, NULL)
)
INSERT INTO finance.accounts
    (id, code, code_key, name, account_type, normal_balance, cash_bank, role, changed_by, changed_at_ms)
SELECT '00000000-0000-4000-8000-0000000' || replace(code, '-', ''),
       code, lower(code), name, account_type, normal_balance, cash_bank, role, 'system', 0
FROM seed;
