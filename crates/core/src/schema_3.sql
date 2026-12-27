-- Schema version 3: a transaction has its own currencies, and can have a time.
--
-- Until now, its amounts were in the currency of its asset. The table is made again because
-- ALTER TABLE cannot add a column that must have a value but has no default: a default would be
-- wrong for one of the two currencies.

ALTER TABLE "transaction" RENAME TO transaction_2;

CREATE TABLE "transaction" (
    id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL REFERENCES account (id),
    asset_id TEXT NOT NULL REFERENCES asset (id),
    kind TEXT NOT NULL,
    date TEXT NOT NULL,
    -- Local time (HH:MM). It changes no order and no result.
    time TEXT,
    quantity TEXT NOT NULL,
    unit_price TEXT NOT NULL,
    price_currency TEXT NOT NULL,
    fee TEXT NOT NULL,
    fee_currency TEXT NOT NULL,
    note TEXT,
    updated_at TEXT NOT NULL,
    deleted_at TEXT
) STRICT;

-- A transaction without its asset cannot exist. If it did, the empty currency would stop the
-- upgrade instead of losing the row.
INSERT INTO "transaction"
SELECT id, account_id, asset_id, kind, date, NULL, quantity,
       unit_price, (SELECT currency FROM asset WHERE asset.id = asset_id),
       fee, (SELECT currency FROM asset WHERE asset.id = asset_id),
       note, updated_at, deleted_at
FROM transaction_2 ORDER BY rowid;

DROP TABLE transaction_2;

CREATE INDEX transaction_by_asset ON "transaction" (asset_id, account_id);
CREATE INDEX transaction_by_account ON "transaction" (account_id);
