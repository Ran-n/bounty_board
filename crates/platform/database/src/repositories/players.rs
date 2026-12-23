/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:46:15.678009
+ Revised: 	2026/12/16 04:46:15.678009
*/

//! Saved players (Python's `SqlPlayerStore`).

use super::{change_one, exec, rows, run};
use crate::Work;
use bounty_board_core::store::StoreError;
use bounty_board_players::player::Player;
use bounty_board_players::ports::PlayerStore;
use rusqlite::{Connection, Row, params};

const COLUMNS: &str = "first_name, last_name, bandai_id, username, email, phone_country, phone, country, \
     birth_date, email_alerts, alert_email, telegram_chat_id, telegram_alerts";

impl PlayerStore for Work {
    fn all(&mut self) -> Result<Vec<Player>, StoreError> {
        let sql = format!("SELECT id, {COLUMNS} FROM player ORDER BY id");
        rows(self.reading(), &sql, [], player)
    }

    fn save(&mut self, player: &Player) -> Result<Player, StoreError> {
        let connection = self.writing()?;
        let id = match player.id {
            None => add(connection, player)?,
            Some(id) => update(connection, id, player)?,
        };
        Ok(Player {
            id: Some(id),
            ..player.clone()
        })
    }

    fn delete(&mut self, player_id: i64) -> Result<(), StoreError> {
        exec(
            self.writing()?,
            "DELETE FROM player WHERE id = ?1",
            [player_id],
        )
    }
}

fn add(connection: &Connection, p: &Player) -> Result<i64, StoreError> {
    let sql = format!(
        "INSERT INTO player ({COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)"
    );
    run(
        connection,
        &sql,
        params![
            p.first_name,
            p.last_name,
            p.bandai_id,
            p.username,
            p.email,
            p.phone_country,
            p.phone,
            p.country,
            p.birth_date,
            p.email_alerts,
            p.alert_email,
            p.telegram_chat_id,
            p.telegram_alerts
        ],
    )
    .map(|_| connection.last_insert_rowid())
}

fn update(connection: &Connection, id: i64, p: &Player) -> Result<i64, StoreError> {
    change_one(
        connection,
        "UPDATE player SET first_name = ?1, last_name = ?2, bandai_id = ?3, username = ?4, email = ?5, \
         phone_country = ?6, phone = ?7, country = ?8, birth_date = ?9, email_alerts = ?10, alert_email = ?11, \
         telegram_chat_id = ?12, telegram_alerts = ?13 WHERE id = ?14",
        params![
            p.first_name,
            p.last_name,
            p.bandai_id,
            p.username,
            p.email,
            p.phone_country,
            p.phone,
            p.country,
            p.birth_date,
            p.email_alerts,
            p.alert_email,
            p.telegram_chat_id,
            p.telegram_alerts,
            id
        ],
        || format!("player {id}"),
    )?;
    Ok(id)
}

fn player(row: &Row<'_>) -> rusqlite::Result<Player> {
    Ok(Player {
        id: Some(row.get(0)?),
        first_name: row.get(1)?,
        last_name: row.get(2)?,
        bandai_id: row.get(3)?,
        username: row.get(4)?,
        email: row.get(5)?,
        phone_country: row.get(6)?,
        phone: row.get(7)?,
        country: row.get(8)?,
        birth_date: row.get(9)?,
        email_alerts: row.get(10)?,
        alert_email: row.get(11)?,
        telegram_chat_id: row.get(12)?,
        telegram_alerts: row.get(13)?,
    })
}
