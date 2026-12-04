//! Battlegrounds 37.2 Undead (Tavern and Timewarp). "Whenever you would summon an excess
//! minion" runs from `Ctx::summon` through `excess_summon`.

use super::*;

const UNHOLY_RITUAL: &str = "BG37_900";
const SKELETON: &str = "BG_ICC_026t";
const TOMB_TURNING: &str = "BG34_888";
const NIGHTMARE: &str = "BG26_055";
const TW_NIGHTMARE: &str = "BG37_Giant_822";
const COLOSSUS: &str = "BG37_039";
const ABOMINATION: &str = "BG30_124";
const CRASHER: &str = "BG30_129";

fn undead_atk(c: &mut Ctx, side: Side, a: i32) {
    c.bump_player_stat(side, |s| s.undead_atk = s.undead_atk.saturating_add(a));
}

/// The card of the minion a Deathrattle runs for (dead or, when triggered, alive).
fn host_card(c: &Ctx, me: Me) -> Option<CardId> {
    c.minion(me.eid)
        .map(|m| m.card)
        .or_else(|| c.dead_record(me.side, me.eid).map(|d| d.card))
}

/// Recurring Nightmare and its Timewarped form: as the minion's own Deathrattle, give a
/// different friendly Undead "Deathrattle: Summon a (Golden) <this>" (a gained Deathrattle of
/// this card); as that gained Deathrattle, summon it.
fn nightmare(c: &mut Ctx, me: Me, own: &str) {
    let own = cid(own);
    let is_own = host_card(c, me).is_some_and(|h| db().normal_of(h) == own);
    if is_own {
        let Some(t) = c.random_friendly(me.side, |m| m.eid != me.eid && m.is(Races::UNDEAD)) else {
            return;
        };
        if let Some(m) = c.minion_mut(t) {
            m.gained_dr.push(me.card);
        }
    } else {
        let card = if me.golden { db().golden_of(own) } else { own };
        let pos = if me.pos == 0 && c.on_board(me.eid) {
            c.pos_right_of(me.eid)
        } else {
            me.pos
        };
        c.summon_card(me.side, pos, card, 1);
    }
}

/// "Whenever you would summon an excess minion": called by `Ctx::summon` when `side`'s board
/// is full (`m` = the minion that didn't fit).
pub fn excess_summon(c: &mut Ctx, side: Side, m: &Minion) {
    let undead = m.is(Races::UNDEAD);
    let (colossus, abom, crasher) = (cid(COLOSSUS), cid(ABOMINATION), cid(CRASHER));
    let watchers: Vec<(EntityId, CardId, i32)> = c.boards[side]
        .iter()
        .filter(|x| x.alive())
        .map(|x| (x.eid, db().normal_of(x.card), if x.golden { 2 } else { 1 }))
        .filter(|x| x.1 == colossus || x.1 == abom || x.1 == crasher)
        .collect();
    for (eid, card, g) in watchers {
        if card == colossus {
            let best = c.boards[side]
                .iter()
                .filter(|x| x.alive())
                .max_by_key(|x| x.hp)
                .map(|x| x.eid);
            if let Some(t) = best {
                c.buff(t, 10 * g, 10 * g);
            }
        } else if card == abom {
            if undead {
                c.buff_perm(side, eid, 6 * g, 6 * g);
            }
        } else {
            for t in c.friendly(side) {
                c.buff_perm(side, t, 2 * g, 2 * g);
            }
        }
    }
}

