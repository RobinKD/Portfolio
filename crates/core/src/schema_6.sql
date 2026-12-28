-- Schema version 6: alerts, and assets to watch.

-- What the user wants to be told. The kind and the side say what the threshold is: a price or a
-- value in the currency, or a percentage without one. Only the value of the portfolio has no asset.
-- A price is as of the day in entered_on, the one of the latest price known when it was entered:
-- later splits adjust it.
CREATE TABLE alert (
    id TEXT PRIMARY KEY,
    kind TEXT NOT NULL,
    side TEXT NOT NULL,
    asset_id TEXT REFERENCES asset (id),
    threshold TEXT NOT NULL,
    currency TEXT,
    entered_on TEXT,
    paused INTEGER NOT NULL,
    note TEXT,
    updated_at TEXT NOT NULL,
    deleted_at TEXT
) STRICT;

-- Assets the user follows, held or not.
CREATE TABLE watched_asset (
    asset_id TEXT PRIMARY KEY REFERENCES asset (id),
    updated_at TEXT NOT NULL,
    deleted_at TEXT
) STRICT;

-- What this device knows of each alert: never merged, and not restored from a backup. It holds for
-- one rule: another one starts again. The dates are local days, except the days of prices.
CREATE TABLE alert_state (
    alert_id TEXT PRIMARY KEY REFERENCES alert (id),
    rule TEXT NOT NULL,
    armed INTEGER NOT NULL,
    reached_on TEXT,
    price_day TEXT,
    fired_on TEXT,
    fired_price_day TEXT,
    fired_value TEXT,
    unseen INTEGER NOT NULL
) STRICT;
