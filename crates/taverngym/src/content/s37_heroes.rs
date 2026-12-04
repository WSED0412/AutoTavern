//! Battlegrounds 37.2 heroes: Eternus and Vanessa the Ringleader.

use super::*;

/// Eternus's lock: the Timewarp cards wait in hand with this lock until 45 Gold is spent
/// (turn starts count it down by one; it never reaches the normal small locks in a game).
const ETERNUS_LOCK: u8 = 250;
const ETERNUS_GOLD: i32 = 45;

/// Eternus: a card bought in the turn 1 Major Timewarp is locked as it reaches the hand, so it
/// cannot be played that turn (the Hero Power itself hears no events inside the Timewarp).
pub fn eternus_lock_bought(c: &mut Ctx, side: Side, hid: EntityId) {
    let power = cid("BG37_HERO_301p");
    if c.g.turn != 1 {
        return;
    }
    let Some(p) = c.player(side) else { return };
    if p.power_of(power).is_none_or(|h| h.counter >= ETERNUS_GOLD) {
        return;
    }
    if let Some(h) = p.hand.iter_mut().find(|h| h.hid == hid) {
        h.locked = ETERNUS_LOCK;
    }
}

fn passive(s: Script) -> Script {
    Script {
        flags: s.flags | flag::PASSIVE,
        hero_power_uses: 0,
        ..s
    }
}

pub fn scripts() -> Vec<(&'static str, Script)> {
    vec![
        // Eternus, Dawn of the Infinite: skip your first turn to visit the Major Timewarp
        // instead. Lock cards you buy until you spend 45 Gold. Counter = Gold spent since.
        // Taken as: turn 1 has no Gold to recruit with; the cards bought in that visit are
        // the locked ones.
        (
            "BG37_HERO_301p",
            passive(Script {
                start_of_turn: Some(|c, me| {
                    let turn = c.g.turn;
                    if turn == 1 {
                        if let Some(p) = c.player(me.side) {
                            p.gold = 0;
                        }
                        timewarp::open(c, me.side, true);
                    } else if turn == 2
                        && c.power_counter(me.side, me.card) < ETERNUS_GOLD
                        && let Some(p) = c.player(me.side)
                    {
                        for h in p.hand.iter_mut() {
                            h.locked = ETERNUS_LOCK;
                        }
                    }
                }),
                on_event: Some(|c, me, e| {
                    let Event::GoldSpent { side, amount } = e else {
                        return;
                    };
                    if *side != me.side || c.g.turn < 2 {
                        return;
                    }
                    let Some(h) = c.power_mut(me.side, me.card) else {
                        return;
                    };
                    if h.counter >= ETERNUS_GOLD {
                        return;
                    }
                    h.counter = h.counter.saturating_add(*amount);
                    if h.counter >= ETERNUS_GOLD
                        && let Some(p) = c.player(me.side)
                    {
                        for h in p.hand.iter_mut().filter(|h| h.locked > 200) {
                            h.locked = 0;
                        }
                    }
                }),
                listens: ev::GOLD_SPENT,
                shown: Some(|c, sh| {
                    vec![ETERNUS_GOLD, super::heroes::shown_left(c, sh, ETERNUS_GOLD)]
                }),
                ..E
            }),
        ),
        // Vanessa the Ringleader, Strategic Edge (2): Discover a Tier 1 minion, one Tier
        // higher for each minion you've bought this turn (up to your Tavern's Tier 6).
        (
            "BG37_HERO_300p",
            Script {
                hero_power: Some(|c, me, _| {
                    let bought = c.turn_data(me.side, me.card);
                    let tier = (1 + bought).clamp(1, 6) as u8;
                    c.discover_minion(me.side, me.card, 3, |d| d.tier == tier);
                }),
                on_event: Some(|c, me, e| {
                    if let Event::Bought { side, card, .. } = e
                        && *side == me.side
                        && db().get(*card).kind == crate::cards::CardKind::Minion
                    {
                        c.add_turn_data(me.side, me.card, 1);
                    }
                }),
                listens: ev::BOUGHT,
                // "Discover a Tier 1 minion": the Tier it would Discover now.
                shown: Some(|c, sh| vec![(1 + c.turn_data(sh.side, sh.card)).clamp(1, 6)]),
                ..E
            },
        ),
    ]
}
