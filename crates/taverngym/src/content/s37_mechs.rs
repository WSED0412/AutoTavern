//! Battlegrounds 37.2 Mechs (Tavern and Timewarp). Ancestral Automaton's "this game" count is
//! `PlayerStats::automatons_summoned` (kept by `Ctx::summon`, applied by `engine::bonus_of`).

use super::*;

pub const AUTOMATON: &str = "BG_TTN_401";
const SANCTIFY: &str = "BG33_817";
const REPAIR_JOB: &str = "BG36_624";
const SATELLITE: &str = "BG31_171t";

fn shield_lost(me: Me, e: &Event) -> Option<EntityId> {
    match e {
        Event::ShieldLost { side, eid, .. } if *side == me.side => Some(*eid),
        _ => None,
    }
}

fn magnetized(me: Me, e: &Event) -> Option<EntityId> {
    match e {
        Event::Magnetized { side, host, .. } if *side == me.side => Some(*host),
        _ => None,
    }
}

fn is_magnetic_mech(d: &crate::cards::CardDef) -> bool {
    d.races.intersects(Races::MECH) && d.kw.has(Kw::MAGNETIC)
}

fn get_magnetic_mechs(c: &mut Ctx, side: Side, n: i32) {
    let tier = c.tier(side);
    for _ in 0..n {
        if let Some(x) = c.random_minion(|d| is_magnetic_mech(d) && d.tier <= tier) {
            c.give_card(side, x);
        }
    }
}

fn discover_magnetic(c: &mut Ctx, me: Me) {
    let tier = c.tier(me.side);
    c.discover_minion(me.side, me.card, 3, |d| {
        is_magnetic_mech(d) && d.tier <= tier
    });
}

fn cast(c: &mut Ctx, side: Side, card: &str, target: EntityId) {
    c.cast_spell(side, cid(card), 0, target, 0);
}

fn adjacent(c: &Ctx, eid: EntityId) -> Vec<EntityId> {
    let Some((s, i)) = c.locate(eid) else {
        return vec![];
    };
    [i.checked_sub(1), Some(i + 1)]
        .into_iter()
        .flatten()
        .filter_map(|j| c.boards[s].get(j))
        .filter(|m| m.alive())
        .map(|m| m.eid)
        .collect()
}

