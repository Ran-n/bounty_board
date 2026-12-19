/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:23:37.235085
+ Revised: 	2026/12/16 04:46:17.712353
*/

-- The schema the Python app's Alembic migrations built up to their last revision (0015), statement for statement as
-- SQLite keeps it (`sqlite_master`), so a database the Rust app creates and one it took over from the Python app
-- are the same (`test_the_tables_match_the_models`). Rust migrations after it are listed in `migrate.rs`.
--
-- BCNF notes (moved here from the Python app's `adapters/sqlite/tables.py`):
-- - Derived values are never stored: a regional's start/end come from `date_text`, its registration opening from
--   `registration_note`, and "last changed" from `regional_change`.
-- - `notification` rows carry an optional `regional_id` / `page_url` / `store_event_id` / `product_id` reference
--   only, one at most (an alert is about one thing); titles and bodies are what was actually sent (a historical
--   record), not copies of the current event data.
-- - Prizes belong to the tournament *page* (every event on it shares them), so `prize_tier` / `prize_item` and
--   `prize_picture` / `prize_picture_image` hang off `event_page`, not `regional`.
-- - A Regional's tournament type (Regional, Treasure Cup, ...) is derived from its page's title, never stored.
-- - `ticket_price` amount and currency are both set or both NULL (NULL = page read, no price shown); a CHECK
--   enforces it.
-- - Store events (Bandai TCG+) keep TCG+'s own IDs as keys. A store's name and link depend on the store alone, so
--   they live in `store`, not on each event. Fee amount/currency and latitude/longitude are pairs, both set or both
--   NULL. `starts_at` is UTC; `timezone` is the clock TCG+ gave that event's start in, to show local times: an IANA
--   name, or a fixed offset ("+05:30") when the event's clock had no name. It is read per event and nothing makes a
--   store's events share one, so it is no fact about the store.
-- - `attendance` is all key: a row says that player is going to that tournament.
-- - `auto_entry` (a player armed for a store event) keeps only when it was armed: the opening time is the event's
--   `registration_opens_at`, never copied.
-- - A player's automatic entry rules keep their weekdays and event types as rows of `auto_entry_rule_day` and
--   `auto_entry_rule_kind`, not lists in one column; a CHECK ties `store_id` to the "store" scope.
--   `auto_entry_skip` is all key: that player was disarmed by hand for that event.
-- - Products have no ID on the site; `id` is ours and (`link`, `title`) is the other candidate key. Their shop tags
--   are rows of `product_tag` (site order in `position`; (`product_id`, `tag`) the other candidate key), not a list
--   in one column. `announced` records whether the product was news when first seen, decided then (it can't be told
--   later). The time of the latest read of the list is `MAX(product.last_seen)`.
-- - `venue_location` is the geocoding cache: `latitude`/`longitude` are NULL when the lookup found nothing; `country`
--   (ISO code) is empty when the lookup gave none and NULL for rows looked up before countries were kept.
-- - `schema_version` (version_table.sql) holds one row, the version of this schema.
--
-- Times are text, `YYYY-MM-DD HH:MM:SS.ffffff` in UTC (`time.rs`), as SQLAlchemy wrote them; booleans are 0 and 1.

CREATE TABLE check_run (
	id INTEGER NOT NULL, 
	started_at DATETIME NOT NULL, 
	finished_at DATETIME, 
	ok BOOLEAN, 
	pages_found INTEGER NOT NULL, 
	regionals_found INTEGER NOT NULL, 
	alerts INTEGER NOT NULL, 
	error TEXT NOT NULL, store_events_found INTEGER DEFAULT '0' NOT NULL, 
	PRIMARY KEY (id)
);

CREATE INDEX ix_check_run_started_at ON check_run (started_at);

CREATE TABLE event_page (
	url VARCHAR NOT NULL, 
	title VARCHAR NOT NULL, 
	kind VARCHAR NOT NULL, 
	period VARCHAR NOT NULL, 
	first_seen DATETIME NOT NULL, 
	last_seen DATETIME NOT NULL, 
	removed_at DATETIME, 
	PRIMARY KEY (url)
);

CREATE TABLE venue_location (
	"query" VARCHAR NOT NULL, 
	latitude FLOAT, 
	longitude FLOAT, 
	looked_up_at DATETIME NOT NULL, country VARCHAR, 
	PRIMARY KEY ("query")
);

CREATE TABLE event_page_change (
	id INTEGER NOT NULL, 
	page_url VARCHAR NOT NULL, 
	field VARCHAR NOT NULL, 
	old_value TEXT NOT NULL, 
	new_value TEXT NOT NULL, 
	detected_at DATETIME NOT NULL, 
	PRIMARY KEY (id), 
	FOREIGN KEY(page_url) REFERENCES event_page (url) ON DELETE CASCADE
);

CREATE INDEX ix_event_page_change_page_url ON event_page_change (page_url);

CREATE TABLE regional (
	id INTEGER NOT NULL, 
	page_url VARCHAR NOT NULL, 
	region VARCHAR NOT NULL, 
	organizer VARCHAR NOT NULL, 
	date_text VARCHAR NOT NULL, 
	venue VARCHAR NOT NULL, 
	link VARCHAR NOT NULL, 
	registration_note TEXT NOT NULL, 
	first_seen DATETIME NOT NULL, 
	last_seen DATETIME NOT NULL, 
	removed_at DATETIME, 
	PRIMARY KEY (id), 
	FOREIGN KEY(page_url) REFERENCES event_page (url) ON DELETE CASCADE
);

CREATE INDEX ix_regional_page_url ON regional (page_url);

CREATE TABLE regional_change (
	id INTEGER NOT NULL, 
	regional_id INTEGER NOT NULL, 
	field VARCHAR NOT NULL, 
	old_value TEXT NOT NULL, 
	new_value TEXT NOT NULL, 
	detected_at DATETIME NOT NULL, 
	PRIMARY KEY (id), 
	FOREIGN KEY(regional_id) REFERENCES regional (id) ON DELETE CASCADE
);

CREATE INDEX ix_regional_change_regional_id ON regional_change (regional_id);

CREATE TABLE delivery (
	notification_id INTEGER NOT NULL, 
	channel VARCHAR NOT NULL, 
	ok BOOLEAN NOT NULL, 
	error TEXT NOT NULL, 
	attempted_at DATETIME NOT NULL, 
	PRIMARY KEY (notification_id, channel), 
	FOREIGN KEY(notification_id) REFERENCES notification (id) ON DELETE CASCADE
);

CREATE TABLE prize_tier (
	page_url VARCHAR NOT NULL, 
	position INTEGER NOT NULL, 
	label VARCHAR NOT NULL, 
	PRIMARY KEY (page_url, position), 
	FOREIGN KEY(page_url) REFERENCES event_page (url) ON DELETE CASCADE
);

CREATE TABLE prize_item (
	page_url VARCHAR NOT NULL, 
	tier_position INTEGER NOT NULL, 
	position INTEGER NOT NULL, 
	text TEXT NOT NULL, 
	PRIMARY KEY (page_url, tier_position, position), 
	FOREIGN KEY(page_url, tier_position) REFERENCES prize_tier (page_url, position) ON DELETE CASCADE
);

CREATE TABLE prize_picture (
	page_url VARCHAR NOT NULL, 
	position INTEGER NOT NULL, 
	caption VARCHAR NOT NULL, 
	PRIMARY KEY (page_url, position), 
	FOREIGN KEY(page_url) REFERENCES event_page (url) ON DELETE CASCADE
);

CREATE TABLE prize_picture_image (
	page_url VARCHAR NOT NULL, 
	picture_position INTEGER NOT NULL, 
	position INTEGER NOT NULL, 
	url VARCHAR NOT NULL, 
	PRIMARY KEY (page_url, picture_position, position), 
	FOREIGN KEY(page_url, picture_position) REFERENCES prize_picture (page_url, position) ON DELETE CASCADE
);

CREATE TABLE "ticket_price" (
	regional_id INTEGER NOT NULL, 
	amount_minor INTEGER, 
	currency VARCHAR, 
	checked_at DATETIME NOT NULL, 
	PRIMARY KEY (regional_id), 
	CONSTRAINT ck_ticket_price_amount_currency CHECK ((amount_minor IS NULL) = (currency IS NULL)), 
	FOREIGN KEY(regional_id) REFERENCES regional (id) ON DELETE CASCADE
);

CREATE TABLE store (
	id INTEGER NOT NULL, 
	name VARCHAR NOT NULL, 
	link VARCHAR DEFAULT '' NOT NULL, 
	PRIMARY KEY (id)
);

CREATE TABLE store_event (
	id INTEGER NOT NULL, 
	store_id INTEGER NOT NULL, 
	series VARCHAR NOT NULL, 
	starts_at DATETIME NOT NULL, 
	timezone VARCHAR NOT NULL, 
	address VARCHAR NOT NULL, 
	latitude FLOAT, 
	longitude FLOAT, 
	fee_minor INTEGER, 
	fee_currency VARCHAR, 
	capacity INTEGER, 
	lottery BOOLEAN NOT NULL, 
	registration_opens_at DATETIME, 
	cancelled BOOLEAN NOT NULL, 
	listed_at DATETIME, 
	first_seen DATETIME NOT NULL, 
	last_seen DATETIME NOT NULL, 
	removed_at DATETIME, 
	PRIMARY KEY (id), 
	CONSTRAINT ck_store_event_fee CHECK ((fee_minor IS NULL) = (fee_currency IS NULL)), 
	CONSTRAINT ck_store_event_coordinates CHECK ((latitude IS NULL) = (longitude IS NULL)), 
	FOREIGN KEY(store_id) REFERENCES store (id) ON DELETE CASCADE
);

CREATE INDEX ix_store_event_store_id ON store_event (store_id);

CREATE TABLE store_event_change (
	id INTEGER NOT NULL, 
	event_id INTEGER NOT NULL, 
	field VARCHAR NOT NULL, 
	old_value TEXT NOT NULL, 
	new_value TEXT NOT NULL, 
	detected_at DATETIME NOT NULL, 
	PRIMARY KEY (id), 
	FOREIGN KEY(event_id) REFERENCES store_event (id) ON DELETE CASCADE
);

CREATE INDEX ix_store_event_change_event_id ON store_event_change (event_id);

CREATE TABLE attendance (
	regional_id INTEGER NOT NULL, 
	player_id INTEGER NOT NULL, 
	PRIMARY KEY (regional_id, player_id), 
	FOREIGN KEY(regional_id) REFERENCES regional (id) ON DELETE CASCADE, 
	FOREIGN KEY(player_id) REFERENCES player (id) ON DELETE CASCADE
);

CREATE INDEX ix_attendance_player_id ON attendance (player_id);

CREATE TABLE product (
	id INTEGER NOT NULL, 
	link VARCHAR NOT NULL, 
	title VARCHAR NOT NULL, 
	category VARCHAR NOT NULL, 
	release_date DATE, 
	price VARCHAR DEFAULT '' NOT NULL, 
	image VARCHAR DEFAULT '' NOT NULL, 
	announced BOOLEAN DEFAULT 0 NOT NULL, 
	first_seen DATETIME NOT NULL, 
	last_seen DATETIME NOT NULL, 
	PRIMARY KEY (id), 
	CONSTRAINT uq_product_link_title UNIQUE (link, title)
);

CREATE TABLE product_tag (
	product_id INTEGER NOT NULL, 
	position INTEGER NOT NULL, 
	tag VARCHAR NOT NULL, 
	PRIMARY KEY (product_id, position), 
	CONSTRAINT uq_product_tag UNIQUE (product_id, tag), 
	FOREIGN KEY(product_id) REFERENCES product (id) ON DELETE CASCADE
);

CREATE TABLE product_change (
	id INTEGER NOT NULL, 
	product_id INTEGER NOT NULL, 
	field VARCHAR NOT NULL, 
	old_value TEXT NOT NULL, 
	new_value TEXT NOT NULL, 
	detected_at DATETIME NOT NULL, 
	PRIMARY KEY (id), 
	FOREIGN KEY(product_id) REFERENCES product (id) ON DELETE CASCADE
);

CREATE INDEX ix_product_change_product_id ON product_change (product_id);

CREATE TABLE "notification" (
	id INTEGER NOT NULL, 
	created_at DATETIME NOT NULL, 
	kind VARCHAR NOT NULL, 
	title VARCHAR NOT NULL, 
	body TEXT NOT NULL, 
	link VARCHAR NOT NULL, 
	regional_id INTEGER, 
	page_url VARCHAR, 
	read_at DATETIME, 
	store_event_id INTEGER, 
	product_id INTEGER, 
	PRIMARY KEY (id), 
	CONSTRAINT fk_notification_store_event_id FOREIGN KEY(store_event_id) REFERENCES store_event (id) ON DELETE SET NULL, 
	CONSTRAINT fk_notification_product_id FOREIGN KEY(product_id) REFERENCES product (id) ON DELETE SET NULL, 
	FOREIGN KEY(regional_id) REFERENCES regional (id) ON DELETE SET NULL, 
	FOREIGN KEY(page_url) REFERENCES event_page (url) ON DELETE SET NULL
);

CREATE INDEX ix_notification_created_at ON notification (created_at);

CREATE INDEX ix_notification_regional_id ON notification (regional_id);

CREATE INDEX ix_notification_store_event_id ON notification (store_event_id);

CREATE INDEX ix_notification_product_id ON notification (product_id);

CREATE TABLE "player" (
	id INTEGER NOT NULL, 
	first_name VARCHAR NOT NULL, 
	last_name VARCHAR NOT NULL, 
	bandai_id VARCHAR NOT NULL, 
	email VARCHAR NOT NULL, 
	phone VARCHAR NOT NULL, 
	country VARCHAR NOT NULL, 
	birth_date VARCHAR NOT NULL, 
	username VARCHAR DEFAULT ('') NOT NULL, 
	phone_country VARCHAR DEFAULT ('') NOT NULL, 
	email_alerts BOOLEAN DEFAULT 0 NOT NULL, 
	alert_email VARCHAR DEFAULT ('') NOT NULL, 
	telegram_chat_id VARCHAR DEFAULT ('') NOT NULL, 
	telegram_alerts BOOLEAN DEFAULT 0 NOT NULL, 
	PRIMARY KEY (id)
);

CREATE INDEX ix_notification_page_url ON notification (page_url);

CREATE TABLE auto_entry (
	player_id INTEGER NOT NULL, 
	store_event_id INTEGER NOT NULL, 
	armed_at DATETIME NOT NULL, 
	PRIMARY KEY (player_id, store_event_id), 
	FOREIGN KEY(player_id) REFERENCES player (id) ON DELETE CASCADE, 
	FOREIGN KEY(store_event_id) REFERENCES store_event (id) ON DELETE CASCADE
);

CREATE INDEX ix_auto_entry_store_event_id ON auto_entry (store_event_id);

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
