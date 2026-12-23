/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:51:27.652766
+ Revised: 	2026/12/15 21:06:10.905032
*/

//! A stored player without an ID: skipped with a word, never taken for another player.

use super::sending;
use crate::Alert;
use crate::dispatch::PlayerDelivery;
use crate::player_alerts::PlayerAlerts;
use crate::tests::world::World;
use crate::text::AlertText;
use bounty_board_core::log_capture::logs_at;
use bounty_board_core::store::{StoreError, UnitOfWork, UnitOfWorkFactory};
use bounty_board_players::testing::MemoryPlayers;
use bounty_board_players::{Attendance, AttendanceStore, Player, PlayerStore, Players};

/// A store whose one player was never given an ID.
#[derive(Clone)]
struct Ghostly;

/// Its transaction: the ghost, and nobody going anywhere.
struct GhostWork {
    ghost: GhostPlayers,
    attendance: MemoryPlayers,
}

struct GhostPlayers;

impl PlayerStore for GhostPlayers {
    fn all(&mut self) -> Result<Vec<Player>, StoreError> {
        Ok(vec![Player {
            id: None,
            email: "ghost@x.test".to_owned(),
            email_alerts: true,
            ..Player::default()
        }])
    }

    fn save(&mut self, _: &Player) -> Result<Player, StoreError> {
        unreachable!("the alerts never save a player")
    }

    fn delete(&mut self, _: i64) -> Result<(), StoreError> {
        unreachable!("the alerts never delete a player")
    }
}

impl UnitOfWorkFactory for Ghostly {
    type Work = GhostWork;

    fn begin(&self) -> Result<GhostWork, StoreError> {
        Ok(GhostWork {
            ghost: GhostPlayers,
            attendance: MemoryPlayers::default(),
        })
    }
}

impl UnitOfWork for GhostWork {
    fn commit(self) -> Result<(), StoreError> {
        Ok(())
    }
}

impl Players for GhostWork {
    fn players(&mut self) -> &mut dyn PlayerStore {
        &mut self.ghost
    }
}

impl Attendance for GhostWork {
    fn attendance(&mut self) -> &mut dyn AttendanceStore {
        &mut self.attendance
    }
}

#[test]
fn unit_a_player_without_an_id_gets_nothing_and_is_logged() {
    let world = World::new();
    let players = PlayerAlerts::new(
        Ghostly,
        vec![world.player_email.clone()],
        world.entries.clone(),
    );
    let alert = Alert {
        player_ids: vec![0], // the ID a missing one used to be read as
        ..AlertText::shared().test()
    };
    let (sent, logged) = logs_at(tracing::Level::WARN, || {
        sending(&world, &[alert], |out| players.send(out))
    });
    assert!(sent.is_empty());
    assert!(world.player_email.sent_to().is_empty());
    assert!(
        logged.contains("a player without an ID was skipped"),
        "{logged}"
    );
}
