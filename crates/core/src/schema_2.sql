-- Schema version 2: prices and exchange rates fetched from a market data service.
--
-- What was there before was entered by hand (fetched = 0). A deleted value with fetched = 0 was
-- deleted by hand: a service may not bring it back.

ALTER TABLE price ADD COLUMN fetched INTEGER NOT NULL DEFAULT 0;
ALTER TABLE exchange_rate ADD COLUMN fetched INTEGER NOT NULL DEFAULT 0;

-- Where the prices of an asset come from. They are complete from fetched_since on, if set.
CREATE TABLE market_link (
    asset_id TEXT PRIMARY KEY REFERENCES asset (id),
    source TEXT NOT NULL,
    symbol TEXT NOT NULL,
    fetched_since TEXT,
    updated_at TEXT NOT NULL,
    deleted_at TEXT
) STRICT;

-- Splits the source reports, and those of them the user chose to ignore.
CREATE TABLE reported_split (
    asset_id TEXT NOT NULL REFERENCES asset (id),
    date TEXT NOT NULL,
    numerator INTEGER NOT NULL,
    denominator INTEGER NOT NULL,
    ignored INTEGER NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT,
    PRIMARY KEY (asset_id, date)
) STRICT;
