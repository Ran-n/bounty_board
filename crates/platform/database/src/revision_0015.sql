/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 18:21:23.391884
+ Revised: 	2026/12/22 18:21:23.391884
*/

-- What the Python app's Alembic revision 0015 added to 0014, statement for statement as schema.sql has it: the
-- hand-over runs it on a database left at 0013 or 0014.

CREATE TABLE auto_entry_rule (
	id INTEGER NOT NULL, 
	player_id INTEGER NOT NULL, 
	scope VARCHAR NOT NULL, 
	store_id INTEGER, 
	position INTEGER NOT NULL, 
	PRIMARY KEY (id), 
	CONSTRAINT ck_auto_entry_rule_scope CHECK (scope IN ('store', 'favourites', 'radius')), 
	CONSTRAINT ck_auto_entry_rule_store CHECK ((scope = 'store') = (store_id IS NOT NULL)), 
	FOREIGN KEY(player_id) REFERENCES player (id) ON DELETE CASCADE, 
	FOREIGN KEY(store_id) REFERENCES store (id) ON DELETE CASCADE
);

CREATE INDEX ix_auto_entry_rule_player_id ON auto_entry_rule (player_id);

CREATE INDEX ix_auto_entry_rule_store_id ON auto_entry_rule (store_id);

CREATE TABLE auto_entry_rule_day (
	rule_id INTEGER NOT NULL, 
	weekday INTEGER NOT NULL, 
	PRIMARY KEY (rule_id, weekday), 
	CONSTRAINT ck_auto_entry_rule_day_weekday CHECK (weekday BETWEEN 0 AND 6), 
	FOREIGN KEY(rule_id) REFERENCES auto_entry_rule (id) ON DELETE CASCADE
);

CREATE TABLE auto_entry_rule_kind (
	rule_id INTEGER NOT NULL, 
	kind VARCHAR NOT NULL, 
	PRIMARY KEY (rule_id, kind), 
	FOREIGN KEY(rule_id) REFERENCES auto_entry_rule (id) ON DELETE CASCADE
);

CREATE TABLE auto_entry_skip (
	player_id INTEGER NOT NULL, 
	store_event_id INTEGER NOT NULL, 
	PRIMARY KEY (player_id, store_event_id), 
	FOREIGN KEY(player_id) REFERENCES player (id) ON DELETE CASCADE, 
	FOREIGN KEY(store_event_id) REFERENCES store_event (id) ON DELETE CASCADE
);

CREATE INDEX ix_auto_entry_skip_store_event_id ON auto_entry_skip (store_event_id);
