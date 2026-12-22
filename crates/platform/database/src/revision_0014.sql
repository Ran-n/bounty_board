/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 18:21:23.352022
+ Revised: 	2026/12/22 18:21:23.352022
*/

-- What the Python app's Alembic revision 0014 added to 0013, statement for statement as schema.sql has it: the
-- hand-over runs it on a database a 0.15-0.18 copy left at 0013.

CREATE TABLE auto_entry (
	player_id INTEGER NOT NULL, 
	store_event_id INTEGER NOT NULL, 
	armed_at DATETIME NOT NULL, 
	PRIMARY KEY (player_id, store_event_id), 
	FOREIGN KEY(player_id) REFERENCES player (id) ON DELETE CASCADE, 
	FOREIGN KEY(store_event_id) REFERENCES store_event (id) ON DELETE CASCADE
);

CREATE INDEX ix_auto_entry_store_event_id ON auto_entry (store_event_id);
