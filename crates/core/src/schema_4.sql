-- Schema version 4: dividends, interest and cash.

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

-- What the user knows about the cash of an account: a balance at the close of a day, a deposit or a
-- withdrawal. Only a balance can be zero or negative; the kind tells what the others do.
CREATE TABLE cash_entry (
    id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL REFERENCES account (id),
    kind TEXT NOT NULL,
    date TEXT NOT NULL,
    amount TEXT NOT NULL,
    currency TEXT NOT NULL,
    note TEXT,
    updated_at TEXT NOT NULL,
    deleted_at TEXT
) STRICT;

-- Dividends per unit that the source reports, by first day without them, in the currency of the
-- asset and adjusted for later splits like its prices.
CREATE TABLE reported_dividend (
    asset_id TEXT NOT NULL REFERENCES asset (id),
    date TEXT NOT NULL,
    amount TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT,
    PRIMARY KEY (asset_id, date)
) STRICT;

-- What the user decided about a reported dividend in an account: the income it became, or none if
-- they ignored it. It stays when this income is deleted, so that the dividend is not proposed again.
CREATE TABLE dividend_answer (
    account_id TEXT NOT NULL REFERENCES account (id),
    asset_id TEXT NOT NULL REFERENCES asset (id),
    date TEXT NOT NULL,
    income_id TEXT REFERENCES income (id),
    updated_at TEXT NOT NULL,
    deleted_at TEXT,
    PRIMARY KEY (account_id, asset_id, date)
) STRICT;

-- Whether the source was already asked for the dividends since fetched_since. Until version 4, it
-- was only asked for prices and splits.
ALTER TABLE market_link ADD COLUMN with_dividends INTEGER NOT NULL DEFAULT 0;
