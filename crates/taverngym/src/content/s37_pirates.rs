//! Battlegrounds 37.2 Pirates (Tavern and Timewarp). "Reduce the cost of a card in the
//! Tavern" lowers that slot's price override (`ShopSlot::price`) from its current price.

use super::*;

/// Lower the price of the Tavern card at slot `i` of `side` by `n` (not below 0).
pub fn discount_slot(c: &mut Ctx, side: Side, i: usize, n: i32) {
    let Some(p) = c.owner[side] else { return };
    let Some((price, _, _)) = c.g.slot_price(p, i) else {
        return;
    };
    if let Some(s) = c.g.players[p].shop.get_mut(i) {
        s.price = Some((price - n).max(0));
    }
}

fn shop_len(c: &Ctx, side: Side) -> usize {
    c.player_ref(side).map_or(0, |p| p.shop.len())
}

fn buff_pirates(c: &mut Ctx, side: Side, a: i32, h: i32, except: EntityId) {
    for t in c.friendly_where(side, |m| m.is(Races::PIRATE) && m.eid != except) {
        c.buff(t, a, h);
    }
}

fn random_bounty(c: &mut Ctx) -> CardId {
    cid(BOUNTIES[c.g.rng.below(BOUNTIES.len())])
}

pub fn scripts() -> Vec<(&'static str, Script)> {
    vec![
        // Hostile Haggler: at the start of your turn, reduce the cost of two random cards in
        // the Tavern by (1) (2).
        (
            "BG37_031",
            Script {
                start_of_turn: Some(|c, me| {
                    let n = shop_len(c, me.side);
                    for i in c.g.rng.sample_indices(n, 2) {
                        discount_slot(c, me.side, i, me.g());
                    }
                }),
                ..E
            },
        ),
        // Ambitious Cannoneer: Mission: end your turn with this at 7 Attack or higher to
        // increase your maximum Gold by 1 (2). Counter 1 = done.
        (
            "BG37_314",
            Script {
                end_of_turn: Some(|c, me| {
                    let Some((atk, done)) = c.minion(me.eid).map(|m| (m.atk, m.counter)) else {
                        return;
                    };
                    if done == 0 && atk >= 7 {
                        c.counter_perm(me.side, me.eid, 1);
                        c.add_max_gold(me.side, me.g());
                    }
                }),
                ..E
            },
        ),
        // Peggy Sturdybone (37.2): whenever a card is added to your hand, give another friendly
        // Pirate +2/+2 (golden: twice).
        (
            "BG25_032",
            Script {
                on_event: Some(|c, me, e| {
                    if !matches!(e, Event::CardAdded { side, .. } if *side == me.side) {
                        return;
                    }
                    for _ in 0..me.g() {
                        if let Some(t) =
                            c.random_friendly(me.side, |m| m.eid != me.eid && m.is(Races::PIRATE))
                        {
                            c.buff(t, 2, 2);
                        }
                    }
                }),
                listens: ev::CARD_ADDED,
                ..E
            },
        ),
        // Ruthless Pursuer: when you sell this, Refresh the Tavern with 2 (4) extra Bounties
        // that cost (1).
        (
            "BG37_232",
            Script {
                on_sell: Some(|c, me| {
                    c.refresh_shop(me.side);
                    let Some(p) = c.owner[me.side] else { return };
                    for _ in 0..2 * me.g() {
                        let b = random_bounty(c);
                        let sid = c.g.alloc_eid();
                        let mut slot = crate::state::ShopSlot::new(sid, Item::spell(b));
                        slot.price = Some(1);
                        c.g.players[p].shop.push(slot);
                    }
                }),
                ..E
            },
        ),
        // Crooked Banker: Activate (1): reduce the cost of cards in the Tavern by (1) (2).
        (
            "BG37_231",
            Script {
                activate: Some((1, TargetSpec::None, |c, me, _| {
                    for i in 0..shop_len(c, me.side) {
                        discount_slot(c, me.side, i, me.g());
                    }
                })),
                ..E
            },
        ),
        // Freedom Fighter: whenever you buy a card that costs (2) or less, give your Pirates
        // +4/+4 (golden: twice). "Costs" = the Gold paid.
        (
            "BG37_033",
            Script {
                on_event: Some(|c, me, e| {
                    if let Event::Bought { side, price, .. } = e
                        && *side == me.side
                        && *price <= 2
                    {
                        let k = 4 * me.g();
                        buff_pirates(c, me.side, k, k, 0);
                    }
                }),
                listens: ev::BOUGHT,
                ..E
            },
        ),
        // Wizened Captain (37.2): whenever you cast a Tavern spell, give your Pirates +3/+2
        // (golden: twice).
        (
            "BG33_826",
            Script {
                on_event: Some(|c, me, e| {
                    if matches!(e, Event::SpellCast { side, tavern: true, .. } if *side == me.side)
                    {
                        buff_pirates(c, me.side, 3 * me.g(), 2 * me.g(), 0);
                    }
                }),
                listens: ev::SPELL_CAST,
                ..E
            },
        ),
        // ------------------------------------------------------------------ Timewarp
        // Timewarped Cutlassier: Mission: add 15 cards to your hand for your Tavern spells to
        // give an extra +5/+5 (+10/+10) this game.
        (
            "BG37_516",
            Script {
                on_event: Some(|c, me, e| {
                    if !matches!(e, Event::CardAdded { side, .. } if *side == me.side) {
                        return;
                    }
                    let before = c.minion(me.eid).map_or(0, |m| m.counter);
                    if before < 15
                        && c.counter_perm(me.side, me.eid, 1) >= 15
                        && let Some(p) = c.player(me.side)
                    {
                        let k = 5 * me.g();
                        p.stats.spell_atk = p.stats.spell_atk.saturating_add(k);
                        p.stats.spell_hp = p.stats.spell_hp.saturating_add(k);
                    }
                }),
                listens: ev::CARD_ADDED,
                shown: Some(|_, sh| vec![15, 5 * sh.g(), 5 * sh.g(), (15 - sh.counter()).max(0)]),
                ..E
            },
        ),
        // Timewarped Breakout: Battlecry, Deathrattle and Rally: get a Lockbox; if you already
        // have one, it opens 1 (2) turn(s) sooner instead.
        (
            "BG37_Giant_230",
            Script {
                battlecry: Some(|c, me, _| lockbox_or_hasten(c, me.side, me.g())),
                deathrattle: Some(|c, me| lockbox_or_hasten(c, me.side, me.g())),
                rally: Some(|c, me, _| lockbox_or_hasten(c, me.side, me.g())),
                ..E
            },
        ),
        // Timewarped Concierge: Tavern spells that give stats cost (1) (2) less: `slot_price`.
        ("BG37_Giant_231", E),
        // Timewarped Deliverer: Activate (2): Discover 1 (2) Golden Tier 4 minion(s).
        (
            "BG37_Giant_232",
            Script {
                activate: Some((2, TargetSpec::None, |c, me, _| {
                    for _ in 0..me.g() {
                        let options: Vec<Item> = c
                            .minion_options(me.side, 3, |d| d.tier == 4)
                            .into_iter()
                            .map(|it| match it {
                                Item::Minion(mut m) => {
                                    super::spells::make_golden(&mut m);
                                    Item::Minion(m)
                                }
                                other => other,
                            })
                            .collect();
                        c.offer_discover(me.side, me.card, options);
                    }
                })),
                ..E
            },
        ),
        // Timewarped Looter: whenever the Tavern would offer a minion from Tier 2 (golden: 3)
        // or below, it offers a Bounty instead (applied after each fill).
        (
            "BG37_Giant_233",
            Script {
                on_fill_shop: Some(|c, me| {
                    let Some(p) = c.owner[me.side] else { return };
                    let max = (1 + me.g()) as u8;
                    for i in 0..c.g.players[p].shop.len() {
                        let low = matches!(&c.g.players[p].shop[i].item,
                            Item::Minion(m) if !c.g.players[p].shop[i].kept && db().get(m.card).tier <= max);
                        if !low {
                            continue;
                        }
                        let b = random_bounty(c);
                        let old =
                            std::mem::replace(&mut c.g.players[p].shop[i].item, Item::spell(b));
                        if let Item::Minion(m) = old {
                            c.g.pool.return_minion(&m);
                        }
                    }
                }),
                ..E
            },
        ),
    ]
}

/// Timewarped Concierge's discount for Tavern spell `card` of player `pl` (0 if none).
pub fn concierge_discount(pl: &crate::state::Player, card: CardId) -> i32 {
    let tw = crate::cardid!("BG37_Giant_231");
    if !is_tavern_spell(card) || !db().get(card).text.contains('+') {
        return 0;
    }
    pl.board
        .iter()
        .filter(|m| db().normal_of(m.card) == tw)
        .map(|m| if m.golden { 2 } else { 1 })
        .sum()
}
