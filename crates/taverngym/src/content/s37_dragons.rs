//! Battlegrounds 37.2 Dragons (Tavern and Timewarp). Echoing Roar and Dragonstorm give an
//! "At the end of your turn" effect: the spell card is attached to the minion and its
//! `end_of_turn` runs for the host (as Gruul Rules does).

use super::*;

pub const ECHOING_ROAR: &str = "BG28_814";
pub const DRAGONSTORM: &str = "BG37_311";
const CHROMADRAKES: [&str; 5] = [
    "BG34_634t",
    "BG34_635t",
    "BG34_636t",
    "BG34_637t",
    "BG34_638t",
];

fn attach(c: &mut Ctx, t: EntityId, card: CardId) {
    if let Some(m) = c.minion_mut(t) {
        m.attached.push(card);
    }
}

fn cast_roar(c: &mut Ctx, side: Side, t: EntityId) {
    c.cast_spell(side, cid(ECHOING_ROAR), 0, t, 0);
}

fn random_chromadrake(c: &mut Ctx) -> CardId {
    cid(CHROMADRAKES[c.g.rng.below(CHROMADRAKES.len())])
}

/// Run the end of turn effects of friendly minion `eid` (and its attachments) `times` times.
pub fn trigger_end_of_turn(c: &mut Ctx, side: Side, eid: EntityId, times: u32) {
    let snap: Vec<_> = c
        .board_hook_snapshot(side)
        .into_iter()
        .filter(|x| x.0 == eid)
        .collect();
    c.run_board_hook_on(
        side,
        snap,
        |s| s.end_of_turn,
        times,
        "triggered end of turn",
    );
}

fn buff_dragons(c: &mut Ctx, side: Side, a: i32, h: i32, except: EntityId) {
    for t in c.friendly_where(side, |m| m.is(Races::DRAGON) && m.eid != except) {
        c.buff(t, a, h);
    }
}

