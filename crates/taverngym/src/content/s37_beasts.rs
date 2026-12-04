//! Battlegrounds 37.2 Beasts (Tavern and Timewarp). "Your Beasts have +X/+X this game
//! (wherever they are)" is `PlayerStats::beast_atk/beast_hp`, applied by `engine::bonus_of`.

use super::*;
use crate::script::{Hook, minion_has};

const BANANA: &str = "BG28_897";
pub const BLESSING: &str = "BG37_320";
const CUBLING: &str = "BG26_800t";
const CAT: &str = "BG_CFM_315t";
const MONKEY: &str = "BG37_330t";
const LOTI: &str = "BG37_324";

/// "Your Beasts have +a/+h this game (wherever they are)."
pub fn beasts_this_game(c: &mut Ctx, side: Side, a: i32, h: i32) {
    c.bump_player_stat(side, |st| {
        st.beast_atk = st.beast_atk.saturating_add(a);
        st.beast_hp = st.beast_hp.saturating_add(h);
    });
}

fn spells_cast(c: &Ctx, side: Side) -> i32 {
    c.player_ref(side).map_or(0, |p| p.stats.tavern_spells_cast)
}

fn add_spell_extra(c: &mut Ctx, side: Side, a: i32, h: i32) {
    if let Some(p) = c.player(side) {
        p.stats.spell_atk = p.stats.spell_atk.saturating_add(a);
        p.stats.spell_hp = p.stats.spell_hp.saturating_add(h);
    }
}

/// Mission "once this deals `goal` damage": counts in the minion's counter; `reward` runs
/// once when the count first reaches the goal.
fn damage_mission(c: &mut Ctx, me: Me, e: &Event, goal: i32, reward: fn(&mut Ctx, Me)) {
    let Event::Damaged { amount, source, .. } = e else {
        return;
    };
    if *source != me.eid || *amount <= 0 {
        return;
    }
    let before = c.minion(me.eid).map_or(0, |m| m.counter);
    if before >= goal {
        return;
    }
    let after = c.counter_perm(me.side, me.eid, *amount);
    if after >= goal {
        reward(c, me);
    }
}

fn merge_mission<const GOAL: i32>(g: &mut crate::state::Minion, parts: &[crate::state::Minion]) {
    g.counter = parts
        .iter()
        .map(|m| m.counter)
        .filter(|c| *c < GOAL)
        .max()
        .unwrap_or(0);
}

/// Cunning Chameleon's `counter` with one more copied card: its two slots hold the card id + 1
/// (bits 0-15 and 16-30; a golden Chameleon copies two).
fn chameleon_copied(counter: i32, card: CardId) -> i32 {
    let v = (card.idx() as i32 + 1) & 0x7fff;
    if counter & 0xffff == 0 {
        counter | v
    } else {
        counter | (v << 16)
    }
}

