-- Schema version 1. Never edit a released migration: add a new one to MIGRATIONS in store.rs.
--
-- Decimals, dates (YYYY-MM-DD) and timestamps (UTC, fixed width) are TEXT. Rows are never removed:
-- deleted_at marks a deletion so that sync can pass it on. Splits, prices and rates have natural
-- keys, so that the same fact entered on two devices is one row.

CREATE TABLE account (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    currency TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT
) STRICT;

CREATE TABLE asset (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    symbol TEXT,
    kind TEXT NOT NULL,
    currency TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT
) STRICT;

CREATE TABLE "transaction" (
    id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL REFERENCES account (id),
    asset_id TEXT NOT NULL REFERENCES asset (id),
    kind TEXT NOT NULL,
    date TEXT NOT NULL,
    quantity TEXT NOT NULL,
    unit_price TEXT NOT NULL,
    fee TEXT NOT NULL,
    note TEXT,
    updated_at TEXT NOT NULL,
    deleted_at TEXT
) STRICT;

CREATE INDEX transaction_by_asset ON "transaction" (asset_id, account_id);
CREATE INDEX transaction_by_account ON "transaction" (account_id);

CREATE TABLE split (
    asset_id TEXT NOT NULL REFERENCES asset (id),
    date TEXT NOT NULL,
    numerator INTEGER NOT NULL,
    denominator INTEGER NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT,
    PRIMARY KEY (asset_id, date)
) STRICT;

CREATE TABLE price (
    asset_id TEXT NOT NULL REFERENCES asset (id),
    date TEXT NOT NULL,
    price TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT,
    PRIMARY KEY (asset_id, date)
) STRICT;

CREATE TABLE exchange_rate (
    date TEXT PRIMARY KEY,
    usd_per_eur TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT
) STRICT;
