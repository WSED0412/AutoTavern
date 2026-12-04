//! Tests for the 37.2 cards of `content/season37.rs`.

mod common;
#[allow(unused_imports)]
use common::*;

use taverngym::script::implemented;
use taverngym::state::ShopSlot;

const TRIPLE_REWARD: &str = "TB_BaconShop_Triples_01";

fn rewards(g: &Game) -> usize {
    g.players[0]
        .hand
        .iter()
        .filter(|h| h.item.card() == cid(TRIPLE_REWARD))
        .count()
}

#[test]
fn cut_rate_crewman_costs_two() {
    let mut g = game(37_238);
    let m = minion(&mut g, 0, "BG37_238");
    g.players[0].shop.clear();
    g.players[0]
        .shop
        .push(ShopSlot::new(m.eid, Item::Minion(m)));
    assert_eq!(g.slot_price(0, 0).map(|x| x.0), Some(2));
    g.players[0].gold = 2;
    g.apply(0, Action::Buy(0)).unwrap();
    assert_eq!(g.players[0].gold, 0);
    assert!(implemented(cid("BG37_238")));
}

#[test]
fn free_travel_winner_mission_completes_once() {
    let mut g = game(30_103);
    give(&mut g, 0, "BG30_103");
    play_last(&mut g, 0);
    // It fights an empty warband and survives: one Triple Reward, and the mission is done.
    end_turn_all(&mut g);
    assert_eq!(rewards(&g), 1);
    end_turn_all(&mut g);
    assert_eq!(rewards(&g), 1, "a Mission completes once");

    // Dies in combat: no reward; survives later: the reward then.
    let mut g = game(30_104);
    give(&mut g, 0, "BG30_103_G");
    play_last(&mut g, 0);
    // Playing a golden minion gives its own Triple Reward.
    let base = rewards(&g);
    let w = g.players[0].board[0].eid;
    {
        let mut c = combat_ctx(&mut g);
        c.destroy(w);
        c.resolve_deaths();
    }
    assert_eq!(g.players[0].board[0].counter, 1, "died in combat");
    end_turn_all(&mut g);
    assert_eq!(rewards(&g), base);
    end_turn_all(&mut g);
    assert_eq!(rewards(&g), base + 2, "golden: two");
}