pub fn scripts() -> Vec<(&'static str, Script)> {
    vec![
        // Ancestral Automaton: +3/+2 (+6/+4) per other Automaton summoned this game:
        // `engine::bonus_of`.
        (AUTOMATON, E),
        // Sanctify (37.2.2): give your minions with Divine Shield +4/+2.
        (
            SANCTIFY,
            Script {
                spell: Some(|c, me, _| {
                    for t in c.friendly_where(me.side, |m| m.has(Kw::DIVINE_SHIELD)) {
                        c.spell_buff(me, t, 4, 2);
                    }
                }),
                ..E
            },
        ),
        // Prototype Builder: once you have space each combat, summon an Ancestral Automaton
        // (golden: a Golden one) with this minion's Bonus Keywords.
        (
            "BG37_018",
            Script {
                start_of_combat: Some(|c, me| {
                    let card = if me.golden {
                        db().golden_of(cid(AUTOMATON))
                    } else {
                        cid(AUTOMATON)
                    };
                    let kws = c
                        .minion(me.eid)
                        .map_or(Kw::NONE, |m| super::demons::bonus_keywords(m.kw));
                    let mut m = c.new_minion(me.side, card);
                    for k in Kw::BONUS {
                        if kws.has(k) {
                            m.give(k);
                        }
                    }
                    c.when_space(me.side, crate::engine::SpaceReq::Minion(m));
                }),
                ..E
            },
        ),
        // Bot Launcher: Divine Shield. Mission: once 5 friendly minions lose Divine Shield, get
        // 2 (4) random Magnetic Mechs.
        (
            "BG37_180",
            Script {
                on_event: Some(|c, me, e| {
                    if shield_lost(me, e).is_none() {
                        return;
                    }
                    let before = c.minion(me.eid).map_or(0, |m| m.counter);
                    if before < 5 && c.counter_perm(me.side, me.eid, 1) >= 5 {
                        get_magnetic_mechs(c, me.side, 2 * me.g());
                    }
                }),
                listens: ev::SHIELD_LOST,
                shown: Some(|_, sh| vec![5, (5 - sh.counter()).max(0)]),
                ..E
            },
        ),
        // Deflect-o-Bot: Divine Shield. Whenever you summon a Mech during combat, gain +2 (+4)
        // Attack and Divine Shield.
        (
            "BGS_071",
            Script {
                on_event: Some(|c, me, e| {
                    if !c.combat {
                        return;
                    }
                    if let Event::Summoned { side, eid } = e
                        && *side == me.side
                        && *eid != me.eid
                        && c.minion(*eid).is_some_and(|m| m.is(Races::MECH))
                    {
                        c.buff(me.eid, 2 * me.g(), 0);
                        c.give_kw(me.eid, Kw::DIVINE_SHIELD);
                    }
                }),
                listens: ev::SUMMONED,
                ..E
            },
        ),
        // Clunker Junker: Battlecry: choose a friendly Mech; Discover 1 (2) Mech(s) to
        // Magnetize to it (the pick goes onto the Mech, not into the hand).
        (
            "BG29_503",
            Script {
                battlecry: Some(|c, me, t| {
                    if t == 0 {
                        return;
                    }
                    let tier = c.tier(me.side);
                    for _ in 0..me.g() {
                        let options: Vec<Item> = c
                            .minion_options(me.side, 3, |d| is_magnetic_mech(d) && d.tier <= tier)
                            .into_iter()
                            .map(|it| match it {
                                Item::Minion(mut m) => {
                                    m.gift_data = -(t as i32);
                                    Item::Minion(m)
                                }
                                other => other,
                            })
                            .collect();
                        c.offer_discover(me.side, me.card, options);
                    }
                }),
                battlecry_target: TargetSpec::FriendlyRace(Races::MECH),
                discover_pick: Some(|c, side, _source, item| {
                    if let Item::Minion(m) = item.clone()
                        && m.gift_data < 0
                    {
                        let host = (-m.gift_data) as EntityId;
                        if c.on_board(host) {
                            let mut m = m;
                            m.gift_data = 0;
                            crate::recruit::magnetize_onto(c, side, host, m);
                            return None;
                        }
                        let mut m = m;
                        m.gift_data = 0;
                        return Some(Item::Minion(m));
                    }
                    Some(item)
                }),
                ..E
            },
        ),
        // Auto Assembler: Magnetic. Deathrattle: summon an Ancestral Automaton (golden: a
        // Golden one).
        (
            "BG32_172",
            Script {
                deathrattle: Some(|c, me| summon_n(c, me, AUTOMATON, 1, me.golden)),
                ..E
            },
        ),
        // Divine Sparkbot: Taunt, Divine Shield. Deathrattle: get 1 (2) Sanctify.
        (
            "BG33_809",
            Script {
                deathrattle: Some(|c, me| give_n(c, me.side, SANCTIFY, me.g() as usize)),
                ..E
            },
        ),
        // Hammer Hero: after a friendly minion loses Divine Shield, give your minions +1/+1
        // (+2/+2). After you Magnetize, improve this (adds the base again).
        (
            "BG37_019",
            Script {
                on_event: Some(|c, me, e| {
                    if shield_lost(me, e).is_some() {
                        let k = me.g() + c.minion(me.eid).map_or(0, |m| m.counter);
                        for t in c.friendly(me.side) {
                            c.buff(t, k, k);
                        }
                    } else if magnetized(me, e).is_some() {
                        c.counter_perm(me.side, me.eid, me.g());
                    }
                }),
                listens: ev::SHIELD_LOST | ev::MAGNETIZED,
                flags: flag::IMPROVES,
                shown: Some(|_, sh| {
                    let k = sh.g().saturating_add(sh.counter());
                    vec![k, k]
                }),
                ..E
            },
        ),
        // Scrap Scraper: Deathrattle: get 1 (2) random Magnetic Mech(s).
        (
            "BG26_148",
            Script {
                deathrattle: Some(|c, me| get_magnetic_mechs(c, me.side, me.g())),
                ..E
            },
        ),
        // Junk Jouster: after you Magnetize a minion, give your minions +5/+5 (+10/+10).
        (
            "BG34_175",
            Script {
                on_event: Some(|c, me, e| {
                    if magnetized(me, e).is_some() {
                        let k = 5 * me.g();
                        for t in c.friendly(me.side) {
                            c.buff(t, k, k);
                        }
                    }
                }),
                listens: ev::MAGNETIZED,
                ..E
            },
        ),
        // Defense Mechanism: Taunt. Whenever this is attacked, give 1 (2) different friendly
        // minion(s) Divine Shield (other minions without it first).
        (
            "BG37_182",
            Script {
                on_event: Some(|c, me, e| {
                    if !matches!(e, Event::Attacks { defender, .. } if *defender == me.eid) {
                        return;
                    }
                    for _ in 0..me.g() {
                        let t = c.random_friendly(me.side, |m| {
                            m.eid != me.eid && !m.has(Kw::DIVINE_SHIELD)
                        });
                        match t {
                            Some(t) => c.give_kw(t, Kw::DIVINE_SHIELD),
                            None => return,
                        }
                    }
                }),
                listens: ev::ATTACKS,
                ..E
            },
        ),
        // Surging Sanctifier: after you cast a spell on this, cast Sanctify (golden: twice).
        (
            "BG37_173",
            Script {
                on_event: Some(|c, me, e| {
                    if aimed_at_me(c, me, e) {
                        for _ in 0..me.g() {
                            cast(c, me.side, SANCTIFY, 0);
                        }
                    }
                }),
                listens: ev::SPELL_CAST,
                ..E
            },
        ),
        // Light Generator: after a friendly minion loses Divine Shield, your Tavern spells
        // give an extra +1 (+2) Attack this game.
        (
            "BG37_178",
            Script {
                on_event: Some(|c, me, e| {
                    if shield_lost(me, e).is_some()
                        && let Some(p) = c.player(me.side)
                    {
                        p.stats.spell_atk = p.stats.spell_atk.saturating_add(2 * me.g());
                    }
                }),
                listens: ev::SHIELD_LOST,
                ..E
            },
        ),
        // ------------------------------------------------------------------ Timewarp
        // Timewarped Muscle-o-Tron: Mission: Magnetize 3 Mechs to this to double (golden:
        // triple) its stats.
        (
            "BG37_170",
            Script {
                on_event: Some(|c, me, e| {
                    let Event::Magnetized { side, host, card } = e else {
                        return;
                    };
                    if *side != me.side
                        || *host != me.eid
                        || !db().get(*card).races.intersects(Races::MECH)
                    {
                        return;
                    }
                    let before = c.minion(me.eid).map_or(0, |m| m.counter);
                    if before < 3 && c.counter_perm(me.side, me.eid, 1) >= 3 {
                        let Some((a, h)) = c.minion(me.eid).map(|m| (m.atk, m.max_hp)) else {
                            return;
                        };
                        c.buff(me.eid, a * me.g(), h * me.g());
                    }
                }),
                listens: ev::MAGNETIZED,
                shown: Some(|_, sh| vec![3, (3 - sh.counter()).max(0)]),
                ..E
            },
        ),
        // Timewarped Recyclebot: when you sell this, get 1 (2) Magnetic Satellite(s) with this
        // minion's Bonus Keywords and stats.
        (
            "BG37_Giant_170",
            Script {
                on_sell: Some(|c, me| {
                    let Some((a, h, kw)) = c
                        .minion(me.eid)
                        .or_else(|| c.find_any(me.eid))
                        .map(|m| (m.atk, m.max_hp, m.kw))
                    else {
                        return;
                    };
                    let kws = super::demons::bonus_keywords(kw);
                    // 37.2.2: 2 Satellites (golden: 2 Golden ones).
                    let sat = if me.golden {
                        db().golden_of(cid(SATELLITE))
                    } else {
                        cid(SATELLITE)
                    };
                    for _ in 0..2 {
                        let mut m = c.new_minion(me.side, sat);
                        m.set_stats(a, h);
                        for k in Kw::BONUS {
                            if kws.has(k) {
                                m.give(k);
                            }
                        }
                        c.add_to_hand(me.side, Item::Minion(m));
                    }
                }),
                ..E
            },
        ),
        // Timewarped Hardlight: Divine Shield. After a friendly Divine Shield prevents damage,
        // gain that much Attack (golden: twice that). Counted when the shield breaks.
        (
            "BG37_176",
            Script {
                on_event: Some(|c, me, e| {
                    if let Event::ShieldLost {
                        side, prevented, ..
                    } = e
                        && *side == me.side
                        && *prevented > 0
                    {
                        c.buff(me.eid, prevented * me.g(), 0);
                    }
                }),
                listens: ev::SHIELD_LOST,
                ..E
            },
        ),
        // Timewarped Mecherel: Divine Shield. After another friendly minion loses Divine
        // Shield, gain Divine Shield.
        (
            "BG37_181",
            Script {
                on_event: Some(|c, me, e| {
                    if shield_lost(me, e).is_some_and(|t| t != me.eid) {
                        c.give_kw(me.eid, Kw::DIVINE_SHIELD);
                    }
                }),
                listens: ev::SHIELD_LOST,
                ..E
            },
        ),
        // Timewarped Sanctifier: at the end of your turn, cast Sanctify (golden: twice),
        // repeated for each friendly minion with Divine Shield.
        (
            "BG37_Giant_171",
            Script {
                end_of_turn: Some(|c, me| {
                    let n = c
                        .friendly_where(me.side, |m| m.has(Kw::DIVINE_SHIELD))
                        .len() as i32;
                    for _ in 0..me.g() * (1 + n) {
                        cast(c, me.side, SANCTIFY, 0);
                    }
                }),
                ..E
            },
        ),
        // Timewarped Bubblebot: Start of Combat: give adjacent minions Divine Shield; one that
        // already has it takes 2 (3) more hits to break.
        (
            "BG37_Giant_172",
            Script {
                start_of_combat: Some(|c, me| {
                    let extra = (me.g() + 1) as u8;
                    for t in adjacent(c, me.eid) {
                        let Some(m) = c.minion_mut(t) else { continue };
                        if m.has(Kw::DIVINE_SHIELD) {
                            m.shield_hits = m.shield_hits.saturating_add(extra);
                            m.shield_max = m.shield_max.max(m.shield_hits);
                        } else {
                            c.give_kw(t, Kw::DIVINE_SHIELD);
                        }
                    }
                }),
                ..E
            },
        ),
        // Timewarped Clunker: Activate (2): Discover 3 (6) Magnetic Mechs.
        (
            "BG37_Giant_533",
            Script {
                activate: Some((2, TargetSpec::None, |c, me, _| {
                    for _ in 0..3 * me.g() {
                        discover_magnetic(c, me);
                    }
                })),
                ..E
            },
        ),
    ]
}

/// Used by the reworked Rescue Bot and Timewarped Sensei.
pub fn repair_job(c: &mut Ctx, side: Side, target: EntityId) {
    cast(c, side, REPAIR_JOB, target);
}

pub fn adjacent_mechs(c: &Ctx, eid: EntityId) -> Vec<EntityId> {
    adjacent(c, eid)
        .into_iter()
        .filter(|e| c.minion(*e).is_some_and(|m| m.is(Races::MECH)))
        .collect()
}
