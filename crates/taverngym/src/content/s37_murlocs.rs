//! Battlegrounds 37.2 Murlocs (Tavern and Timewarp). Not scripted: Timewarped Holmes (a guess).

use super::*;

const BIG_BRANN_PLAY: &str = "BGS_Treasures_030";
const DEEPWATER_CLAN: &str = "BG35_149";
const APPRENTICE: &str = "BG33_890t"; // Magicfin Apprentice: Battlecry: cast its taught spell

fn add_spell_extra(c: &mut Ctx, side: Side, a: i32, h: i32) {
    if let Some(p) = c.player(side) {
        p.stats.spell_atk = p.stats.spell_atk.saturating_add(a);
        p.stats.spell_hp = p.stats.spell_hp.saturating_add(h);
    }
}

pub fn scripts() -> Vec<(&'static str, Script)> {
    vec![
        // Squirky: Activate (0): choose a Tavern spell in your hand that gives stats. It gives
        // an extra +3/+3 (+6/+6). Checked on a 37.2 log: the Seafood Stew's number went 2 to 5,
        // and a second Squirky added to the same spell.
        (
            "BG37_862",
            Script {
                activate: Some((0, TargetSpec::HandStatSpell, |c, me, hid| {
                    let n = 3 * me.g();
                    if let Some(p) = c.player(me.side)
                        && let Some(h) = p.hand.iter_mut().find(|h| h.hid == hid)
                    {
                        h.extra = h.extra.saturating_add(n);
                    }
                })),
                ..E
            },
        ),
        // Deepwater Clan: give a minion +2/+2. Give your Murlocs +2/+2.
        (
            DEEPWATER_CLAN,
            Script {
                spell: Some(|c, me, t| {
                    spell_buff(c, me, t, 2, 2);
                    for m in c.friendly_where(me.side, |m| m.is(Races::MURLOC)) {
                        spell_buff(c, me, m, 2, 2);
                    }
                }),
                spell_target: TargetSpec::FriendlyOrTavern,
                shown: Some(|c, sh| {
                    let s = shown_spell_stats(c, sh, 2, 2);
                    [s.clone(), s].concat()
                }),
                ..E
            },
        ),
        // Greymist Infiltrator (37.2.2): Mission: once this deals 15 damage, get 1 (2) Big Brann
        // Play(s).
        (
            "BG37_863",
            Script {
                on_event: Some(|c, me, e| {
                    // 37.2.2: counts the damage it deals (was: takes).
                    let Event::Damaged { amount, source, .. } = e else {
                        return;
                    };
                    if *source != me.eid || *amount <= 0 {
                        return;
                    }
                    let before = c.minion(me.eid).map_or(0, |m| m.counter);
                    if before < 15 && c.counter_perm(me.side, me.eid, *amount) >= 15 {
                        give_n(c, me.side, BIG_BRANN_PLAY, me.g() as usize);
                    }
                }),
                listens: ev::DAMAGED,
                shown: Some(|_, sh| vec![15, (15 - sh.counter()).max(0)]),
                ..E
            },
        ),
        // Apprentice of Sefin: at the end of your turn, gain +2/+2 (+4/+4) and 1 (2) random
        // Bonus Keyword(s).
        (
            "BG32_332",
            Script {
                end_of_turn: Some(|c, me| {
                    c.buff(me.eid, 2 * me.g(), 2 * me.g());
                    for _ in 0..me.g() {
                        give_random_bonus_keyword(c, me.eid);
                    }
                }),
                ..E
            },
        ),
        // Deepwater Chieftain: Battlecry and Deathrattle: get 1 (2) Deepwater Clan(s).
        (
            "BG35_143",
            Script {
                battlecry: Some(|c, me, _| give_n(c, me.side, DEEPWATER_CLAN, me.g() as usize)),
                deathrattle: Some(|c, me| give_n(c, me.side, DEEPWATER_CLAN, me.g() as usize)),
                ..E
            },
        ),
        // Ambitious Recruit: Battlecry: give a minion in your hand +6/+6 (+12/+12), improved
        // by the base for each Tavern spell cast this turn. Taken as a random hand minion.
        (
            "BG37_864",
            Script {
                battlecry: Some(|c, me, _| {
                    let n = c
                        .player_ref(me.side)
                        .map_or(0, |p| p.stats.tavern_spells_cast_turn);
                    let k = 6 * me.g() * (1 + n);
                    let hand: Vec<EntityId> =
                        c.hand_minions(me.side).into_iter().map(|x| x.0).collect();
                    if let Some(&h) = c.g.rng.pick(&hand)
                        && let Some(m) = c.find_any_mut(h)
                    {
                        m.add_stats(k, k);
                    }
                }),
                shown: Some(|c, sh| {
                    let n = c
                        .player_ref(sh.side)
                        .map_or(0, |p| p.stats.tavern_spells_cast_turn);
                    let k = 6 * sh.g() * (1 + n);
                    vec![k, k]
                }),
                ..E
            },
        ),
        // Gorloc Gardener: after you play 3 minions, get 1 (2) random Tier 3 Tavern spell(s)
        // (counter = minions played toward the next).
        (
            "BG37_022",
            Script {
                on_event: Some(|c, me, e| {
                    let Event::Played { side, played, .. } = e else {
                        return;
                    };
                    if *side != me.side || played.source == me.eid {
                        return;
                    }
                    if c.counter_perm(me.side, me.eid, 1) >= 3 {
                        c.counter_perm(me.side, me.eid, -3);
                        for _ in 0..me.g() {
                            if let Some(s) = c.random_spell(|d| d.tier == 3) {
                                c.give_card(me.side, s);
                            }
                        }
                    }
                }),
                listens: ev::PLAYED,
                shown: Some(|_, sh| vec![3, 3, (3 - sh.counter()).max(0)]),
                ..E
            },
        ),
        // Bloodfin Scholar: at the end of your turn, cast a copy of the left-most Tavern spell
        // in your hand (golden: twice), on this if it can target it.
        (
            "BG37_023",
            Script {
                end_of_turn: Some(|c, me| {
                    let Some((card, data)) = c.player_ref(me.side).and_then(|p| {
                        p.hand.iter().find_map(|h| match h.item {
                            Item::Spell { card, data } if is_tavern_spell(card) => {
                                Some((card, data))
                            }
                            _ => None,
                        })
                    }) else {
                        return;
                    };
                    for _ in 0..me.g() {
                        let Some(target) = aim_effect_spell(c, me.side, card, me.eid) else {
                            return;
                        };
                        c.cast_spell(me.side, card, data, target, 0);
                    }
                }),
                ..E
            },
        ),
        // Primitive Painter (37.2): after you play a card from Tier 3 or below, give your
        // Murlocs +4/+4 (+8/+8).
        (
            "BG33_893",
            Script {
                on_event: Some(|c, me, e| {
                    if let Event::CardPlayed { side, card, eid } = e
                        && *side == me.side
                        && *eid != me.eid
                        && (1..=3).contains(&db().get(*card).tier)
                    {
                        let k = 4 * me.g();
                        for t in c.friendly_where(me.side, |m| m.is(Races::MURLOC)) {
                            c.buff(t, k, k);
                        }
                    }
                }),
                listens: ev::CARD_PLAYED,
                ..E
            },
        ),
        // Primalfin Lookout (Tavern spell): if you control a Murloc, Discover a Murloc.
        (
            "BGS_020s",
            Script {
                spell: Some(|c, me, _| {
                    if c.friendly_where(me.side, |m| m.is(Races::MURLOC))
                        .is_empty()
                    {
                        return;
                    }
                    let tier = c.tier(me.side);
                    c.discover_minion(me.side, me.card, 3, |d| {
                        d.races.intersects(Races::MURLOC) && d.tier <= tier
                    });
                }),
                ..E
            },
        ),
        // ------------------------------------------------------------------ Timewarp
        // Timewarped Mycologist: Activate (1): Discover a Tavern spell and get a 1/1 Magicfin
        // Apprentice taught that spell (golden: twice).
        (
            "BG37_Giant_805",
            Script {
                activate: Some((2, TargetSpec::None, |c, me, _| {
                    let tier = c.tier(me.side);
                    for _ in 0..me.g() {
                        c.discover_spell(me.side, me.card, 3, |d| d.tier <= tier);
                    }
                })),
                discover_pick: Some(|c, side, _source, item| {
                    let mut a = c.new_minion(side, cid(APPRENTICE));
                    a.counter = item.card().0 as i32 + 1; // taught spell
                    c.add_to_hand(side, Item::Minion(a));
                    Some(item)
                }),
                ..E
            },
        ),
        // Timewarped Contortionist: Rally: your Tavern spells give an extra +1/+1 (+2/+2) this
        // game.
        (
            "BG37_Giant_806",
            Script {
                rally: Some(|c, me, _| add_spell_extra(c, me.side, me.g(), me.g())),
                ..E
            },
        ),
        // Timewarped Slinger: Battlecry: make 1 (2) other Murloc(s) Golden (non-Golden ones,
        // chosen at random).
        (
            "BG37_Giant_801",
            Script {
                battlecry: Some(|c, me, _| {
                    for _ in 0..me.g() {
                        let Some(t) = c.random_friendly(me.side, |m| {
                            m.eid != me.eid
                                && m.is(Races::MURLOC)
                                && !m.golden
                                && db().get(m.card).golden.is_some()
                        }) else {
                            return;
                        };
                        if let Some(m) = c.find_any_mut(t) {
                            super::spells::make_golden(m);
                        }
                    }
                }),
                ..E
            },
        ),
    ]
}
