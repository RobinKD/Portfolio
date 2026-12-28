-- Schema version 4: dividends and interest.

-- One currency for both amounts, which are exactly as the user entered them. A dividend always has
-- an asset; interest can be of an account alone. The tax is part of the gross amount.
CREATE TABLE income (
    id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL REFERENCES account (id),
    asset_id TEXT REFERENCES asset (id),
    kind TEXT NOT NULL,
    date TEXT NOT NULL,
    gross TEXT NOT NULL,
    tax TEXT NOT NULL,
    currency TEXT NOT NULL,
    note TEXT,
    updated_at TEXT NOT NULL,
    deleted_at TEXT
) STRICT;
