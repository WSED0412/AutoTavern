//! Battlegrounds 37.2 Aberrations: Deity, discard and Growing Ooze cards (Tavern and
//! Timewarp). Numbers from the client data; where the text leaves an amount open
//! ("Improved by each card you've discarded") each discard adds the base amount once.

use super::*;

pub const GROWING_OOZE: &str = "BG36_305";
const REPLICATOR: &str = "BG37_515";

fn discarded(c: &Ctx, side: Side) -> i32 {
    c.player_ref(side).map_or(0, |p| p.stats.cards_discarded)
}

fn deity_stats(c: &Ctx, side: Side) -> (i32, i32) {
    c.player_ref(side)
        .and_then(|p| p.deity.as_ref())
        .map_or((0, 0), |d| (d.atk, d.hp))
}

/// Growing Ooze discarded: your minions and Deity get +2/+1, plus +2/+1 for each earlier
/// Growing Ooze discarded this game ("Improve future Growing Oozes").
pub fn growing_ooze_discarded(c: &mut Ctx, side: Side) {
    let ooze = cid(GROWING_OOZE);
    let k = 1 + c.card_level(side, ooze);
    for e in c.friendly(side) {
        c.buff(e, 2 * k, k);
    }
    buff_deity(c, side, 2 * k, k);
    c.improve_card(side, ooze);
}

/// The hand ids of `side`'s cards that can be discarded, left to right.
fn discardable_hand(c: &Ctx, side: Side) -> Vec<EntityId> {
    c.player_ref(side).map_or(vec![], |p| {
        p.hand
            .iter()
            .filter(|h| crate::recruit::discardable(h))
            .map(|h| h.hid)
            .collect()
    })
}

/// Discard hand card `t`, then give the `n` left-most Aberrations Reborn (`temp`: until next
/// turn).
fn discard_for_reborn(c: &mut Ctx, me: Me, t: EntityId, temp: bool) {
    if crate::recruit::discard_card(c, me.side, t).is_none() {
        return;
    }
    let targets: Vec<EntityId> = c
        .friendly_where(me.side, |m| m.races.intersects(Races::ABERRATION))
        .into_iter()
        .take(me.g() as usize)
        .collect();
    for e in targets {
        if temp {
            c.give_kw_temp(e, Kw::REBORN);
        } else {
            c.give_kw_perm(me.side, e, Kw::REBORN);
        }
    }
}

/// "Whenever you summon an Aberration" (the summoned minion's id), never the source itself.
fn summoned_aberration(c: &Ctx, me: Me, e: &Event) -> Option<EntityId> {
    match e {
        Event::Summoned { side, eid }
            if *side == me.side
                && *eid != me.eid
                && c.minion(*eid)
                    .is_some_and(|m| m.races.intersects(Races::ABERRATION)) =>
        {
            Some(*eid)
        }
        _ => None,
    }
}

