//! Battlegrounds 37.2 (Season 15) cards, scripted from the card text and checked against
//! Power.log where a game showed them.

use super::*;
use crate::state::PlayerEffect;

const FREE_TRAVEL_WINNER: &str = "BG30_103";

/// Free Travel Winner's counter: 0 = mission open, 1 = died in the last combat, 2 = done.
const FTW_DIED: i32 = 1;
const FTW_DONE: i32 = 2;

pub fn scripts() -> Vec<(&'static str, Script)> {
    vec![
        // Cut-rate Crewman: Taunt. This costs (2). (The price is in `Game::slot_price`.)
        ("BG37_238", Script { ..E }),
        // Free Travel Winner (37.2): Mission: Once this minion survives combat, get a (2)
        // Triple Reward(s). Like Timewarped Winner, a Winner on the board at turn start is
        // taken to have fought the last combat; a player effect watches its deaths there.
        (
            FREE_TRAVEL_WINNER,
            Script {
                on_event: Some(|c, me, e| {
                    if matches!(e, Event::Played { eid, .. } | Event::Summoned { eid, .. }
                        if *eid == me.eid)
                    {
                        watch_deaths(c, me);
                    }
                }),
                listens: ev::PLAYED | ev::SUMMONED,
                persistent_event: Some(|c, me, e| {
                    if let Event::Died {
                        side, eid, card, ..
                    } = e
                        && *side == me.side
                        && c.combat
                        && db().normal_of(*card) == me.card
                        && let Some(p) = c.owner[me.side]
                        && let Some(m) = c.g.players[p].board.iter_mut().find(|m| m.eid == *eid)
                        && m.counter != FTW_DONE
                    {
                        m.counter = FTW_DIED;
                    }
                }),
                persistent_listens: ev::DIED,
                on_sell: Some(|c, me| {
                    let card = db().normal_of(me.card);
                    let other = c.boards[me.side]
                        .iter()
                        .any(|m| m.eid != me.eid && db().normal_of(m.card) == card);
                    if !other && let Some(p) = c.player(me.side) {
                        p.effects.retain(|x| x.card != card);
                    }
                }),
                start_of_turn: Some(|c, me| {
                    watch_deaths(c, me);
                    let Some(m) = c.minion_mut(me.eid) else {
                        return;
                    };
                    match m.counter {
                        FTW_DONE => {}
                        FTW_DIED => m.counter = 0,
                        _ => {
                            m.counter = FTW_DONE;
                            for _ in 0..me.g() {
                                give_triple_reward(c, me.side);
                            }
                        }
                    }
                }),
                ..E
            },
        ),
    ]
}

fn watch_deaths(c: &mut Ctx, me: Me) {
    let card = db().normal_of(me.card);
    if let Some(p) = c.player(me.side)
        && !p.effects.iter().any(|x| x.card == card)
    {
        p.effects.push(PlayerEffect { card, stacks: 1 });
    }
}