pub fn scripts() -> Vec<(&'static str, Script)> {
    vec![
        // Unholy Ritual: give an Undead "Deathrattle: Summon two 1/1 Skeletons."
        (
            UNHOLY_RITUAL,
            Script {
                spell: Some(|c, me, t| {
                    if let Some(m) = c.find_any_mut(t) {
                        m.gained_dr.push(me.card);
                    }
                }),
                spell_target: TargetSpec::FriendlyRace(Races::UNDEAD),
                deathrattle: Some(|c, me| summon_n(c, me, SKELETON, 2, false)),
                ..E
            },
        ),
        // Recurring Nightmare (Tier 7 pool).
        (
            NIGHTMARE,
            Script {
                deathrattle: Some(|c, me| nightmare(c, me, NIGHTMARE)),
                ..E
            },
        ),
        // Patrolling Gargoyle: Battlecry: get 1 (2) Unholy Ritual(s).
        (
            "BG37_041",
            Script {
                battlecry: Some(|c, me, _| give_n(c, me.side, UNHOLY_RITUAL, me.g() as usize)),
                ..E
            },
        ),
        // Crypt Crawler: Mission: once 18 friendly minions die, your Undead have +10 (+20)
        // Attack this game.
        (
            "BG37_042",
            Script {
                on_event: Some(|c, me, e| {
                    if !matches!(e, Event::Died { side, eid, .. } if *side == me.side && *eid != me.eid)
                    {
                        return;
                    }
                    let before = c.minion(me.eid).map_or(0, |m| m.counter);
                    if before < 18 && c.counter_perm(me.side, me.eid, 1) >= 18 {
                        undead_atk(c, me.side, 10 * me.g());
                    }
                }),
                listens: ev::DIED,
                shown: Some(|_, sh| vec![18, 10 * sh.g(), (18 - sh.counter()).max(0)]),
                ..E
            },
        ),
        // Graveyard Skulker: Activate (0): destroy another friendly Undead to gain 2 (4) Gold.
        (
            "BG37_870",
            Script {
                activate: Some((
                    0,
                    TargetSpec::FriendlyRaceOther(Races::UNDEAD),
                    |c, me, t| {
                        c.destroy(t);
                        c.resolve_deaths();
                        c.gain_gold(me.side, 2 * me.g());
                    },
                )),
                ..E
            },
        ),
        // Saronite Colossus: excess summons give your highest-Health minion +10/+10
        // (`excess_summon`).
        (COLOSSUS, E),
        // Ossifier: whenever you cast a spell on this, summon 1 (2) 1/1 Skeleton(s) (3 times
        // per turn).
        (
            "BG37_110",
            Script {
                on_event: Some(|c, me, e| {
                    if !aimed_at_me(c, me, e) {
                        return;
                    }
                    let key = db().normal_of(me.card);
                    if c.turn_data(me.side, key) >= 3 {
                        return;
                    }
                    c.add_turn_data(me.side, key, 1);
                    summon_n(c, me, SKELETON, me.g() as usize, false);
                }),
                listens: ev::SPELL_CAST,
                ..E
            },
        ),
        // Scaretaker: Activate (1): cast Unholy Ritual on another Undead (golden: twice).
        (
            "BG37_871",
            Script {
                activate: Some((
                    1,
                    TargetSpec::FriendlyRaceOther(Races::UNDEAD),
                    |c, me, t| {
                        for _ in 0..me.g() {
                            c.cast_spell(me.side, cid(UNHOLY_RITUAL), 0, t, 0);
                        }
                    },
                )),
                ..E
            },
        ),
        // Thundering Abomination (37.2): whenever you summon an Undead, gain +2/+2 (+4/+4)
        // permanently; +6/+6 (+12/+12) if it doesn't fit (`excess_summon`).
        (
            ABOMINATION,
            Script {
                on_event: Some(|c, me, e| {
                    if let Event::Summoned { side, eid } = e
                        && *side == me.side
                        && *eid != me.eid
                        && c.minion(*eid).is_some_and(|m| m.is(Races::UNDEAD))
                    {
                        c.buff_perm(me.side, me.eid, 2 * me.g(), 2 * me.g());
                    }
                }),
                listens: ev::SUMMONED,
                ..E
            },
        ),
        // Wintergrasp Ghoul: Deathrattle: get 1 (2) Tomb Turning(s).
        (
            "BG34_694",
            Script {
                deathrattle: Some(|c, me| give_n(c, me.side, TOMB_TURNING, me.g() as usize)),
                ..E
            },
        ),
        // Shackled Shade: whenever a friendly Deathrattle minion dies, your Undead have +2 (+4)
        // Attack this game.
        (
            "BG37_876",
            Script {
                on_event: Some(|c, me, e| {
                    if let Event::Died { side, card, .. } = e
                        && *side == me.side
                        && db().get(*card).mech.has(Mech::DEATHRATTLE)
                    {
                        undead_atk(c, me.side, 2 * me.g());
                    }
                }),
                listens: ev::DIED,
                ..E
            },
        ),
        // Catacomb Crasher (37.2): excess summons give your minions +2/+2 (+4/+4) permanently
        // (`excess_summon`).
        (CRASHER, E),
        // ------------------------------------------------------------------ Timewarp
        // Timewarped Sergeant: Deathrattle: give your other minions +3 (+6) Health, improved
        // permanently (by the base) each time this gains Attack. `gift_data` = the Attack last
        // seen, `counter` = improvements.
        (
            "BG37_Giant_820",
            Script {
                on_create: Some(|m| m.gift_data = m.atk),
                on_stats: Some(|c, me| {
                    let Some((atk, seen)) = c.minion(me.eid).map(|m| (m.atk, m.gift_data)) else {
                        return;
                    };
                    if atk > seen {
                        c.counter_perm(me.side, me.eid, 1);
                    }
                    if let Some(m) = c.minion_mut(me.eid) {
                        m.gift_data = atk;
                    }
                }),
                deathrattle: Some(|c, me| {
                    let n = c
                        .minion(me.eid)
                        .map(|m| m.counter)
                        .or_else(|| c.dead_record(me.side, me.eid).map(|d| d.counter))
                        .unwrap_or(0);
                    let k = 3 * me.g() * (1 + n);
                    for t in c.friendly_where(me.side, |m| m.eid != me.eid) {
                        c.buff(t, 0, k);
                    }
                }),
                shown: Some(|_, sh| vec![3 * sh.g() * (1 + sh.counter())]),
                ..E
            },
        ),
        // Timewarped Nightmare.
        (
            TW_NIGHTMARE,
            Script {
                deathrattle: Some(|c, me| nightmare(c, me, TW_NIGHTMARE)),
                ..E
            },
        ),
    ]
}
