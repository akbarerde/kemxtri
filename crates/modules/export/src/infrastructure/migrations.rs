//! Schema steps for the `export_` tables.

pub(crate) const MIGRATIONS: &[(u32, &str)] = &[
    (
        1,
        // R4: generation runs.
        "CREATE TABLE export_runs (
        id TEXT PRIMARY KEY NOT NULL,
        wristband_id TEXT NOT NULL,
        project_id TEXT NOT NULL,
        scope TEXT NOT NULL CHECK (scope IN ('all', 'new_rows')),
        first_row INTEGER NOT NULL CHECK (first_row >= 1),
        last_row INTEGER NOT NULL CHECK (last_row >= first_row),
        first_sheet INTEGER NOT NULL CHECK (first_sheet >= 1),
        last_sheet INTEGER NOT NULL CHECK (last_sheet >= first_sheet),
        generated_at_ms INTEGER NOT NULL
    ) STRICT;
    CREATE INDEX export_runs_by_wristband ON export_runs (wristband_id, generated_at_ms);
    CREATE INDEX export_runs_by_time ON export_runs (generated_at_ms);",
    ),
    (
        2,
        // Reprints by sheet range: the scope check gains 'reprint'.
        "CREATE TABLE export_runs_v2 (
        id TEXT PRIMARY KEY NOT NULL,
        wristband_id TEXT NOT NULL,
        project_id TEXT NOT NULL,
        scope TEXT NOT NULL CHECK (scope IN ('all', 'new_rows', 'reprint')),
        first_row INTEGER NOT NULL CHECK (first_row >= 1),
        last_row INTEGER NOT NULL CHECK (last_row >= first_row),
        first_sheet INTEGER NOT NULL CHECK (first_sheet >= 1),
        last_sheet INTEGER NOT NULL CHECK (last_sheet >= first_sheet),
        generated_at_ms INTEGER NOT NULL
    ) STRICT;
    INSERT INTO export_runs_v2 (id, wristband_id, project_id, scope, first_row, last_row,
        first_sheet, last_sheet, generated_at_ms)
        SELECT id, wristband_id, project_id, scope, first_row, last_row,
        first_sheet, last_sheet, generated_at_ms FROM export_runs;
    DROP TABLE export_runs;
    ALTER TABLE export_runs_v2 RENAME TO export_runs;
    CREATE INDEX export_runs_by_wristband ON export_runs (wristband_id, generated_at_ms);
    CREATE INDEX export_runs_by_time ON export_runs (generated_at_ms);",
    ),
];
