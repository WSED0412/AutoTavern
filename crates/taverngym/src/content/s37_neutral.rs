//! Battlegrounds 37.2 neutral and all-type minions, Tavern spells and Timewarp spells.
//! Not scripted: Timewarped Holmes (a guess).

use super::*;
use crate::cards::CardDef;

const PLANT: &str = "BG_UNG_999t2t1";
const MAX_BOARD: usize = 7;

/// Discover a minion matching `f` with a Dark Gift (as Tras'tath's / the Dagger's Discovers).
fn discover_gifted(c: &mut Ctx, side: Side, source: CardId, f: impl Fn(&CardDef) -> bool) {
    let turn = c.g.turn;
    let d = db();
    let cands: Vec<CardId> =
        c.g.universe
            .iter()
            .copied()
            .filter(|x| {
                let def = d.get(*x);
                f(def) && c.g.pool.get(*x) > 0 && crate::recruit::gift_discoverable(def, turn)
            })
            .collect();
    let gifts = super::gifts::window_gifts(c);
    let options = super::gifts::gifted_options(c, side, &cands, 3, &gifts, Races::NONE, false);
    c.offer_discover(side, source, options);
}

fn random_bonus_temp(c: &mut Ctx, eid: EntityId) {
    let have = c.find_any(eid).map_or(Kw::NONE, |m| m.kw);
    let missing: Vec<Kw> = Kw::BONUS
        .iter()
        .copied()
        .filter(|k| !have.has(*k))
        .collect();
    let pool = if missing.is_empty() {
        Kw::BONUS.to_vec()
    } else {
        missing
    };
    if let Some(&k) = c.g.rng.pick(&pool) {
        c.give_kw_temp(eid, k);
    }
}

/// Minion types among `side`'s minions, each minion counting for one type at most (an All-type
/// minion is one type, not every type).
fn board_types(c: &Ctx, side: Side) -> i32 {
    let races: Vec<Races> = c.boards[side]
        .iter()
        .filter(|m| m.alive())
        .map(|m| m.races)
        .collect();
    distinct_types_of(&races)
}

fn spell(f: crate::script::FxT, target: TargetSpec) -> Script {
    Script {
        spell: Some(f),
        spell_target: target,
        ..E
    }
}