pub fn scripts() -> Vec<(&'static str, Script)> {
    vec![
        // Echoing Roar: give a friendly minion "At the end of your turn, gain +3/+3."
        (
            ECHOING_ROAR,
            Script {
                spell: Some(|c, me, t| attach(c, t, me.card)),
                spell_target: TargetSpec::Friendly,
                end_of_turn: Some(|c, me| c.buff(me.eid, 3, 3)),
                ..E
            },
        ),
        // Dragonstorm: give your Dragons "At the end of your turn, gain +2/+2."
        (
            DRAGONSTORM,
            Script {
                spell: Some(|c, me, _| {
                    for t in c.friendly_where(me.side, |m| m.is(Races::DRAGON)) {
                        attach(c, t, me.card);
                    }
                }),
                end_of_turn: Some(|c, me| c.buff(me.eid, 2, 2)),
                ..E
            },
        ),
        // Emerald Proto-Whelp: at the end of your turn, gain +1/+1 (+2/+2).
        (
            "BG28_590",
            Script {
                end_of_turn: Some(|c, me| c.buff(me.eid, me.g(), me.g())),
                ..E
            },
        ),
        // Future Fighter: at the end of your turn, the next 1 (2) Battlecry minion(s) you buy
        // cost (1) less (`PlayerStats::battlecry_discounts`, used in `slot_price`).
        (
            "BG37_009",
            Script {
                end_of_turn: Some(|c, me| {
                    if let Some(p) = c.player(me.side) {
                        p.stats.battlecry_discounts += me.g();
                    }
                }),
                ..E
            },
        ),
        // Reverber Drake: Battlecry: cast Echoing Roar on a friendly Dragon (golden: twice).
        (
            "BG31_300",
            Script {
                battlecry: Some(|c, me, t| {
                    if t == 0 {
                        return;
                    }
                    for _ in 0..me.g() {
                        cast_roar(c, me.side, t);
                    }
                }),
                battlecry_target: TargetSpec::FriendlyRace(Races::DRAGON),
                ..E
            },
        ),
        // Twilight Traverser: at the end of your turn, get 1 (2) random Chromadrake(s).
        (
            "BG37_012",
            Script {
                end_of_turn: Some(|c, me| {
                    for _ in 0..me.g() {
                        let d = random_chromadrake(c);
                        c.give_card(me.side, d);
                    }
                }),
                ..E
            },
        ),
        // Timeless Mount: Deathrattle and Rally: get 1 (2) Echoing Roar(s).
        (
            "BG37_304",
            Script {
                deathrattle: Some(|c, me| give_n(c, me.side, ECHOING_ROAR, me.g() as usize)),
                rally: Some(|c, me, _| give_n(c, me.side, ECHOING_ROAR, me.g() as usize)),
                ..E
            },
        ),
        // Nether Drake (37.2): at the end of your turn, give your Dragons +2/+2 (+4/+4) and
        // improve this (each improvement adds the base again).
        (
            "BG24_003",
            Script {
                end_of_turn: Some(|c, me| {
                    let k = 2 * (me.g() + c.minion(me.eid).map_or(0, |m| m.counter));
                    buff_dragons(c, me.side, k, k, 0);
                    c.counter_perm(me.side, me.eid, me.g());
                }),
                flags: flag::IMPROVES,
                shown: Some(|_, sh| {
                    let k = 2 * sh.g().saturating_add(sh.counter());
                    vec![k, k]
                }),
                ..E
            },
        ),
        // Ignition Specialist: at the end of your turn, get 2 (4) random Tavern spells.
        (
            "BG28_595",
            Script {
                end_of_turn: Some(|c, me| {
                    let tier = c.tier(me.side);
                    for _ in 0..2 * me.g() {
                        if let Some(s) = c.random_spell(|d| d.tier <= tier) {
                            c.give_card(me.side, s);
                        }
                    }
                }),
                ..E
            },
        ),
        // Efficient Engineer (37.2): Activate (1): trigger another friendly minion's end of
        // turn effects (golden: twice).
        (
            "BG31_301",
            Script {
                activate: Some((1, TargetSpec::FriendlyOther, |c, me, t| {
                    trigger_end_of_turn(c, me.side, t, me.g() as u32)
                })),
                ..E
            },
        ),
        // Fire-forged Evoker: Start of Combat: give your Dragons +2/+2 (+4/+4). Improves
        // permanently after you cast a Tavern spell (adds the base again).
        (
            "BG32_822",
            Script {
                start_of_combat: Some(|c, me| {
                    let k = 2 * (me.g() + c.minion(me.eid).map_or(0, |m| m.counter));
                    buff_dragons(c, me.side, k, k, 0);
                }),
                on_event: Some(|c, me, e| {
                    if matches!(e, Event::SpellCast { side, tavern: true, .. } if *side == me.side)
                    {
                        c.counter_perm(me.side, me.eid, me.g());
                    }
                }),
                listens: ev::SPELL_CAST,
                flags: flag::IMPROVES,
                shown: Some(|_, sh| {
                    let k = 2 * sh.g().saturating_add(sh.counter());
                    vec![k, k]
                }),
                ..E
            },
        ),
        // Scaled Sovereign: Activate (2): cast Dragonstorm (golden: twice). After you play a
        // Dragon, refresh this.
        (
            "BG37_011",
            Script {
                activate: Some((2, TargetSpec::None, |c, me, _| {
                    for _ in 0..me.g() {
                        c.cast_spell(me.side, cid(DRAGONSTORM), 0, 0, 0);
                    }
                })),
                on_event: Some(|c, me, e| {
                    if let Event::Played { side, eid, played } = e
                        && *side == me.side
                        && *eid != me.eid
                        && played.races.intersects(Races::DRAGON)
                        && let Some(m) = c.minion_mut(me.eid)
                    {
                        m.activations = 0;
                    }
                }),
                listens: ev::PLAYED,
                ..E
            },
        ),
        // ------------------------------------------------------------------ Timewarp
        // Timewarped Reverber Drake: Activate (0): cast Echoing Roar on this and another
        // friendly minion (golden: twice).
        (
            "BG37_Giant_306",
            Script {
                activate: Some((0, TargetSpec::FriendlyOther, |c, me, t| {
                    for _ in 0..me.g() {
                        cast_roar(c, me.side, me.eid);
                        cast_roar(c, me.side, t);
                    }
                })),
                ..E
            },
        ),
        // Timewarped Traverser: at the end of your turn, get 1 (2) random Chromadrake(s) and
        // trigger their Battlecries (run from the hand: no minion of their own).
        (
            "BG37_Giant_307",
            Script {
                end_of_turn: Some(|c, me| {
                    for _ in 0..me.g() {
                        let d = random_chromadrake(c);
                        c.give_card(me.side, d);
                        if let Some(bc) = script(d).and_then(|s| s.battlecry) {
                            let m = Me {
                                side: me.side,
                                eid: 0,
                                card: d,
                                golden: false,
                                opt: 0,
                                pos: 0,
                                data: 0,
                            };
                            bc(c, m, 0);
                        }
                    }
                }),
                ..E
            },
        ),
        // Timewarped Mount: Battlecry, Deathrattle and Rally: get 1 (2) Dragonstorm(s).
        (
            "BG37_Giant_400",
            Script {
                battlecry: Some(|c, me, _| give_n(c, me.side, DRAGONSTORM, me.g() as usize)),
                deathrattle: Some(|c, me| give_n(c, me.side, DRAGONSTORM, me.g() as usize)),
                rally: Some(|c, me, _| give_n(c, me.side, DRAGONSTORM, me.g() as usize)),
                ..E
            },
        ),
        // Timewarped Engineer: Activate (3): trigger all friendly end of turn effects (golden:
        // twice).
        (
            "BG37_Giant_401",
            Script {
                activate: Some((3, TargetSpec::None, |c, me, _| {
                    c.run_board_hook(
                        me.side,
                        |s| s.end_of_turn,
                        me.g() as u32,
                        "triggered end of turn",
                    )
                })),
                ..E
            },
        ),
        // Timewarped Future Fighter: Battlecry minions in the Tavern cost (1) (2) less:
        // `slot_price`.
        ("BG37_Giant_402", E),
        // Timewarped Murozond: Activate (0): Discover 1 (2) 2-Cost card(s) from the Major
        // Timewarp.
        (
            "BG37_Giant_893",
            Script {
                activate: Some((0, TargetSpec::None, |c, me, _| {
                    for _ in 0..me.g() {
                        let cards = timewarp::discover_cards(c, me.side, true, 2, 3, false);
                        let options: Vec<Item> = cards
                            .into_iter()
                            .map(|x| {
                                if db().get(x).is_minion() {
                                    Item::Minion(c.new_minion(me.side, x))
                                } else {
                                    Item::spell(x)
                                }
                            })
                            .collect();
                        c.offer_discover(me.side, me.card, options);
                    }
                })),
                ..E
            },
        ),
    ]
}
