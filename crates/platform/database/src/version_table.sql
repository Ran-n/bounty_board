/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:23:37.260618
+ Revised: 	2026/12/16 04:23:37.260618
*/

-- The version of the schema this app keeps, one row (`migrate.rs`). Created by the first migration of a new
-- database, and by the hand-over from the Python app, which drops Alembic's `alembic_version` in the same go.
CREATE TABLE schema_version (
	id INTEGER NOT NULL CHECK (id = 1),
	version INTEGER NOT NULL,
	PRIMARY KEY (id)
);
