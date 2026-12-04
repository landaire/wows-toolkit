-- The recording player's credits and experience for the battle. Only the
-- recording player's own results carry them, so they live on the record rather
-- than on the shared roster row. NULL when the results did not carry them.
ALTER TABLE replay_record ADD COLUMN self_base_credits INTEGER;
ALTER TABLE replay_record ADD COLUMN self_gross_credits INTEGER;
ALTER TABLE replay_record ADD COLUMN self_battle_cost INTEGER;
-- Signed: a battle can cost more than it earns.
ALTER TABLE replay_record ADD COLUMN self_net_credits INTEGER;
ALTER TABLE replay_record ADD COLUMN self_ship_xp INTEGER;
ALTER TABLE replay_record ADD COLUMN self_free_xp INTEGER;
