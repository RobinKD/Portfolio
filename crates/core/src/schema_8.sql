-- Schema version 8: tags, and notes on accounts and assets.

-- Joining a tag to another one deletes it and says in joined_into where its records are now: the
-- links stay as they are, so that those another device still makes to it are not lost. No reference
-- is declared, because the other one can come later in a merge.
CREATE TABLE tag (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    joined_into TEXT,
    updated_at TEXT NOT NULL,
    deleted_at TEXT
) STRICT;

CREATE TABLE asset_tag (
    asset_id TEXT NOT NULL REFERENCES asset (id),
    tag_id TEXT NOT NULL REFERENCES tag (id),
    updated_at TEXT NOT NULL,
    deleted_at TEXT,
    PRIMARY KEY (asset_id, tag_id)
) STRICT;

CREATE TABLE transaction_tag (
    transaction_id TEXT NOT NULL REFERENCES "transaction" (id),
    tag_id TEXT NOT NULL REFERENCES tag (id),
    updated_at TEXT NOT NULL,
    deleted_at TEXT,
    PRIMARY KEY (transaction_id, tag_id)
) STRICT;

CREATE TABLE income_tag (
    income_id TEXT NOT NULL REFERENCES income (id),
    tag_id TEXT NOT NULL REFERENCES tag (id),
    updated_at TEXT NOT NULL,
    deleted_at TEXT,
    PRIMARY KEY (income_id, tag_id)
) STRICT;

-- In tables of their own: a new name on one device and a note on another are two changes, and both
-- stay.
CREATE TABLE account_note (
    account_id TEXT PRIMARY KEY REFERENCES account (id),
    note TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT
) STRICT;

CREATE TABLE asset_note (
    asset_id TEXT PRIMARY KEY REFERENCES asset (id),
    note TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT
) STRICT;
