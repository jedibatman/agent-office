-- Schema version 7: the folder where the agent host keeps its records of a
-- session gets a neutral name. A plain rename: every row keeps its value.

ALTER TABLE sessions RENAME COLUMN config_dir TO records_dir;
