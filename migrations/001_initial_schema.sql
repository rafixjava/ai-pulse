-- AI Pulse initial database schema
-- Note: SQLx runs migrations inside transactions; foreign keys are also enforced
-- on every connection via SqliteConnectOptions::foreign_keys(true).

-- Core table for all entries (sectors, policies, models).
-- Unverified entries default to is_draft = 1 and verified_at = NULL, and are
-- strictly excluded from all public pages, counts, and charts.
CREATE TABLE entries (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    slug        TEXT    NOT NULL UNIQUE,
    title       TEXT    NOT NULL,
    summary     TEXT    NOT NULL,
    body        TEXT,
    entry_date  TEXT    NOT NULL CHECK (
                    entry_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'
                ),
    category    TEXT    NOT NULL CHECK (category IN ('sector', 'policy', 'model')),
    sector      TEXT    CHECK (
                    (category = 'sector' AND sector IS NOT NULL AND sector IN (
                        'healthcare', 'education', 'software', 'robotics',
                        'finance', 'agriculture', 'science', 'defence'
                    ))
                    OR (category != 'sector' AND sector IS NULL)
                ),
    source_url  TEXT    NOT NULL CHECK (
                    source_url LIKE 'https://%' OR source_url LIKE 'http://%'
                ),
    source_name TEXT,
    is_draft    INTEGER NOT NULL DEFAULT 1 CHECK (is_draft IN (0, 1)),
    verified_at TEXT,
    created_at  TEXT    NOT NULL,
    updated_at  TEXT    NOT NULL
);

CREATE INDEX idx_entries_public_date
    ON entries (is_draft, entry_date DESC, id DESC);

CREATE INDEX idx_entries_category_sector
    ON entries (is_draft, category, sector, entry_date DESC);

-- Extension table for category = 'policy'.
-- policy_year is intentionally NOT stored separately: it is derived from the
-- parent entry's entry_date via CAST(substr(entries.entry_date, 1, 4) AS INTEGER).
-- For policies, entry_date records the date of the policy's current milestone
-- matching its status (proposed, adopted, passed, in_force, or repealed).
CREATE TABLE policy_details (
    entry_id        INTEGER PRIMARY KEY REFERENCES entries(id) ON DELETE CASCADE,
    country         TEXT    NOT NULL,
    country_code    TEXT,
    status          TEXT    NOT NULL CHECK (
                        status IN ('proposed', 'adopted', 'passed', 'in_force', 'repealed')
                    ),
    instrument_type TEXT,
    issuing_body    TEXT
);

CREATE INDEX idx_policy_filters
    ON policy_details (country, status);

-- Extension table for category = 'model'.
CREATE TABLE model_details (
    entry_id     INTEGER PRIMARY KEY REFERENCES entries(id) ON DELETE CASCADE,
    company      TEXT NOT NULL,
    model_family TEXT,
    capabilities TEXT NOT NULL,
    license      TEXT,
    release_type TEXT
);

CREATE INDEX idx_model_company
    ON model_details (company);

-- Full-text search index (FTS5). Kept in sync inside write transactions.
-- Public search always joins `entries` with `WHERE entries.is_draft = 0`.
CREATE VIRTUAL TABLE entries_fts USING fts5(
    entry_id UNINDEXED,
    title,
    summary,
    body,
    source_name,
    sector,
    country,
    company,
    capabilities,
    tokenize = 'porter unicode61'
);

-- Admin sessions. The cookie stores a random CSPRNG token; only its SHA-256 hex
-- digest is stored here.
CREATE TABLE admin_sessions (
    token_hash TEXT PRIMARY KEY,
    csrf_token TEXT NOT NULL,
    created_at TEXT NOT NULL,
    expires_at TEXT NOT NULL
);
