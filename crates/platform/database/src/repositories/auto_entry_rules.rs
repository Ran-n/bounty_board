/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:46:15.441674
+ Revised: 	2026/12/16 04:46:15.441674
*/

//! Each player's automatic entry rules, and the store events a player was disarmed for by hand, which no rule arms
//! again (Python's `SqlAutoEntryRuleStore`).

use super::{change_one, exec, pairs, rows, run};
use crate::Work;
use bounty_board_core::store::StoreError;
use bounty_board_entries::auto_entry_rules::{AutoEntryRule, RuleScope};
use bounty_board_entries::ports::AutoEntryRuleStore;
use rusqlite::{Connection, params};
use std::collections::{BTreeMap, BTreeSet};

/// A stored rule's ID, and the rule without its days and types (or why it can't be read).
type StoredRule = (i64, Result<AutoEntryRule, StoreError>);

impl AutoEntryRuleStore for Work {
    fn all(&mut self) -> Result<Vec<AutoEntryRule>, StoreError> {
        let connection = self.reading();
        let days = pairs(
            connection,
            "SELECT rule_id, weekday FROM auto_entry_rule_day",
            [],
        );
        let mut days = grouped(days?);
        let kinds = pairs(
            connection,
            "SELECT rule_id, kind FROM auto_entry_rule_kind",
            [],
        );
        let mut kinds = grouped(kinds?);
        let stored = stored_rules(connection)?;
        stored
            .into_iter()
            .map(|(id, rule)| {
                Ok(AutoEntryRule {
                    weekdays: days.remove(&id).unwrap_or_default(),
                    kinds: kinds.remove(&id).unwrap_or_default(),
                    ..rule?
                })
            })
            .collect()
    }

    fn save(&mut self, rule: &AutoEntryRule) -> Result<AutoEntryRule, StoreError> {
        let connection = self.writing()?;
        let scope = rule.scope.as_str();
        let id = match rule.id {
            None => {
                run(
                    connection,
                    "INSERT INTO auto_entry_rule (player_id, scope, store_id, position) VALUES (?1, ?2, ?3, ?4)",
                    params![rule.player_id, scope, rule.store_id, rule.position],
                )?;
                connection.last_insert_rowid()
            }
            Some(id) => {
                change_one(
                    connection,
                    "UPDATE auto_entry_rule SET player_id = ?1, scope = ?2, store_id = ?3, position = ?4 WHERE id = ?5",
                    params![rule.player_id, scope, rule.store_id, rule.position, id],
                    || format!("no automatic entry rule {id}"),
                )?;
                id
            }
        };
        put_days_and_kinds(connection, id, rule).map(|()| AutoEntryRule {
            id: Some(id),
            ..rule.clone()
        })
    }

    fn delete(&mut self, rule_id: i64) -> Result<(), StoreError> {
        let sql = "DELETE FROM auto_entry_rule WHERE id = ?1";
        exec(self.writing()?, sql, [rule_id])
    }

    fn skip(&mut self, player_id: i64, event_id: i64) -> Result<(), StoreError> {
        let sql = "INSERT INTO auto_entry_skip (player_id, store_event_id) VALUES (?1, ?2) \
             ON CONFLICT (player_id, store_event_id) DO NOTHING";
        exec(self.writing()?, sql, [player_id, event_id])
    }

    fn skipped(&mut self) -> Result<BTreeSet<(i64, i64)>, StoreError> {
        let sql = "SELECT player_id, store_event_id FROM auto_entry_skip";
        pairs(self.reading(), sql, []).map(|found| found.into_iter().collect())
    }
}

/// The values of each rule, by rule ID.
fn grouped<T: Ord>(found: Vec<(i64, T)>) -> BTreeMap<i64, BTreeSet<T>> {
    let mut by_rule: BTreeMap<i64, BTreeSet<T>> = BTreeMap::new();
    for (rule, value) in found {
        by_rule.entry(rule).or_default().insert(value);
    }
    by_rule
}

/// The rules without their days and types, each player's in their card's order; a scope this app doesn't know is
/// an error of its own rule, in Python's words.
fn stored_rules(connection: &Connection) -> Result<Vec<StoredRule>, StoreError> {
    rows(
        connection,
        "SELECT id, player_id, scope, store_id, position FROM auto_entry_rule ORDER BY player_id, position, id",
        [],
        |row| {
            let id: i64 = row.get(0)?;
            let scope: String = row.get(2)?;
            let rule = RuleScope::parse(&scope)
                .ok_or_else(|| StoreError::Failed(format!("'{scope}' is not a valid RuleScope")));
            let (player_id, store_id, position) = (row.get(1)?, row.get(3)?, row.get(4)?);
            Ok((
                id,
                rule.map(|scope| AutoEntryRule {
                    player_id,
                    scope,
                    store_id,
                    weekdays: BTreeSet::new(),
                    kinds: BTreeSet::new(),
                    id: Some(id),
                    position,
                }),
            ))
        },
    )
}

/// Replaces the rule's weekdays and event types with `rule`'s, in order.
fn put_days_and_kinds(
    connection: &Connection,
    id: i64,
    rule: &AutoEntryRule,
) -> Result<(), StoreError> {
    let (days, kinds) = ("auto_entry_rule_day", "auto_entry_rule_kind");
    for table in [days, kinds] {
        let sql = format!("DELETE FROM {table} WHERE rule_id = ?1");
        exec(connection, &sql, [id])?;
    }
    let add_day = "INSERT INTO auto_entry_rule_day (rule_id, weekday) VALUES (?1, ?2)";
    let add_kind = "INSERT INTO auto_entry_rule_kind (rule_id, kind) VALUES (?1, ?2)";
    let days = rule.weekdays.iter();
    days.map(|day| exec(connection, add_day, params![id, day]))
        .chain(
            rule.kinds
                .iter()
                .map(|kind| exec(connection, add_kind, params![id, kind])),
        )
        .collect()
}
