-- A name the reader gave a tracked account, shown in place of the in-game name.
-- NULL for an account without one.
ALTER TABLE tracked_player ADD COLUMN nickname TEXT;