pub fn scripts() -> Vec<(&'static str, Script)> {
    vec![
        // Manasaber: Deathrattle: summon two (four) 0/1 Cublings with Taunt.
        (
            "BG26_800",
            Script {
                deathrattle: Some(|c, me| summon_n(c, me, CUBLING, 2 * me.g() as usize, false)),
                ..E
            },
        ),
        // Alleycat: Battlecry: summon a 1/1 (2/2) Cat.
        (
            "BG_CFM_315",
            Script {
                battlecry: Some(|c, me, _| summon_n(c, me, CAT, 1, me.golden)),
                ..E
            },
        ),
        // Young Mukla: Battlecry: get 2 (4) Tavern Dish Bananas.
        (
            "BG37_325",
            Script {
                battlecry: Some(|c, me, _| give_n(c, me.side, BANANA, 2 * me.g() as usize)),
                ..E
            },
        ),
        // Great Wolf Cub: Battlecry: get 1 (2) Goldrinn's Blessing(s).
        (
            "BG37_322",
            Script {
                battlecry: Some(|c, me, _| give_n(c, me.side, BLESSING, me.g() as usize)),
                ..E
            },
        ),
        // Flying Monkey: Deathrattle: get 2 (4) Tavern Dish Bananas.
        (
            "BG37_326",
            Script {
                deathrattle: Some(|c, me| give_n(c, me.side, BANANA, 2 * me.g() as usize)),
                ..E
            },
        ),
        // Monstrous Macaw: Rally: trigger your left-most Deathrattle, not this minion's
        // (golden: twice).
        (
            "BGS_078",
            Script {
                rally: Some(|c, me, _| {
                    let Some(t) = c.boards[me.side]
                        .iter()
                        .filter(|m| m.alive() && m.eid != me.eid)
                        .find(|m| minion_has(m, Hook::Deathrattle))
                        .map(|m| m.eid)
                    else {
                        return;
                    };
                    for _ in 0..me.g() {
                        c.trigger_deathrattles(me.side, t);
                    }
                }),
                ..E
            },
        ),
        // Cunning Chameleon: Activate (2): Discover 1 (2) Deathrattle minion(s); this copies
        // their Deathrattles until next turn (the picks don't go to the hand). `counter` = the
        // copied cards to drop at the next turn start (`chameleon_copied`), so a Deathrattle it
        // gains for good after them stays.
        (
            "BG37_321",
            Script {
                activate: Some((2, TargetSpec::None, |c, me, _| {
                    let tier = c.tier(me.side);
                    for _ in 0..me.g() {
                        let options: Vec<Item> = c
                            .minion_options(me.side, 3, |d| {
                                d.mech.has(Mech::DEATHRATTLE) && d.tier <= tier
                            })
                            .into_iter()
                            .map(|it| match it {
                                Item::Minion(mut m) => {
                                    m.gift_data = -(me.eid as i32);
                                    Item::Minion(m)
                                }
                                other => other,
                            })
                            .collect();
                        c.offer_discover(me.side, me.card, options);
                    }
                })),
                discover_pick: Some(|c, side, _source, item| {
                    if let Item::Minion(picked) = &item
                        && picked.gift_data < 0
                        && let Some(ch) = c.minion_mut((-picked.gift_data) as EntityId)
                    {
                        ch.gained_dr.push(picked.card);
                        ch.counter = chameleon_copied(ch.counter, picked.card);
                        let card = picked.card;
                        c.emit(Event::Discovered { side, card, hid: 0 });
                        return None;
                    }
                    Some(item)
                }),
                start_of_turn: Some(|c, me| {
                    if let Some(m) = c.minion_mut(me.eid) {
                        for slot in [m.counter & 0xffff, (m.counter >> 16) & 0x7fff] {
                            if slot == 0 {
                                continue;
                            }
                            let card = CardId(slot as u32 - 1);
                            if let Some(i) = m.gained_dr.iter().rposition(|x| x.idx() == card.idx())
                            {
                                m.gained_dr.remove(i);
                            }
                        }
                        m.counter = 0;
                    }
                }),
                ..E
            },
        ),
        // Great Direwolf: Rally: get 1 (2) Goldrinn's Blessing(s).
        (
            "BG37_327",
            Script {
                rally: Some(|c, me, _| give_n(c, me.side, BLESSING, me.g() as usize)),
                ..E
            },
        ),
        // U'cha the Mighty: Deathrattle: summon a 2/2 (4/4) Monkey, improved by the base for each
        // Tavern spell cast this game (2026-12-04 log: its counter rose 52, 54, 56, 58 per
        // spell).
        (
            "BG37_330",
            Script {
                deathrattle: Some(|c, me| {
                    let k = 2 * me.g() * (1 + spells_cast(c, me.side));
                    let pos = if me.pos == 0 && c.on_board(me.eid) {
                        c.pos_right_of(me.eid)
                    } else {
                        me.pos
                    };
                    let mut m = c.new_minion(me.side, cid(MONKEY));
                    m.set_stats(k, k);
                    c.summon(me.side, pos, m);
                }),
                shown: Some(|c, sh| {
                    let k = 2 * sh.g() * (1 + spells_cast(c, sh.side));
                    vec![k, k]
                }),
                ..E
            },
        ),
        // Ribbiting Magician: Avenge (4): your Tavern spells give an extra +1/+2 (+2/+4) this
        // game.
        (
            "BG37_323",
            Script {
                avenge: Some((4, 4, |c, me| {
                    add_spell_extra(c, me.side, me.g(), 2 * me.g())
                })),
                ..E
            },
        ),
        // Loti, Devilsaur Form: Mission: once this deals 60 damage, get 1 (2) random Tier 7
        // minion(s).
        (
            LOTI,
            Script {
                on_event: Some(|c, me, e| {
                    damage_mission(c, me, e, 60, |c, me| {
                        for _ in 0..me.g() {
                            if let Some(x) = c.random_minion(|d| d.tier == 7) {
                                c.give_card(me.side, x);
                            }
                        }
                    })
                }),
                listens: ev::DAMAGED,
                on_merge: Some(merge_mission::<60>),
                shown: Some(|_, sh| vec![60, 7, (60 - sh.counter()).max(0)]),
                ..E
            },
        ),
        // Elder Moonbeast: whenever you cast a spell on this, your Beasts have +2/+2 (+4/+4)
        // this game.
        (
            "BG37_328",
            Script {
                on_event: Some(|c, me, e| {
                    if aimed_at_me(c, me, e) {
                        beasts_this_game(c, me.side, 2 * me.g(), 2 * me.g());
                    }
                }),
                listens: ev::SPELL_CAST,
                ..E
            },
        ),
        // Goldrinn's Blessing: your Beasts have +1/+1 this game (plus Tavern spell extras).
        (
            BLESSING,
            Script {
                spell: Some(|c, me, _| {
                    let (ea, eh) = if crate::content::is_tavern_spell_instance(me.card, me.data) {
                        c.spell_extra(me.side)
                    } else {
                        (0, 0)
                    };
                    beasts_this_game(c, me.side, 1 + ea, 1 + eh);
                }),
                ..E
            },
        ),
        // ------------------------------------------------------------------ Timewarp
        // Timewarped Rylak: Taunt. Deathrattle: trigger the Battlecries of adjacent minions
        // (golden: twice).
        (
            "BG37_Giant_300",
            Script {
                deathrattle: Some(|c, me| {
                    let b = &c.boards[me.side];
                    // The dead Rylak has left the board: its neighbours are now at pos-1, pos.
                    // Triggered while alive (Monstrous Macaw), they are on both sides of it.
                    let slots = match b.iter().position(|m| m.eid == me.eid) {
                        Some(i) => [i.checked_sub(1), Some(i + 1)],
                        None => [me.pos.checked_sub(1), Some(me.pos)],
                    };
                    let ids: Vec<EntityId> = slots
                        .into_iter()
                        .flatten()
                        .filter_map(|i| b.get(i))
                        .filter(|m| m.alive() && m.eid != me.eid)
                        .map(|m| m.eid)
                        .collect();
                    for _ in 0..me.g() {
                        for &e in &ids {
                            c.trigger_battlecry_ext(me.side, e);
                        }
                    }
                }),
                ..E
            },
        ),
        // Timewarped Fruit Vendor: Activate (0): get 3 (6) Tavern Dish Bananas.
        (
            "BG37_Giant_301",
            Script {
                activate: Some((0, TargetSpec::None, |c, me, _| {
                    give_n(c, me.side, BANANA, 3 * me.g() as usize)
                })),
                ..E
            },
        ),
        // Timewarped Cub: Deathrattle: get 1 (2) Goldrinn's Blessing(s).
        (
            "BG37_Giant_302",
            Script {
                deathrattle: Some(|c, me| give_n(c, me.side, BLESSING, me.g() as usize)),
                ..E
            },
        ),
        // Timewarped Cage Gnawer: whenever another friendly Beast attacks, cast Goldrinn's
        // Blessing (golden: twice).
        (
            "BG37_Giant_303",
            Script {
                on_event: Some(|c, me, e| {
                    let Event::Attacks { side, attacker, .. } = e else {
                        return;
                    };
                    if *side != me.side
                        || *attacker == me.eid
                        || !c.minion(*attacker).is_some_and(|m| m.is(Races::BEAST))
                    {
                        return;
                    }
                    for _ in 0..me.g() {
                        c.cast_spell(me.side, cid(BLESSING), 0, 0, 0);
                    }
                }),
                listens: ev::ATTACKS,
                ..E
            },
        ),
        // Timewarped Huhuran: whenever you play a Deathrattle or Rally minion, trigger its
        // Deathrattles and Rallies (golden: twice).
        (
            "BG37_Giant_500",
            Script {
                on_event: Some(|c, me, e| {
                    let Event::Played { side, eid, .. } = e else {
                        return;
                    };
                    if *side != me.side || *eid == me.eid {
                        return;
                    }
                    let Some((dr, rally)) = c
                        .minion(*eid)
                        .map(|m| (minion_has(m, Hook::Deathrattle), minion_has(m, Hook::Rally)))
                    else {
                        return;
                    };
                    for _ in 0..me.g() {
                        if dr {
                            c.trigger_deathrattles(me.side, *eid);
                        }
                        if rally {
                            c.trigger_rally(me.side, *eid, 0);
                        }
                    }
                }),
                listens: ev::PLAYED,
                ..E
            },
        ),
        // Timewarped Sabercat: whenever a friendly Deathrattle minion dies, your Tavern spells
        // give an extra +1 (+2) Attack this game.
        (
            "BG37_Giant_823",
            Script {
                on_event: Some(|c, me, e| {
                    if let Event::Died { side, card, .. } = e
                        && *side == me.side
                        && db().get(*card).mech.has(Mech::DEATHRATTLE)
                    {
                        add_spell_extra(c, me.side, me.g(), 0);
                    }
                }),
                listens: ev::DIED,
                ..E
            },
        ),
    ]
}
