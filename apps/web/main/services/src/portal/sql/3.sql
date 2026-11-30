CREATE TABLE profiles_new (
      user_id TEXT PRIMARY KEY,
      name TEXT NOT NULL,
      contact_person TEXT NOT NULL DEFAULT '',
      phone TEXT NOT NULL,
      address TEXT NOT NULL DEFAULT '',
      city TEXT NOT NULL DEFAULT '',
      postal_code TEXT NOT NULL DEFAULT '',
      tax_id TEXT NOT NULL DEFAULT '',
      language TEXT NOT NULL DEFAULT 'id' CHECK (language IN ('id','en')),
      updated_at_ms INTEGER NOT NULL
    ) STRICT;
    INSERT INTO profiles_new SELECT * FROM profiles;
    DROP TABLE profiles;
    ALTER TABLE profiles_new RENAME TO profiles;