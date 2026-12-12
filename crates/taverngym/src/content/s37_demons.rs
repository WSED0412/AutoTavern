//! Battlegrounds 37.2 Demons (Tavern and Timewarp).

use super::*;

const STAFF: &str = "BG28_886"; // Staff of Enrichment

fn buff_demons(c: &mut Ctx, side: Side, a: i32, h: i32) {
    for t in c.friendly_where(side, |m| m.is(Races::DEMON)) {
        c.buff(t, a, h);
    }
}

fn shop_stats(c: &Ctx, side: Side, sid: EntityId) -> Option<(i32, i32)> {
    c.player_ref(side)?.shop.iter().find_map(|s| match &s.item {
        Item::Minion(m) if s.sid == sid => Some((m.atk, m.hp)),
        _ => None,
    })
}

fn attacked(me: Me, e: &Event) -> bool {
    matches!(e, Event::Attacks { defender, .. } if *defender == me.eid)
}

pub fn scripts() -> Vec<(&'static str, Script)> {
    vec![
        // Hardy Felhound: Resilient (keyword only).
        // Imp-erial: Taunt, Resilient. Mission: once this is attacked 5 times, get 1 (2)
        // random Golden Demon(s).
        (
            "BG37_008",
            Script {
                on_event: Some(|c, me, e| {
                    if !attacked(me, e) {
                        return;
                    }
                    let before = c.minion(me.eid).map_or(0, |m| m.counter);
                    if before >= 5 {
                        return;
                    }
                    if c.counter_perm(me.side, me.eid, 1) >= 5 {
                        let tier = c.tier(me.side);
                        for _ in 0..me.g() {
                            if let Some(x) = c.random_minion(|d| {
                                d.races.intersects(Races::DEMON) && d.tier <= tier
                            }) {
                                c.give_card(me.side, db().golden_of(x));
                            }
                        }
                    }
                }),
                listens: ev::ATTACKS,
                shown: Some(|_, sh| vec![5, (5 - sh.counter()).max(0)]),
                ..E
            },
        ),
        // Shadowdancer: Taunt. Deathrattle: get 1 (2) Staff(s) of Enrichment.
        (
            "BG32_891",
            Script {
                deathrattle: Some(|c, me| give_n(c, me.side, STAFF, me.g() as usize)),
                ..E
            },
        ),
        // Pain Promoter: +1/+2 (+2/+4) per damage your hero has taken this game:
        // `engine::bonus_of` (PlayerStats::hero_damage_taken).
        ("BG37_007", E),
        // Dream Inquisitor: whenever you cast a Tavern spell, deal 1 damage to your hero and
        // give your Demons +1/+1 (golden: twice).
        (
            "BG32_892",
            Script {
                on_event: Some(|c, me, e| {
                    if !matches!(e, Event::SpellCast { side, tavern: true, .. } if *side == me.side)
                    {
                        return;
                    }
                    for _ in 0..me.g() {
                        c.hero_damage(me.side, 1);
                        buff_demons(c, me.side, 1, 1);
                    }
                }),
                listens: ev::SPELL_CAST,
                ..E
            },
        ),
        // Void Pup Trainer: Battlecry: minions in the Tavern from Tier 3 and below have +5/+5
        // (+10/+10) this game.
        (
            "BG35_152",
            Script {
                battlecry: Some(|c, me, _| {
                    let k = 5 * me.g();
                    if let Some(p) = c.player(me.side) {
                        p.stats.tavern_low_atk = p.stats.tavern_low_atk.saturating_add(k);
                        p.stats.tavern_low_hp = p.stats.tavern_low_hp.saturating_add(k);
                    }
                    let low: Vec<EntityId> = c
                        .player_ref(me.side)
                        .map(|p| {
                            p.shop
                                .iter()
                                .filter(|s| matches!(&s.item, Item::Minion(m) if db().get(m.card).tier <= 3))
                                .map(|s| s.sid)
                                .collect()
                        })
                        .unwrap_or_default();
                    for sid in low {
                        c.buff(sid, k, k);
                    }
                }),
                ..E
            },
        ),
        // Nonchalant Napper: Resilient. Whenever this is attacked, get 1 (2) random Tavern
        // spell(s).
        (
            "BG37_006",
            Script {
                on_event: Some(|c, me, e| {
                    if !attacked(me, e) {
                        return;
                    }
                    let tier = c.tier(me.side);
                    for _ in 0..me.g() {
                        if let Some(s) = c.random_spell(|d| d.tier <= tier) {
                            c.give_card(me.side, s);
                        }
                    }
                }),
                listens: ev::ATTACKS,
                ..E
            },
        ),
        // ------------------------------------------------------------------ Timewarp
        // Timewarped Assistant: Battlecry and Rally: add 1 (2) Fodder(s) to your next 3
        // Refreshes.
        (
            "BG37_Giant_304",
            Script {
                battlecry: Some(|c, me, _| c.add_fodder(me.side, me.g() as u8, 3)),
                rally: Some(|c, me, _| c.add_fodder(me.side, me.g() as u8, 3)),
                ..E
            },
        ),
        // Timewarped Picky Eater: Activate (0): consume a minion in the Tavern: gain its Bonus
        // Keywords and its stats (golden: double).
        (
            "BG37_Giant_305",
            Script {
                activate: Some((0, TargetSpec::Tavern, |c, me, t| {
                    if let Some(kw) = c.consume(me.side, me.eid, t, me.g()) {
                        let kws = super::demons::bonus_keywords(kw);
                        for k in Kw::BONUS {
                            if kws.has(k) {
                                c.give_kw(me.eid, k);
                            }
                        }
                    }
                })),
                ..E
            },
        ),
        // Timewarped Mosher: Resilient. Activate (1): give another Demon +15 (+30) Health and
        // Resilient.
        (
            "BG37_Giant_502",
            Script {
                activate: Some((
                    1,
                    TargetSpec::FriendlyRaceOther(Races::DEMON),
                    |c, me, t| {
                        c.buff(t, 0, 30 * me.g());
                        c.give_kw(t, Kw::RESILIENT);
                    },
                )),
                ..E
            },
        ),
        // Timewarped Terrorguard: after you cast a Tavern spell, add 2 (4) Fodders to your
        // next Refresh.
        (
            "BG37_Giant_503",
            Script {
                on_event: Some(|c, me, e| {
                    if matches!(e, Event::SpellCast { side, tavern: true, .. } if *side == me.side)
                    {
                        c.add_fodder(me.side, 2 * me.g() as u8, 1);
                    }
                }),
                listens: ev::SPELL_CAST,
                ..E
            },
        ),
        // Timewarped Nether Construct: Activate (1): double (golden: triple) the stats of
        // minions in the Tavern.
        (
            "BG37_Giant_831",
            Script {
                activate: Some((1, TargetSpec::None, |c, me, _| {
                    for sid in c.tavern_minions(me.side) {
                        if let Some((a, h)) = shop_stats(c, me.side, sid) {
                            c.buff(sid, a.saturating_mul(me.g()), h.saturating_mul(me.g()));
                        }
                    }
                })),
                ..E
            },
        ),
    ]
}
