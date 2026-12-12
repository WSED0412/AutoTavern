//! Battlegrounds 37.2 Quilboar (Tavern and Timewarp). Blood Gem data: 1 Taunt, 2 Divine
//! Shield, 3 Reborn (for a Quilboar), 4 also a Tavern spell (see the BG20_GEM script).

use super::*;

fn give_gems(c: &mut Ctx, side: Side, n: i32, data: i32) {
    for _ in 0..n {
        c.add_to_hand(
            side,
            Item::Spell {
                card: cid(BLOOD_GEM),
                data,
            },
        );
    }
}

fn gems_on_all(c: &mut Ctx, side: Side, n: i32, f: impl Fn(&Minion) -> bool) {
    for t in c.friendly_where(side, f) {
        gems_on(c, side, t, n);
    }
}

fn bonus_count(kw: Kw) -> i32 {
    Kw::BONUS.iter().filter(|k| kw.has(**k)).count() as i32
}

/// A random Bonus Keyword the minion lacks (any if it has them all), until next turn.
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

pub fn scripts() -> Vec<(&'static str, Script)> {
    vec![
        // Moon-Bacon Jazzer: Battlecry: your Blood Gems give an extra +1 (+2) Health this game.
        (
            "BG26_159",
            Script {
                battlecry: Some(|c, me, _| gem_bonus(c, me.side, 0, me.g())),
                ..E
            },
        ),
        // Bristleback Bully: Taunt. Deathrattle: get 1 (2) Blood Gem(s) that also give a
        // Quilboar Taunt.
        (
            "BG35_432",
            Script {
                deathrattle: Some(|c, me| give_gems(c, me.side, me.g(), 1)),
                ..E
            },
        ),
        // Prickly Piper: Deathrattle: your Blood Gems give an extra +1 (+2) Attack this game.
        (
            "BG26_160",
            Script {
                deathrattle: Some(|c, me| gem_bonus(c, me.side, me.g(), 0)),
                ..E
            },
        ),
        // Tenacious Thorn-witch: Mission: once 8 spells are cast on this, your Blood Gems give
        // an extra +2/+2 (+4/+4) this game (37.2.2: was +2/+3).
        (
            "BG37_037",
            Script {
                on_event: Some(|c, me, e| {
                    if !aimed_at_me(c, me, e) {
                        return;
                    }
                    let before = c.minion(me.eid).map_or(0, |m| m.counter);
                    if before < 8 && c.counter_perm(me.side, me.eid, 1) >= 8 {
                        gem_bonus(c, me.side, 2 * me.g(), 2 * me.g());
                    }
                }),
                listens: ev::SPELL_CAST,
                shown: Some(|_, sh| vec![8, 2 * sh.g(), 2 * sh.g(), (8 - sh.counter()).max(0)]),
                ..E
            },
        ),
        // Redtusk Thornraiser: at the end of your turn, get 1 (2) Blood Gem(s) that also give a
        // Quilboar Reborn.
        (
            "BG35_433",
            Script {
                end_of_turn: Some(|c, me| give_gems(c, me.side, me.g(), 3)),
                ..E
            },
        ),
        // Brutal Bristlethorn: after you spend 5 Gold, gain 1 (2) random Bonus Keyword(s)
        // until next turn.
        (
            "BG37_038",
            Script {
                on_event: Some(|c, me, e| {
                    gold_counter(c, me, e, 5, |c, me| {
                        for _ in 0..me.g() {
                            random_bonus_temp(c, me.eid);
                        }
                    })
                }),
                listens: ev::GOLD_SPENT,
                shown: Some(|_, sh| vec![5, (5 - sh.counter()).max(0)]),
                ..E
            },
        ),
        // Three Lil' Quilboar: Deathrattle: this plays 3 (6) Blood Gems on all your Quilboar.
        (
            "BG26_867",
            Script {
                deathrattle: Some(|c, me| {
                    gems_on_all(c, me.side, 3 * me.g(), |m| m.is(Races::QUILBOAR))
                }),
                ..E
            },
        ),
        // Voidtouched Geopriestess: whenever a friendly minion gains a Bonus Keyword, this
        // plays 2 (4) Blood Gems on all your minions.
        (
            "BG37_034",
            Script {
                on_event: Some(|c, me, e| {
                    if matches!(e, Event::KeywordGained { side, .. } if *side == me.side) {
                        let own = me.eid;
                        gems_on_all(c, me.side, 2 * me.g(), move |m| m.eid != own);
                    }
                }),
                listens: ev::KEYWORD_GAINED,
                ..E
            },
        ),
        // Dauntless Adventurer (37.2.2): Activate (1): this plays 2 (4) Blood Gems on another
        // friendly minion, improved by the base for each different Bonus Keyword in your
        // warband.
        (
            "BG37_035",
            Script {
                activate: Some((1, TargetSpec::FriendlyOther, |c, me, t| {
                    let n = 2 * me.g() * (1 + distinct_bonus_keywords(c, me.side));
                    gems_on(c, me.side, t, n);
                })),
                shown: Some(|c, sh| {
                    vec![1, 2 * sh.g() * (1 + distinct_bonus_keywords(c, sh.side))]
                }),
                ..E
            },
        ),
        // Bloodsnout Warlord (37.2): whenever a friendly Rally minion attacks, this plays 3 (6)
        // Blood Gems on all your minions.
        (
            "BG33_884",
            Script {
                on_event: Some(|c, me, e| {
                    let Event::Attacks { side, attacker, .. } = e else {
                        return;
                    };
                    if *side != me.side
                        || !c.minion(*attacker).is_some_and(|m| {
                            crate::script::minion_has(m, crate::script::Hook::Rally)
                        })
                    {
                        return;
                    }
                    gems_on_all(c, me.side, 3 * me.g(), |_| true);
                }),
                listens: ev::ATTACKS,
                ..E
            },
        ),
        // Earthsong Shaman: Windfury. At the end of your turn, this plays 1 (2) Blood Gem(s) on
        // your minions, repeated for each Bonus Keyword this has.
        (
            "BG35_431",
            Script {
                end_of_turn: Some(|c, me| {
                    let k = c.minion(me.eid).map_or(0, |m| bonus_count(m.kw));
                    let own = me.eid;
                    gems_on_all(c, me.side, me.g() * (1 + k), move |m| m.eid != own);
                }),
                ..E
            },
        ),
        // ------------------------------------------------------------------ Timewarp
        // Timewarped Prophet of the Boar: Taunt. After you play a Quilboar, get 1 (2) Blood
        // Gem(s) and play 1 (2) more on this.
        (
            "BG37_Giant_815",
            Script {
                on_event: Some(|c, me, e| {
                    if let Event::Played { side, played, .. } = e
                        && *side == me.side
                        && played.source != me.eid
                        && played.races.intersects(Races::QUILBOAR)
                    {
                        give_gems(c, me.side, me.g(), 0);
                        gems_on(c, me.side, me.eid, me.g());
                    }
                }),
                listens: ev::PLAYED,
                ..E
            },
        ),
        // Timewarped Scrapsmith: Battlecry and Deathrattle: get 1 (2) Blood Gem(s) that give a
        // Quilboar Taunt, Divine Shield or Reborn (random).
        (
            "BG37_Giant_816",
            Script {
                battlecry: Some(|c, me, _| {
                    for _ in 0..me.g() {
                        let d = 1 + c.g.rng.below(3) as i32;
                        give_gems(c, me.side, 1, d);
                    }
                }),
                deathrattle: Some(|c, me| {
                    for _ in 0..me.g() {
                        let d = 1 + c.g.rng.below(3) as i32;
                        give_gems(c, me.side, 1, d);
                    }
                }),
                ..E
            },
        ),
        // Timewarped Flat Tusk: whenever you spend 5 Gold, this plays 1 (2) Blood Gem(s) on all
        // your Quilboar.
        (
            "BG37_Giant_810",
            Script {
                on_event: Some(|c, me, e| {
                    gold_counter(c, me, e, 5, |c, me| {
                        gems_on_all(c, me.side, me.g(), |m| m.is(Races::QUILBOAR))
                    })
                }),
                listens: ev::GOLD_SPENT,
                shown: Some(|_, sh| vec![5, (5 - sh.counter()).max(0)]),
                ..E
            },
        ),
        // Timewarped Endurer: after you play a Blood Gem on a minion, give it Resilient until
        // next turn (3 (6) times per turn).
        (
            "BG37_Giant_811",
            Script {
                on_event: Some(|c, me, e| {
                    let Event::GemPlayed { side, target } = e else {
                        return;
                    };
                    if *side != me.side || c.find_any(*target).is_some_and(|m| m.has(Kw::RESILIENT))
                    {
                        return;
                    }
                    if !use_per_turn(c, me.eid, 3 * me.g()) {
                        return;
                    }
                    c.give_kw_temp(*target, Kw::RESILIENT);
                }),
                listens: ev::GEM_PLAYED,
                flags: flag::TURN_USES,
                start_of_turn: Some(reset_turn_uses),
                ..E
            },
        ),
        // Timewarped Gem Smuggler: Battlecry and Activate (0): this plays 2 (4) Blood Gems on
        // all your other minions.
        (
            "BG37_Giant_812",
            Script {
                battlecry: Some(|c, me, _| {
                    gems_on_all(c, me.side, 2 * me.g(), |m| m.eid != me.eid)
                }),
                activate: Some((0, TargetSpec::None, |c, me, _| {
                    gems_on_all(c, me.side, 2 * me.g(), |m| m.eid != me.eid)
                })),
                ..E
            },
        ),
    ]
}
