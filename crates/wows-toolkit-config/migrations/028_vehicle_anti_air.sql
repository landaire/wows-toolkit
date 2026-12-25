-- Aircraft each player shot down, and the damage their ship's anti-air dealt
-- to aircraft. NULL when the results did not carry them.
ALTER TABLE indexed_vehicle ADD COLUMN planes_killed INTEGER;
ALTER TABLE indexed_vehicle ADD COLUMN anti_air_damage INTEGER;
