//! Schema steps for the `artwork_` tables.

pub(crate) const MIGRATIONS: &[(u32, &str)] = &[
    (
        1,
        "CREATE TABLE artwork_artworks (
        wristband_id TEXT PRIMARY KEY NOT NULL,
        sha256 TEXT NOT NULL CHECK (length(sha256) = 64),
        file_name TEXT NOT NULL,
        byte_size INTEGER NOT NULL CHECK (byte_size BETWEEN 1 AND 52428800),
        trim_width_mm REAL NOT NULL,
        trim_height_mm REAL NOT NULL,
        imported_at_ms INTEGER NOT NULL
    ) STRICT;",
    ),
    (
        2,
        // R2: PNG and JPG artwork, and how artwork of another size is placed.
        "ALTER TABLE artwork_artworks ADD COLUMN kind TEXT NOT NULL DEFAULT 'pdf'
        CHECK (kind IN ('pdf', 'png', 'jpeg'));
    ALTER TABLE artwork_artworks ADD COLUMN fit TEXT NOT NULL DEFAULT 'exact'
        CHECK (fit IN ('exact', 'fill', 'fit'));
    ALTER TABLE artwork_artworks ADD COLUMN width_px INTEGER;
    ALTER TABLE artwork_artworks ADD COLUMN height_px INTEGER;",
    ),
];