pub fn scripts() -> Vec<(&'static str, Script)> {
    vec![
        // ------------------------------------------------------------------ returning (37.2)
        // Grease Bot: Divine Shield. After a friendly minion loses Divine Shield, give it +1 (+2)
        // Attack permanently.
        (
            "BG21_024",
            Script {
                on_event: Some(|c, me, e| {
                    if let Event::ShieldLost { side, eid, .. } = e
                        && *side == me.side
                    {
                        c.buff_perm(me.side, *eid, me.g(), 0);
                    }
                }),
                listens: ev::SHIELD_LOST,
                ..E
            },
        ),
        // Razorgore, the Untamed: at the end of your turn, gain +2/+2 (+4/+4) for each other
        // friendly Dragon.
        (
            "BGS_036",
            Script {
                end_of_turn: Some(|c, me| {
                    let n = c
                        .friendly_where(me.side, |m| m.eid != me.eid && m.is(Races::DRAGON))
                        .len() as i32;
                    let k = 2 * me.g() * n;
                    c.buff(me.eid, k, k);
                }),
                ..E
            },
        ),
        // Timewarped Goldrinn: Deathrattle: cast Goldrinn's Blessing twice (four times).
        (
            "BG34_Giant_362",
            Script {
                deathrattle: Some(|c, me| {
                    for _ in 0..2 * me.g() {
                        c.cast_spell(me.side, cid(super::s37_beasts::BLESSING), 0, 0, 0);
                    }
                }),
                ..E
            },
        ),
        // Patron Gatherer: Mission: fill your warband to give your minions +2/+1 (+4/+2)
        // permanently (counter 1 = done).
        (
            "BG37_400",
            Script {
                on_event: Some(|c, me, e| {
                    if c.combat || !matches!(e, Event::Summoned { side, .. } if *side == me.side) {
                        return;
                    }
                    if c.minion(me.eid).is_none_or(|m| m.counter > 0)
                        || c.friendly(me.side).len() < MAX_BOARD
                    {
                        return;
                    }
                    c.counter_perm(me.side, me.eid, 1);
                    for t in c.friendly(me.side) {
                        c.buff_perm(me.side, t, 2 * me.g(), me.g());
                    }
                }),
                listens: ev::SUMMONED,
                ..E
            },
        ),
        // Obsessive Artisan: Mission: buy 5 cards to Discover 1 (2) Tier 4 minion(s).
        (
            "BG37_001",
            Script {
                on_event: Some(|c, me, e| {
                    if !matches!(e, Event::Bought { side, .. } if *side == me.side) {
                        return;
                    }
                    let before = c.minion(me.eid).map_or(0, |m| m.counter);
                    if before < 5 && c.counter_perm(me.side, me.eid, 1) >= 5 {
                        for _ in 0..me.g() {
                            c.discover_minion(me.side, me.card, 3, |d| d.tier == 4);
                        }
                    }
                }),
                listens: ev::BOUGHT,
                shown: Some(|_, sh| vec![5, 4, (5 - sh.counter()).max(0)]),
                ..E
            },
        ),
        // Reef Explorer: Battlecry: Discover 1 (2) minion(s) of a type you don't control.
        (
            "BG23_016",
            Script {
                battlecry: Some(|c, me, _| {
                    let mut have = Races::NONE;
                    for m in c.boards[me.side].iter().filter(|m| m.alive()) {
                        have = Races(have.0 | m.races.0);
                    }
                    let tier = c.tier(me.side);
                    for _ in 0..me.g() {
                        c.discover_minion(me.side, me.card, 3, |d| {
                            d.tier <= tier && !d.races.is_none() && !d.races.intersects(have)
                        });
                    }
                }),
                ..E
            },
        ),
        // Temple Keeper: Activate (0): give another minion 2 (4) random Bonus Keywords until
        // next turn.
        (
            "BG37_312",
            Script {
                activate: Some((0, TargetSpec::FriendlyOther, |c, me, t| {
                    for _ in 0..2 * me.g() {
                        random_bonus_temp(c, t);
                    }
                })),
                ..E
            },
        ),
        // Hog Watcher: Battlecry: get 1 (2) Blood Gem(s) that also give a Quilboar Divine
        // Shield.
        (
            "BG33_888",
            Script {
                battlecry: Some(|c, me, _| {
                    for _ in 0..me.g() {
                        c.add_to_hand(
                            me.side,
                            Item::Spell {
                                card: cid(BLOOD_GEM),
                                data: 2,
                            },
                        );
                    }
                }),
                ..E
            },
        ),
        // Eclectic Musician: at the end of your turn, give a friendly minion of each type +3/+3
        // (+6/+6) and improve this (adds the base again).
        (
            "BG37_318",
            Script {
                end_of_turn: Some(|c, me| {
                    let k = me.g() + c.minion(me.eid).map_or(0, |m| m.counter);
                    for (t, _) in one_minion_per_type(c, me.side, |_| true) {
                        c.buff(t, 4 * k, 3 * k);
                    }
                    c.counter_perm(me.side, me.eid, me.g());
                }),
                flags: flag::IMPROVES,
                shown: Some(|_, sh| {
                    let k = sh.g().saturating_add(sh.counter());
                    vec![4 * k, 3 * k]
                }),
                ..E
            },
        ),
        // Kangor's Apprentice: Deathrattle: summon plain copies of your first 2 (4) Mechs that
        // died this combat.
        (
            "BGS_012",
            Script {
                deathrattle: Some(|c, me| {
                    let cards: Vec<CardId> = c.cs[me.side]
                        .dead
                        .iter()
                        .filter(|d| {
                            d.eid != me.eid && db().get(d.card).races.intersects(Races::MECH)
                        })
                        .take(2 * me.g() as usize)
                        .map(|d| d.card)
                        .collect();
                    let mut pos = me.pos;
                    for card in cards {
                        if !c.summon_card(me.side, pos, card, 1).is_empty() {
                            pos += 1;
                        }
                    }
                }),
                ..E
            },
        ),
        // Mantid Queen (37.2): Venomous. Start of Combat: for each of your minion types, gain
        // +5/+5 and a random Bonus Keyword (golden: twice).
        (
            "BG22_402",
            Script {
                start_of_combat: Some(|c, me| {
                    let n = board_types(c, me.side) * me.g();
                    for _ in 0..n {
                        c.buff(me.eid, 5, 5);
                        give_random_bonus_keyword(c, me.eid);
                    }
                }),
                ..E
            },
        ),
        // ------------------------------------------------------------------ Timewarp minions
        // Timewarped Graverobber: Activate (0): destroy another friendly minion to gain
        // "Deathrattle: Summon that minion" (golden: 2 copies) until next turn. `counter` =
        // that minion's card id + 1.
        (
            "BG37_Giant_825",
            Script {
                activate: Some((0, TargetSpec::FriendlyOther, |c, me, t| {
                    let Some(card) = c.minion(t).map(|m| m.card) else {
                        return;
                    };
                    c.destroy(t);
                    c.resolve_deaths();
                    if let Some(m) = c.minion_mut(me.eid) {
                        m.counter = card.0 as i32 + 1;
                    }
                })),
                deathrattle: Some(|c, me| {
                    let v = c
                        .minion(me.eid)
                        .map(|m| m.counter)
                        .or_else(|| c.dead_record(me.side, me.eid).map(|d| d.counter))
                        .unwrap_or(0);
                    if v <= 0 {
                        return;
                    }
                    let card = CardId((v - 1) as u32);
                    let pos = if me.pos == 0 && c.on_board(me.eid) {
                        c.pos_right_of(me.eid)
                    } else {
                        me.pos
                    };
                    c.summon_card(me.side, pos, card, me.g() as usize);
                }),
                start_of_turn: Some(|c, me| {
                    if let Some(m) = c.minion_mut(me.eid) {
                        m.counter = 0;
                    }
                }),
                ..E
            },
        ),
        // Timewarped Clan Trainer: Activate (2): double (golden: triple) the stats of your two
        // lowest-Attack minions.
        (
            "BG37_Giant_891",
            Script {
                activate: Some((3, TargetSpec::None, |c, me, _| {
                    let mut ms: Vec<(EntityId, i32, i32)> = c.boards[me.side]
                        .iter()
                        .filter(|m| m.alive())
                        .map(|m| (m.eid, m.atk, m.hp))
                        .collect();
                    ms.sort_by_key(|x| x.1);
                    for (e, a, h) in ms.into_iter().take(2) {
                        c.buff(e, a * me.g(), h * me.g());
                    }
                })),
                ..E
            },
        ),
        // Timewarped Sr. Scout: when you sell this, Discover 1 (2) minion(s) with a Dark Gift,
        // Tier 2 plus two at the end of each turn on the board (`counter`, up to Tier 6).
        // Checked on 37.2 logs: its TAG_SCRIPT_DATA_NUM_1 is 2 when made and goes 2, 4, 6 in
        // one end-of-turn trigger each; sold at 4 and at 6 it offered Tier 4 and Tier 6 minions.
        (
            "BG37_Giant_895",
            Script {
                end_of_turn: Some(|c, me| {
                    c.counter_perm(me.side, me.eid, 2);
                }),
                on_sell: Some(|c, me| {
                    let n = c.minion(me.eid).map_or(0, |m| m.counter);
                    let tier = (2 + n).min(6) as u8;
                    for _ in 0..me.g() {
                        discover_gifted(c, me.side, me.card, |d| d.tier == tier);
                    }
                }),
                shown: Some(|_, sh| vec![(2 + sh.counter()).min(6)]),
                ..E
            },
        ),
        // Timewarped Reflector: after you cast a Tavern spell on a friendly minion, this casts
        // it on the minion to the left of it (golden: twice).
        (
            "BG37_Giant_896",
            Script {
                on_event: Some(|c, me, e| {
                    let Event::SpellCast {
                        side,
                        card,
                        target,
                        tavern: true,
                        data,
                        ..
                    } = e
                    else {
                        return;
                    };
                    if *side != me.side || !c.cast_from_hand || *target == 0 {
                        return;
                    }
                    let Some((s, i)) = c.locate(*target) else {
                        return;
                    };
                    if s != me.side || i == 0 {
                        return;
                    }
                    let left = c.boards[s][i - 1].eid;
                    let (card, data) = (*card, *data);
                    for _ in 0..me.g() {
                        c.cast_spell(me.side, card, data, left, 0);
                    }
                }),
                listens: ev::SPELL_CAST,
                ..E
            },
        ),
        // Timewarped Morchie: Activate (4): Discover 1 (2) 2-Cost minion(s) from the Minor
        // Timewarp.
        (
            "BG37_Giant_899",
            Script {
                activate: Some((2, TargetSpec::None, |c, me, _| {
                    for _ in 0..me.g() {
                        let cards = timewarp::discover_minions(c, me.side, false, 2, 3);
                        let options: Vec<Item> = cards
                            .into_iter()
                            .map(|x| Item::Minion(c.new_minion(me.side, x)))
                            .collect();
                        c.offer_discover(me.side, me.card, options);
                    }
                })),
                ..E
            },
        ),
        // Timewarped Mirror Mage: Activate (0): get 1 (2) plain copies of a random friendly
        // minion (not a Timewarped one).
        (
            "BG37_Giant_826",
            Script {
                activate: Some((0, TargetSpec::None, |c, me, _| {
                    let Some(t) = c.random_friendly(me.side, |m| {
                        !db().get(m.card).name.starts_with("Timewarped")
                    }) else {
                        return;
                    };
                    let Some(card) = c.minion(t).map(|m| db().normal_of(m.card)) else {
                        return;
                    };
                    for _ in 0..me.g() {
                        c.give_card(me.side, card);
                    }
                })),
                ..E
            },
        ),
        // Timewarped Wallow: Activate (3): Discover 1 (2) minion(s) of your most common type
        // from Tier 4 or above with a Dark Gift.
        (
            "BG37_Giant_892",
            Script {
                activate: Some((3, TargetSpec::None, |c, me, _| {
                    let race = c.most_common_race(me.side).unwrap_or(Races::NONE);
                    for _ in 0..me.g() {
                        discover_gifted(c, me.side, me.card, |d| {
                            d.tier >= 4 && (race.is_none() || d.races.intersects(race))
                        });
                    }
                })),
                ..E
            },
        ),
        // Timewarped Amalgam of the Deep: Activate (1): choose another friendly minion;
        // Discover 1 (2) minion(s) of the same type.
        (
            "BG37_Giant_911",
            Script {
                activate: Some((1, TargetSpec::FriendlyOther, |c, me, t| {
                    let Some(r) = c.minion(t).map(|m| m.races) else {
                        return;
                    };
                    if r.is_none() {
                        return;
                    }
                    let tier = c.tier(me.side);
                    for _ in 0..me.g() {
                        c.discover_minion(me.side, me.card, 3, |d| {
                            d.tier <= tier && d.races.intersects(r)
                        });
                    }
                })),
                ..E
            },
        ),
        // Timewarped Phalanx: Deathrattle: give a friendly minion of each type +2/+2 (+4/+4)
        // permanently. Improves (by the base) after you play a minion with no type.
        (
            "BG37_Giant_894",
            Script {
                on_event: Some(|c, me, e| {
                    if let Event::Played { side, played, .. } = e
                        && *side == me.side
                        && played.source != me.eid
                        && played.races.is_none()
                    {
                        c.counter_perm(me.side, me.eid, me.g());
                    }
                }),
                listens: ev::PLAYED,
                deathrattle: Some(|c, me| {
                    let n = c
                        .minion(me.eid)
                        .map(|m| m.counter)
                        .or_else(|| c.dead_record(me.side, me.eid).map(|d| d.counter))
                        .unwrap_or(0);
                    let k = 2 * (me.g() + n);
                    for (t, _) in one_minion_per_type(c, me.side, |m| m.eid != me.eid) {
                        c.buff_perm(me.side, t, k, k);
                    }
                }),
                flags: flag::IMPROVES,
                shown: Some(|_, sh| {
                    let k = 2 * sh.g().saturating_add(sh.counter());
                    vec![k, k]
                }),
                ..E
            },
        ),
        // Timewarped Amalgadon: Divine Shield, Taunt, Windfury, Venomous. Deathrattle: summon
        // two (four) 1/1 Plants.
        (
            "BG37_Giant_900",
            Script {
                deathrattle: Some(|c, me| summon_n(c, me, PLANT, 2 * me.g() as usize, false)),
                ..E
            },
        ),
        // Timewarped Ball of Minions: Activate (3): give a different friendly minion this
        // minion's stats (golden: double).
        (
            "BG37_Giant_901",
            Script {
                activate: Some((3, TargetSpec::FriendlyOther, |c, me, t| {
                    let Some((a, h)) = c.minion(me.eid).map(|m| (m.atk, m.hp)) else {
                        return;
                    };
                    c.buff(t, a * me.g(), h * me.g());
                })),
                ..E
            },
        ),
        // Timewarped Tour Group: whenever you play a card, give friendly minions of its Tier
        // or higher +2/+2 (+4/+4).
        (
            "BG37_Giant_902",
            Script {
                on_event: Some(|c, me, e| {
                    let Event::CardPlayed { side, card, eid } = e else {
                        return;
                    };
                    if *side != me.side || *eid == me.eid {
                        return;
                    }
                    let tier = db().get(*card).tier;
                    let k = 2 * me.g();
                    for t in c.friendly_where(me.side, |m| m.tier >= tier) {
                        c.buff(t, k, k);
                    }
                }),
                listens: ev::CARD_PLAYED,
                ..E
            },
        ),
        // ------------------------------------------------------------------ spells
        // Tumultuous Growth: choose a minion; cast 2 random Tavern spells (on it if possible).
        (
            "BG37_901",
            spell(
                |c, me, t| {
                    let tier = c.tier(me.side);
                    let own = me.card;
                    for _ in 0..2 {
                        let Some(s) = c.random_spell(|d| d.tier <= tier && d.cid != own) else {
                            return;
                        };
                        let Some(target) = aim_effect_spell(c, me.side, s, t) else {
                            continue;
                        };
                        c.cast_spell(me.side, s, 0, target, 0);
                    }
                },
                TargetSpec::Friendly,
            ),
        ),
        // Coin Pouch (Timewarped Holmes's reward): gain 3 Gold.
        (
            "BG37_Giant_910t2",
            spell(|c, me, _| c.gain_gold(me.side, 3), TargetSpec::None),
        ),
        // Timewarped Wisdomball: this turn, your Refreshes are occasionally helpful
        // (`content::helpful`).
        (
            super::helpful::TIMEWARPED,
            spell(
                |c, me, _| {
                    if c.turn_data(me.side, me.card) == 0 {
                        c.add_turn_data(me.side, me.card, 1);
                    }
                },
                TargetSpec::None,
            ),
        ),
        // Timewarped Piggy Bank: gain 2 Gold, +2 for each turn it was held (`data`, counted
        // by `hand_start_of_turn`).
        (
            "BG37_Giant_880",
            spell(
                |c, me, _| c.gain_gold(me.side, 2 * (1 + me.data.max(0))),
                TargetSpec::None,
            ),
        ),
        // Timewarped Telescope: Discover a minion of your most common type with a Dark Gift.
        (
            "BG37_Giant_882",
            spell(
                |c, me, _| {
                    let race = c.most_common_race(me.side).unwrap_or(Races::NONE);
                    let tier = c.tier(me.side);
                    discover_gifted(c, me.side, me.card, |d| {
                        d.tier <= tier && (race.is_none() || d.races.intersects(race))
                    });
                },
                TargetSpec::None,
            ),
        ),
        // Timewarped Fuel: Discover two Tier 6 minions with Dark Gifts.
        (
            "BG37_Giant_885",
            spell(
                |c, me, _| {
                    for _ in 0..2 {
                        discover_gifted(c, me.side, me.card, |d| d.tier == 6);
                    }
                },
                TargetSpec::None,
            ),
        ),
        // Timewarped Rite of Atrocity: choose a minion to get a plain copy of, with a Dark Gift.
        // Taken as: the gift is random among those that fit.
        (
            "BG37_Giant_886",
            spell(
                |c, me, t| {
                    let Some(card) = c.find_any(t).map(|m| db().normal_of(m.card)) else {
                        return;
                    };
                    let gifts = super::gifts::window_gifts(c);
                    let opts = super::gifts::gifted_options(
                        c,
                        me.side,
                        &[card],
                        1,
                        &gifts,
                        Races::NONE,
                        false,
                    );
                    match opts.into_iter().next() {
                        Some(item) => {
                            c.add_to_hand(me.side, item);
                        }
                        None => {
                            c.give_card(me.side, card);
                        }
                    }
                },
                TargetSpec::Friendly,
            ),
        ),
        // Timewarped Story: give a minion every Bonus Keyword.
        (
            "BG37_Giant_889",
            spell(
                |c, _, t| {
                    for k in Kw::BONUS {
                        c.give_kw(t, k);
                    }
                },
                TargetSpec::Friendly,
            ),
        ),
    ]
}
