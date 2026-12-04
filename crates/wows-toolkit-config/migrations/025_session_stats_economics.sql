-- The battle's credits and free experience, for the session totals and charts.
-- NULL when the results did not carry them, and on every row written before
-- these were kept.
ALTER TABLE session_stats ADD COLUMN free_xp INTEGER;
ALTER TABLE session_stats ADD COLUMN gross_credits INTEGER;
-- Signed: a battle can cost more than it earns.
ALTER TABLE session_stats ADD COLUMN net_credits INTEGER;
