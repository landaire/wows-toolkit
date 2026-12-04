-- Twitch chat matches made while a battle was live, by account. The battle's
-- replay may not be indexed yet, or ever, so the roster table alone would
-- miss them. One row per account, battle and login; the key also serves the
-- per-account read.
CREATE TABLE IF NOT EXISTS twitch_detection (
    account_id INTEGER NOT NULL,
    battle_at  INTEGER NOT NULL,
    login      TEXT    NOT NULL,
    PRIMARY KEY (account_id, battle_at, login)
) WITHOUT ROWID;