pub fn scripts() -> Vec<(&'static str, Script)> {
    vec![
        // Growing Ooze: its effect is a discard effect (`on_discard`).
        (GROWING_OOZE, E),
        // Erupting Eyestalk: whenever you summon an Aberration, give this and your Deity
        // +2/+1 (+4/+2).
        (
            "BG37_050",
            Script {
                on_event: Some(|c, me, e| {
                    if summoned_aberration(c, me, e).is_some() {
                        let g = me.g();
                        c.buff(me.eid, 2 * g, g);
                        buff_deity(c, me.side, 2 * g, g);
                    }
                }),
                listens: ev::SUMMONED,
                ..E
            },
        ),
        // Faceless Necromancer: Reborn. Activate (0): discard a card to give your 1 (2)
        // left-most Aberration(s) Reborn until next turn.
        (
            "BG37_512",
            Script {
                activate: Some((0, TargetSpec::Hand, |c, me, t| {
                    discard_for_reborn(c, me, t, true)
                })),
                ..E
            },
        ),
        // Sickly Ooze: Rally: get 1 (2) Growing Ooze(s).
        (
            "BG37_521",
            Script {
                rally: Some(|c, me, _| give_n(c, me.side, GROWING_OOZE, me.g() as usize)),
                ..E
            },
        ),
        // Underrot Infestor: Deathrattle: summon two (four) 1/1 Tentacles with this minion's
        // Attack.
        (
            "BG37_051",
            Script {
                deathrattle: Some(|c, me| {
                    let atk = c.deathrattle_stats(me.side, me.eid).map_or(1, |s| s.0);
                    let pos = if me.pos == 0 && c.on_board(me.eid) {
                        c.pos_right_of(me.eid)
                    } else {
                        me.pos
                    };
                    // The Attack is the Tentacles' own before they are summoned, so "whenever you
                    // summon" buffs (Tainted Tormentor) add to it.
                    c.with_deferred_triples(|c| {
                        for i in 0..2 * me.g() as usize {
                            if c.board_full(me.side) {
                                break;
                            }
                            let mut m = c.new_minion(me.side, cid(TENTACLE));
                            let hp = m.hp;
                            m.set_stats(atk, hp);
                            c.summon(me.side, pos + i, m);
                        }
                    });
                }),
                ..E
            },
        ),
        // Vindictive Preacher: Avenge (3): give your Deity +7/+7 (+14/+14).
        (
            "BG37_054",
            Script {
                avenge: Some((3, 3, |c, me| buff_deity(c, me.side, 7 * me.g(), 7 * me.g()))),
                ..E
            },
        ),
        // Tainted Tormentor: whenever you summon an Aberration, give it +3 (+6) Attack, +3
        // (+6) more for each card you've discarded this game.
        (
            "BG37_049",
            Script {
                on_event: Some(|c, me, e| {
                    if let Some(t) = summoned_aberration(c, me, e) {
                        let k = 3 * me.g() * (1 + discarded(c, me.side));
                        c.buff(t, k, 0);
                    }
                }),
                listens: ev::SUMMONED,
                shown: Some(|c, sh| vec![3 * sh.g() * (1 + discarded(c, sh.side))]),
                ..E
            },
        ),
        // Shambling Shadowfiend: Activate (0): discard a card and its neighbours; gain 1 (2)
        // Gold for each discarded.
        (
            "BG37_052",
            Script {
                activate: Some((0, TargetSpec::Hand, |c, me, t| {
                    let Some(p) = c.player_ref(me.side) else {
                        return;
                    };
                    let Some(i) = p.hand.iter().position(|h| h.hid == t) else {
                        return;
                    };
                    let ids: Vec<EntityId> = [i.checked_sub(1), Some(i), Some(i + 1)]
                        .into_iter()
                        .flatten()
                        .filter_map(|j| p.hand.get(j).map(|h| h.hid))
                        .collect();
                    let mut n = 0;
                    for h in ids {
                        if crate::recruit::discard_card(c, me.side, h).is_some() {
                            n += 1;
                        }
                    }
                    c.gain_gold(me.side, n * me.g());
                })),
                ..E
            },
        ),
        // Ominous Ooze: Battlecry and Deathrattle: get 1 (2) Growing Ooze(s).
        (
            "BG37_514",
            Script {
                battlecry: Some(|c, me, _| give_n(c, me.side, GROWING_OOZE, me.g() as usize)),
                deathrattle: Some(|c, me| give_n(c, me.side, GROWING_OOZE, me.g() as usize)),
                ..E
            },
        ),
        // Merciless Warden: Avenge (4): deal damage equal to this minion's Attack to the
        // highest-Health enemy minion (golden: twice).
        (
            "BG37_510",
            Script {
                avenge: Some((4, 4, |c, me| {
                    for _ in 0..me.g() {
                        let Some(atk) = c.minion(me.eid).map(|m| m.atk) else {
                            return;
                        };
                        let foe = c.boards[1 - me.side]
                            .iter()
                            .filter(|m| m.alive())
                            .max_by_key(|m| m.hp)
                            .map(|m| m.eid);
                        if let Some(t) = foe {
                            c.damage(me.eid, t, atk);
                            c.resolve_deaths();
                        }
                    }
                })),
                ..E
            },
        ),
        // ------------------------------------------------------------------ Timewarp
        // Timewarped Necromancer: Reborn. Activate (0): discard a card to give your 1 (2)
        // left-most Aberration(s) Reborn.
        (
            "BG37_Giant_520",
            Script {
                activate: Some((0, TargetSpec::Hand, |c, me, t| {
                    discard_for_reborn(c, me, t, false)
                })),
                ..E
            },
        ),
        // Timewarped Soldier: whenever this gains stats, also give the stats (golden: double)
        // to your Deity: `buddies_c::stat_gain`.
        ("BG37_Giant_521", E),
        // Timewarped Willbreaker: Activate (1): get 3 (6) random Tavern spells; after you cast
        // 1 (2), discard the others.
        (
            "BG37_Giant_522",
            Script {
                activate: Some((1, TargetSpec::None, |c, me, _| {
                    let tier = c.tier(me.side);
                    let cards: Vec<CardId> = (0..3 * me.g())
                        .filter_map(|_| c.random_spell(|d| d.tier <= tier))
                        .collect();
                    crate::recruit::give_linked_group(c, me.side, &cards, me.g() as u8);
                })),
                ..E
            },
        ),
        // Timewarped Duke: +4/+4 (+8/+8) per card discarded this game: `engine::bonus_of`.
        ("BG37_Giant_523", E),
        // Timewarped Rot: after you cast a spell on this, get 1 (2) Growing Ooze(s); twice per
        // turn.
        (
            "BG37_Giant_524",
            Script {
                on_event: Some(|c, me, e| {
                    if !aimed_at_me(c, me, e) {
                        return;
                    }
                    if !use_per_turn(c, me.eid, 2) {
                        return;
                    }
                    give_n(c, me.side, GROWING_OOZE, me.g() as usize);
                }),
                listens: ev::SPELL_CAST,
                flags: flag::TURN_USES,
                start_of_turn: Some(reset_turn_uses),
                ..E
            },
        ),
        // Timewarped Tumor: whenever you discard a minion, gain its stats (golden: double)
        // and Bonus Keywords (printed ones: the hand copy is gone by then).
        (
            "BG37_Giant_525",
            Script {
                on_event: Some(|c, me, e| {
                    let Event::Discarded { side, card } = e else {
                        return;
                    };
                    let d = db().get(*card);
                    if *side != me.side || d.kind != crate::cards::CardKind::Minion {
                        return;
                    }
                    c.buff(me.eid, d.atk * me.g(), d.hp * me.g());
                    let kws = super::demons::bonus_keywords(d.kw);
                    for k in Kw::BONUS {
                        if kws.has(k) {
                            c.give_kw(me.eid, k);
                        }
                    }
                }),
                listens: ev::DISCARDED,
                ..E
            },
        ),
        // Timewarped Replicator: Deathrattle: discard your 2 right-most cards to summon a
        // Timewarped Replicator (golden: a Golden one).
        (
            REPLICATOR,
            Script {
                deathrattle: Some(|c, me| {
                    let hand = discardable_hand(c, me.side);
                    if hand.len() < 2 {
                        return;
                    }
                    for h in hand.iter().rev().take(2) {
                        crate::recruit::discard_card(c, me.side, *h);
                    }
                    summon_n(c, me, REPLICATOR, 1, me.golden);
                }),
                ..E
            },
        ),
        // Timewarped K'Thir: Activate (0): discard your hand; give your minions +5/+5
        // (+10/+10) for each card discarded.
        (
            "BG37_Giant_526",
            Script {
                activate: Some((0, TargetSpec::None, |c, me, _| {
                    let mut n = 0;
                    for h in discardable_hand(c, me.side) {
                        if crate::recruit::discard_card(c, me.side, h).is_some() {
                            n += 1;
                        }
                    }
                    let k = 5 * me.g() * n;
                    if k > 0 {
                        for e in c.friendly(me.side) {
                            c.buff(e, k, k);
                        }
                    }
                })),
                ..E
            },
        ),
        // Timewarped Converter: Deathrattle: give your Deity +4/+4 (+8/+8), improved by the
        // same for each card discarded this game.
        (
            "BG37_Giant_528",
            Script {
                deathrattle: Some(|c, me| {
                    let k = 4 * me.g() * (1 + discarded(c, me.side));
                    buff_deity(c, me.side, k, k);
                }),
                shown: Some(|c, sh| {
                    let k = 4 * sh.g() * (1 + discarded(c, sh.side));
                    vec![k, k]
                }),
                ..E
            },
        ),
        // Timewarped Voidpriest: after you discard a card, get a copy of it; 3 (6) times per
        // turn.
        (
            "BG37_Giant_529",
            Script {
                on_event: Some(|c, me, e| {
                    let Event::Discarded { side, card } = e else {
                        return;
                    };
                    if *side != me.side {
                        return;
                    }
                    if !use_per_turn(c, me.eid, 3 * me.g()) {
                        return;
                    }
                    c.give_card(me.side, *card);
                }),
                listens: ev::DISCARDED,
                flags: flag::TURN_USES,
                start_of_turn: Some(reset_turn_uses),
                ..E
            },
        ),
        // Timewarped Spawn of N'Zoth: Deathrattle: give this minion's maximum stats (golden:
        // double) to your Deity.
        (
            "BG37_Giant_531",
            Script {
                deathrattle: Some(|c, me| {
                    let (a, h) = c.deathrattle_stats(me.side, me.eid).unwrap_or((0, 0));
                    buff_deity(
                        c,
                        me.side,
                        a.saturating_mul(me.g()),
                        h.saturating_mul(me.g()),
                    );
                }),
                ..E
            },
        ),
        // Timewarped Eye of Go'rath: Start of Combat: gain your Deity's stats (golden: double).
        (
            "BG37_Giant_534",
            Script {
                start_of_combat: Some(|c, me| {
                    let (a, h) = deity_stats(c, me.side);
                    c.buff(me.eid, a.saturating_mul(me.g()), h.saturating_mul(me.g()));
                }),
                ..E
            },
        ),
        // Timewarped Sweet Tooth: Battlecry and Deathrattle: get 1 (2) Corrupted Coin(s).
        (
            "BG37_Giant_535",
            Script {
                battlecry: Some(|c, me, _| give_n(c, me.side, "BG36_303", me.g() as usize)),
                deathrattle: Some(|c, me| give_n(c, me.side, "BG36_303", me.g() as usize)),
                ..E
            },
        ),
        // Timewarped Tickatus: Activate (3): Discover 1 (2) Tier 3 Darkmoon Prize(s).
        (
            "BG37_Giant_897",
            Script {
                activate: Some((3, TargetSpec::None, |c, me, _| {
                    for _ in 0..me.g() {
                        crate::content::darkmoon::discover_prize(c, me.side, me.card, 3);
                    }
                })),
                ..E
            },
        ),
    ]
}
