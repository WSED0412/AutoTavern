//! Battlegrounds 37.2 Elementals and the Elemental Invocations (Tavern and Timewarp).
//! "Whenever a friendly minion gains a Bonus Keyword" listens to `Event::KeywordGained`.

use super::*;

pub const INVOCATIONS: [&str; 4] = ["BG37_891", "BG37_892", "BG37_893", "BG37_890"]; // Earth Fire Air Water
const COMMAND: &str = "BG37_894";
const SURPRISE: &str = "BG26_175"; // Elemental of Surprise

fn random_invocation(c: &mut Ctx) -> CardId {
    cid(INVOCATIONS[c.g.rng.below(INVOCATIONS.len())])
}

fn give_invocations(c: &mut Ctx, side: Side, n: i32) {
    for _ in 0..n {
        let i = random_invocation(c);
        c.give_card(side, i);
    }
}

/// An Invocation: +n/+n (plus Tavern spell extras); an Elemental also gets `k` until next
/// turn.
fn invocation(c: &mut Ctx, me: Me, t: EntityId, n: i32, k: Kw) {
    c.spell_buff(me, t, n, n);
    if c.find_any(t).is_some_and(|m| m.is(Races::ELEMENTAL)) {
        c.give_kw_temp(t, k);
    }
}

fn kw_gained(me: Me, e: &Event) -> bool {
    matches!(e, Event::KeywordGained { side, .. } if *side == me.side)
}

fn buff_elementals(c: &mut Ctx, side: Side, a: i32, h: i32) {
    for t in c.friendly_where(side, |m| m.is(Races::ELEMENTAL)) {
        c.buff(t, a, h);
    }
}

fn get_random_elementals(c: &mut Ctx, me: Me, n: i32) {
    let tier = c.tier(me.side);
    let own = db().normal_of(me.card);
    for _ in 0..n {
        if let Some(x) = c.random_minion(|d| {
            d.races.intersects(Races::ELEMENTAL) && d.tier <= tier && d.cid != own
        }) {
            c.give_card(me.side, x);
        }
    }
}

fn spell(f: crate::script::FxT) -> Script {
    Script {
        spell: Some(f),
        spell_target: TargetSpec::Friendly,
        ..E
    }
}

