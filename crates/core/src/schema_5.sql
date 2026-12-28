-- Schema version 5: things without a market price, and debts.

-- The kind tells whether it is owned or owed. All its values are in its currency.
CREATE TABLE manual_item (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    currency TEXT NOT NULL,
    note TEXT,
    updated_at TEXT NOT NULL,
    deleted_at TEXT
) STRICT;

-- What the user says an item is worth, or what is still owed, at the close of a day: zero or more,
-- also for a debt. Zero once it is sold or repaid.
CREATE TABLE manual_value (
    item_id TEXT NOT NULL REFERENCES manual_item (id),
    date TEXT NOT NULL,
    amount TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT,
    PRIMARY KEY (item_id, date)
) STRICT;