pub fn scripts() -> Vec<(&'static str, Script)> {
    vec![
        (
            "BG37_891",
            spell(|c, me, t| invocation(c, me, t, 3, Kw::TAUNT)),
        ),
        (
            "BG37_892",
            spell(|c, me, t| invocation(c, me, t, 4, Kw::REBORN)),
        ),
        (
            "BG37_893",
            spell(|c, me, t| invocation(c, me, t, 5, Kw::WINDFURY)),
        ),
        (
            "BG37_890",
            spell(|c, me, t| invocation(c, me, t, 6, Kw::DIVINE_SHIELD)),
        ),
        // Command the Elements: get all 4 Elemental Invocations.
        (
            COMMAND,
            Script {
                spell: Some(|c, me, _| {
                    for i in INVOCATIONS {
                        c.give_card(me.side, cid(i));
                    }
                }),
                ..E
            },
        ),
        // Tsunami Surfer: at the end of your turn, get 1 (2) random Elemental Invocation(s).
        (
            "BG37_015",
            Script {
                end_of_turn: Some(|c, me| give_invocations(c, me.side, me.g())),
                ..E
            },
        ),
        // Driftaway Djinni: whenever a friendly minion gains a Bonus Keyword, gain +3/+4
        // (golden: twice).
        (
            "BG37_887",
            Script {
                on_event: Some(|c, me, e| {
                    if kw_gained(me, e) {
                        c.buff(me.eid, 3 * me.g(), 4 * me.g());
                    }
                }),
                listens: ev::KEYWORD_GAINED,
                ..E
            },
        ),
        // Effusive Dancer: Battlecry and Deathrattle: get 1 (2) random Elemental
        // Invocation(s).
        (
            "BG37_016",
            Script {
                battlecry: Some(|c, me, _| give_invocations(c, me.side, me.g())),
                deathrattle: Some(|c, me| give_invocations(c, me.side, me.g())),
                ..E
            },
        ),
        // Crafty Cookfire: Mission: once friendly minions gain Bonus Keywords 8 times, get 1
        // (2) Elemental(s) of Surprise.
        (
            "BG37_886",
            Script {
                on_event: Some(|c, me, e| {
                    if !kw_gained(me, e) {
                        return;
                    }
                    let before = c.minion(me.eid).map_or(0, |m| m.counter);
                    if before < 8 && c.counter_perm(me.side, me.eid, 1) >= 8 {
                        give_n(c, me.side, SURPRISE, me.g() as usize);
                    }
                }),
                listens: ev::KEYWORD_GAINED,
                shown: Some(|_, sh| vec![8, (8 - sh.counter()).max(0)]),
                ..E
            },
        ),
        // Thunder Knight: when you sell this, get 1 (2) Command(s) the Elements.
        (
            "BG37_013",
            Script {
                on_sell: Some(|c, me| give_n(c, me.side, COMMAND, me.g() as usize)),
                ..E
            },
        ),
        // Wave Watcher: at the end of your turn, give your Elementals +3/+3 (golden: twice),
        // repeated for each different Bonus Keyword in your warband.
        (
            "BG37_883",
            Script {
                end_of_turn: Some(|c, me| {
                    let times = me.g() * (1 + distinct_bonus_keywords(c, me.side));
                    for _ in 0..times {
                        buff_elementals(c, me.side, 4, 3);
                    }
                }),
                ..E
            },
        ),
        // Gentle Djinni (37.2): Taunt. Deathrattle: get 1 (2) random Elemental(s).
        (
            "BGS_121",
            Script {
                deathrattle: Some(|c, me| get_random_elementals(c, me, me.g())),
                ..E
            },
        ),
        // Land Upheaver: Deathrattle: give your Elementals +2/+2 (golden: twice), improved by
        // the base for each Elemental you played this game.
        (
            "BG37_014",
            Script {
                deathrattle: Some(|c, me| {
                    let n = c
                        .player_ref(me.side)
                        .map_or(0, |p| p.stats.elementals_played);
                    let k = 1 + n;
                    for _ in 0..me.g() {
                        buff_elementals(c, me.side, 3 * k, 2 * k);
                    }
                }),
                shown: Some(|c, sh| {
                    let n = c
                        .player_ref(sh.side)
                        .map_or(0, |p| p.stats.elementals_played);
                    vec![3 * (1 + n), 2 * (1 + n)]
                }),
                ..E
            },
        ),
        // Desert Duelist: whenever a friendly minion gains a Bonus Keyword, give your minions
        // +6/+6 (golden: twice).
        (
            "BG37_888",
            Script {
                on_event: Some(|c, me, e| {
                    if kw_gained(me, e) {
                        let k = 6 * me.g();
                        for t in c.friendly(me.side) {
                            c.buff(t, k, k);
                        }
                    }
                }),
                listens: ev::KEYWORD_GAINED,
                ..E
            },
        ),
        // ------------------------------------------------------------------ Timewarp
        // Timewarped Outpourer: whenever you play an Elemental, cast 1 (2) random Elemental
        // Invocation(s) on it.
        (
            "BG37_Giant_835",
            Script {
                on_event: Some(|c, me, e| {
                    let Event::Played { side, eid, played } = e else {
                        return;
                    };
                    if *side != me.side
                        || played.source == me.eid
                        || !played.races.intersects(Races::ELEMENTAL)
                    {
                        return;
                    }
                    for _ in 0..me.g() {
                        let i = random_invocation(c);
                        c.cast_spell(me.side, i, 0, *eid, 0);
                    }
                }),
                listens: ev::PLAYED,
                ..E
            },
        ),
        // Timewarped Avalanche Caller: Activate (0): sell another friendly minion to gain its
        // Bonus Keywords and its stats (golden: double).
        (
            "BG37_Giant_836",
            Script {
                activate: Some((0, TargetSpec::FriendlyOther, |c, me, t| {
                    let Some((s, i)) = c.locate(t) else {
                        return;
                    };
                    let (a, h, kw) = {
                        let m = &c.boards[s][i];
                        (m.atk, m.hp, m.kw)
                    };
                    c.sell_minion(me.side, i);
                    c.buff(me.eid, a * me.g(), h * me.g());
                    let kws = super::demons::bonus_keywords(kw);
                    for k in Kw::BONUS {
                        if kws.has(k) {
                            c.give_kw(me.eid, k);
                        }
                    }
                })),
                ..E
            },
        ),
        // Timewarped Thunder Knight: Battlecry and Deathrattle: get 1 (2) Command(s) the
        // Elements.
        (
            "BG37_Giant_830",
            Script {
                battlecry: Some(|c, me, _| give_n(c, me.side, COMMAND, me.g() as usize)),
                deathrattle: Some(|c, me| give_n(c, me.side, COMMAND, me.g() as usize)),
                ..E
            },
        ),
    ]
}
