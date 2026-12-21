//! Fixes from the review of the 37.2 scripts (Gemini's findings checked against the source,
//! 2026-12-04). One test per fixed behaviour.
mod common;
use common::*;
use taverngym::script::{Me, script};

const NIGHTMARE: &str = "BG26_055";
const RYLAK: &str = "BG37_Giant_300";
const GARGOYLE: &str = "BG37_041"; // Battlecry: get an Unholy Ritual.
const NZOTH: &str = "BGFYM_009";
const MANTID: &str = "BG22_402";
const NALAA: &str = "BG34_Giant_205"; // an All-type minion
const INFESTOR: &str = "BG37_051";
const TORMENTOR: &str = "BG37_049";
const MIRROR_MAGE: &str = "BG37_Giant_826";
const SERGEANT: &str = "BG37_Giant_820";
const BANKER: &str = "BG37_231";
const OSSIFIER: &str = "BG37_110";
const BANANA: &str = "BG28_897"; // Tavern Dish Banana, a Tavern spell aimed at a friendly minion
const CHAMELEON: &str = "BG37_321";
const BLOODFIN: &str = "BG37_023";
const UNHOLY_RITUAL: &str = "BG37_900";

fn golden_id(id: &str) -> String {
    db().get(db().golden_of(cid(id))).id.clone()
}

fn eid_of(g: &Game, p: PlayerId, i: usize) -> u32 {
    g.players[p].board[i].eid
}

#[test]
fn eternus_locks_the_turn_one_timewarp_cards_at_once() {
    // "Skip your first turn to visit the Major Timewarp instead. Lock cards you buy until you
    // spend 45 Gold." A card bought in that visit cannot be played on turn 1 either.
    let mut g = game(1);
    assert_eq!(g.turn, 1);
    g.players[0].powers.clear();
    g.players[0].set_hero_power(0, cid("BG37_HERO_301p"));
    let m = minion(&mut g, 0, GARGOYLE);
    g.with_recruit(0, |c| {
        taverngym::content::timewarp::bought(c, 0, Item::Minion(m));
    });
    assert_eq!(g.players[0].hand.len(), 1);
    assert!(g.players[0].hand[0].locked > 0);
    assert!(g.apply(0, Action::Play { hand: 0, pos: 0 }).is_err());
}

#[test]
fn nightmare_given_to_a_nightmare_is_summoned_when_that_one_dies() {
    // The first Nightmare gives the second "Deathrattle: Summon a Recurring Nightmare"; when the
    // second dies, that gained Deathrattle summons (it is not passed on again).
    let mut g = game(2);
    set_board(&mut g, 0, &[NIGHTMARE, NIGHTMARE]);
    let mut c = combat_ctx(&mut g);
    let (a, b) = (c.boards[0][0].eid, c.boards[0][1].eid);
    c.destroy(a);
    c.resolve_deaths();
    assert_eq!(c.minion(b).unwrap().gained_dr, vec![cid(NIGHTMARE)]);
    c.destroy(b);
    c.resolve_deaths();
    let names: Vec<bool> = c.boards[0].iter().map(|m| m.is_card(NIGHTMARE)).collect();
    assert_eq!(names, vec![true]);
}

#[test]
fn rylak_triggered_alive_triggers_both_neighbours() {
    // Monstrous Macaw-style trigger: Rylak is still on the board between its neighbours.
    let mut g = game(3);
    set_board(&mut g, 0, &[GARGOYLE, RYLAK, GARGOYLE]);
    let mut c = combat_ctx(&mut g);
    let r = c.boards[0][1].eid;
    let before = c.g.players[0].hand.len();
    c.trigger_deathrattles(0, r);
    assert_eq!(c.g.players[0].hand.len(), before + 2);
}

#[test]
fn nzoth_triggered_alive_stays_awake() {
    let mut g = game(4);
    set_board(&mut g, 0, &[NZOTH]);
    let mut c = combat_ctx(&mut g);
    let n = c.boards[0][0].eid;
    c.cs[0].deity_awakened = true;
    c.cs[0].deity_eid = n;
    c.trigger_deathrattles(0, n);
    assert!(c.cs[0].deity_awakened);
    assert_eq!(c.cs[0].deity_eid, n);
}

#[test]
fn mantid_queen_counts_an_all_type_minion_as_one_type() {
    let mut g = game(5);
    set_board(&mut g, 0, &[MANTID, NALAA]);
    let mut c = combat_ctx(&mut g);
    let q = c.boards[0][0].eid;
    let f = script(cid(MANTID)).unwrap().start_of_combat.unwrap();
    f(
        &mut c,
        Me {
            side: 0,
            eid: q,
            card: cid(MANTID),
            golden: false,
            opt: 0,
            pos: 0,
            data: 0,
        },
    );
    let m = c.minion(q).unwrap();
    assert_eq!((m.atk, m.hp), (10, 10));
}

#[test]
fn infestor_tentacles_keep_summon_buffs() {
    // A 10-Attack Underrot Infestor dies next to Tainted Tormentor (+3 Attack to each Aberration
    // you summon): the Tentacles come out at 10 + 3.
    let mut g = game(6);
    set_board(&mut g, 0, &[INFESTOR, TORMENTOR]);
    g.players[0].board[0].atk = 10;
    let mut c = combat_ctx(&mut g);
    let i = c.boards[0][0].eid;
    c.destroy(i);
    c.resolve_deaths();
    let tentacles: Vec<i32> = c.boards[0]
        .iter()
        .filter(|m| m.is_card("BGFYM_002t"))
        .map(|m| m.atk)
        .collect();
    assert_eq!(tentacles, vec![13, 13]);
}

#[test]
fn mirror_mage_gives_a_plain_copy_of_a_golden_minion() {
    let mut g = game(7);
    let gold = golden_id(GARGOYLE);
    set_board(&mut g, 0, &[MIRROR_MAGE, &gold]);
    g.apply(0, Action::Activate(0)).unwrap();
    let cards: Vec<CardId> = g.players[0].hand.iter().map(|h| h.item.card()).collect();
    assert_eq!(cards, vec![cid(GARGOYLE)]);
}

#[test]
fn set_deity_with_a_card_changes_every_players_deity() {
    use taverngym::debug::{DebugCmd, run_debug};
    for seed in 0..4 {
        let mut g = game(seed);
        run_debug(
            &mut g,
            DebugCmd::SetDeity {
                p: 0,
                atk: 9,
                hp: 9,
                golden: false,
                card: Some(NZOTH.into()),
            },
        )
        .unwrap();
        for (p, pl) in g.players.iter().enumerate() {
            if let Some(d) = &pl.deity {
                assert_eq!(d.card, cid(NZOTH), "seed {seed} player {p}");
            }
        }
    }
}

#[test]
fn sergeant_does_not_count_bonuses_it_was_made_with() {
    // "Improves permanently after this gains Attack": a copy made while the player's Undead have
    // +4 Attack has not gained Attack yet; a Health buff does not improve it, an Attack buff does.
    let mut g = game(8);
    g.players[0].stats.undead_atk = 4;
    set_board(&mut g, 0, &[SERGEANT]);
    let e = eid_of(&g, 0, 0);
    g.with_recruit(0, |c| c.buff(e, 0, 1));
    assert_eq!(g.players[0].board[0].counter, 0);
    g.with_recruit(0, |c| c.buff(e, 1, 0));
    assert_eq!(g.players[0].board[0].counter, 1);
}

#[test]
fn sergeant_improvements_survive_a_triple() {
    // flag::IMPROVES: the Golden keeps its parts' improvements.
    let mut g = game(9);
    g.cfg.triple_copies = 3;
    set_board(&mut g, 0, &[SERGEANT, SERGEANT]);
    for i in 0..2 {
        let e = eid_of(&g, 0, i);
        g.with_recruit(0, |c| c.buff(e, 1, 0));
    }
    let m = minion(&mut g, 0, SERGEANT);
    g.with_recruit(0, |c| {
        c.add_to_hand(0, Item::Minion(m));
    });
    let gold = g.players[0]
        .hand
        .iter()
        .find_map(|h| h.item.as_minion().filter(|m| m.golden).cloned())
        .or_else(|| g.players[0].board.iter().find(|m| m.golden).cloned())
        .expect("a Golden Sergeant");
    assert_eq!(gold.counter, 2);
}

#[test]
fn discounts_are_not_counted_twice_with_future_fighter() {
    // Future Fighter's "next Battlecry minion costs (1) less" and Crooked Banker's (1) less: a
    // 3-Gold Battlecry minion costs 1, not 0.
    let mut g = game(10);
    set_board(&mut g, 0, &[BANKER]);
    let m = minion(&mut g, 0, GARGOYLE);
    let sid = m.eid;
    g.players[0].shop = vec![taverngym::state::ShopSlot::new(sid, Item::Minion(m))];
    g.players[0].stats.battlecry_discounts = 1;
    g.players[0].gold = 10;
    assert_eq!(g.slot_price(0, 0).unwrap().0, 2);
    g.apply(0, Action::Activate(0)).unwrap();
    assert_eq!(g.slot_price(0, 0).unwrap().0, 1);
}

#[test]
fn per_turn_limits_belong_to_each_minion() {
    // Ossifier: "Whenever you cast a spell on this, summon a 1/1 Skeleton. (3 times per turn.)"
    // Each Ossifier has its own three.
    let mut g = game(11);
    set_board(&mut g, 0, &[OSSIFIER, OSSIFIER]);
    let second = eid_of(&g, 0, 1);
    for _ in 0..3 {
        give(&mut g, 0, BANANA);
        cast_on(&mut g, 0, 0);
    }
    let n = g.players[0].board.len();
    assert_eq!(n, 5, "three Skeletons from the first");
    give(&mut g, 0, BANANA);
    let i = g.players[0]
        .board
        .iter()
        .position(|m| m.eid == second)
        .unwrap();
    cast_on(&mut g, 0, i);
    assert_eq!(g.players[0].board.len(), 6, "the second still has its uses");
}

#[test]
fn chameleon_drops_only_the_copied_deathrattle() {
    let mut g = game(12);
    set_board(&mut g, 0, &[CHAMELEON]);
    g.players[0].gold = 10;
    g.apply(0, Action::Activate(0)).unwrap();
    g.apply(0, Action::Choose(0)).unwrap();
    assert_eq!(g.players[0].board[0].gained_dr.len(), 1);
    // A Deathrattle gained for good after the copy.
    g.players[0].board[0].gained_dr.push(cid(NIGHTMARE));
    end_turn_all(&mut g);
    let c = g.players[0]
        .board
        .iter()
        .find(|m| m.is_card(CHAMELEON))
        .unwrap();
    assert_eq!(c.gained_dr, vec![cid(NIGHTMARE)]);
}

#[test]
fn bloodfin_scholar_respects_the_spells_target_rule() {
    // Unholy Ritual targets an Undead: Bloodfin Scholar (a Murloc) is not a legal target and
    // there is no Undead, so nothing is cast.
    let mut g = game(13);
    set_board(&mut g, 0, &[BLOODFIN]);
    give(&mut g, 0, UNHOLY_RITUAL);
    g.apply(0, Action::EndTurn).unwrap();
    assert!(g.players[0].board[0].gained_dr.is_empty());
}

#[test]
fn owe_minion_puts_a_loaded_minion_into_the_next_combat() {
    // bg_advisor reads the minion Tavish's Lock and Load took (the power's
    // TAG_SCRIPT_DATA_ENT_1) and owes it with this command: it is summoned and fired at the
    // enemy in the combat. With an empty warband it alone decides the fight.
    use taverngym::debug::{DebugCmd, run_debug};
    let lock_and_load = "BG22_HERO_000p_Alt";
    let mut g = game(14);
    g.players[0].powers.clear();
    g.players[0].set_hero_power(0, cid(lock_and_load));
    set_board(&mut g, 0, &[]);
    set_board(&mut g, 1, &["BG25_001"]); // Risen Rider 2/1, Taunt, Reborn
    let owe = |g: &mut Game, power: &str| {
        run_debug(
            g,
            DebugCmd::OweMinion {
                p: 0,
                power: power.into(),
                card: "BG37_400".into(),
                golden: false,
                atk: Some(9),
                hp: Some(9),
            },
        )
    };
    assert!(
        owe(&mut g, "TB_BaconShop_HP_035").is_err(),
        "not this player's power"
    );
    owe(&mut g, lock_and_load).unwrap();
    let m = &g.players[0].owed[0].1;
    assert_eq!((m.atk, m.hp), (9, 9));
    assert_eq!(fight(&mut g).winner, 0);
}

#[test]
fn gaining_two_keywords_at_once_counts_as_two_gains() {
    // Checked on a 37.2 log: Al'Akir gave a minion Divine Shield and Windfury at once and
    // Driftaway Djinni triggered twice (9/15 to 15/23).
    let mut g = game(15);
    set_board(&mut g, 0, &["BG37_887", "BG25_001"]);
    let before = stats(&g, 0)[0];
    let t = eid_of(&g, 0, 1);
    let both = Kw(Kw::DIVINE_SHIELD.0 | Kw::WINDFURY.0);
    g.with_recruit(0, |c| c.give_kw(t, both));
    assert_eq!(stats(&g, 0)[0], (before.0 + 6, before.1 + 8));
}

#[test]
fn arm_power_makes_yshaarj_act_in_the_next_combat() {
    // bg_advisor arms Y'Shaarj when the log shows the power used this turn
    // (BACON_HERO_POWER_ACTIVATED): its Start of Combat summons a minion.
    use taverngym::debug::{DebugCmd, run_debug};
    let yshaarj = "TB_BaconShop_HP_103";
    let setup = |seed| {
        let mut g = game(seed);
        g.players[0].powers.clear();
        g.players[0].set_hero_power(0, cid(yshaarj));
        set_board(&mut g, 0, &[]);
        set_board(&mut g, 1, &[]);
        g
    };
    let arm = |g: &mut Game, power: &str| {
        run_debug(
            g,
            DebugCmd::ArmPower {
                p: 0,
                power: power.into(),
            },
        )
    };
    let mut g = setup(16);
    assert!(
        arm(&mut g, "BG22_HERO_000p_Alt").is_err(),
        "not a power that arms"
    );
    assert!(arm(&mut g, yshaarj).is_ok());
    assert_eq!(g.players[0].powers[0].counter, 1);
    assert_eq!(fight(&mut g).winner, 0);
    let mut g = setup(16);
    assert_ne!(fight(&mut g).winner, 0, "unarmed: nothing fights");
}

#[test]
fn keywords_from_a_log_keep_the_cards_own_cleave() {
    // Power.log has no Cleave tag: a scene that sets Blade Collector's keywords from a log
    // must not take away its "also damages the minions next to whomever this attacks".
    use taverngym::debug::{DebugCmd, run_debug};
    let mut g = game(17);
    set_board(&mut g, 0, &["BG26_817_G"]);
    run_debug(
        &mut g,
        DebugCmd::EditMinion {
            p: 0,
            zone: "board".into(),
            index: 0,
            atk: None,
            hp: None,
            keywords: Some(vec!["TAUNT".into()]),
            golden: None,
            attach: None,
            counter: None,
            gained: vec![],
        },
    )
    .unwrap();
    let kw = g.players[0].board[0].kw;
    assert!(kw.has(Kw::CLEAVE) && kw.has(Kw::TAUNT));
}

#[test]
fn squirky_gives_one_hand_spell_an_extra_three() {
    // "Activate (0): Choose a Tavern spell in your hand that gives stats. It gives an extra
    // +3/+3." Checked on a 37.2 log: the Seafood Stew's number went 2 to 5.
    let mut g = game(18);
    set_board(&mut g, 0, &["BG37_862", "BG25_001"]);
    g.players[0].hand.clear();
    give(&mut g, 0, "BG37_900"); // Unholy Ritual: no "+N" in its text
    let banana = give(&mut g, 0, BANANA);
    g.apply(0, Action::Activate(0)).unwrap();
    let Some(Pending::Target { options, .. }) = g.players[0].pending.last() else {
        panic!("expected a target choice")
    };
    assert_eq!(options, &vec![banana], "only the spell that gives stats");
    g.apply(0, Action::Choose(0)).unwrap();
    let before = stats(&g, 0)[1];
    cast_on(&mut g, 0, 1);
    assert_eq!(stats(&g, 0)[1], (before.0 + 5, before.1 + 5));
}

#[test]
fn deepwater_clan_buffs_the_target_and_every_murloc() {
    // "Give a minion +2/+2. Give your Murlocs +2/+2." A Murloc target gets both.
    let mut g = game(19);
    set_board(&mut g, 0, &["BG37_862", "BG25_001"]);
    let before = stats(&g, 0);
    give(&mut g, 0, "BG35_149");
    cast_on(&mut g, 0, 0);
    let after = stats(&g, 0);
    assert_eq!(after[0], (before[0].0 + 4, before[0].1 + 4));
    assert_eq!(after[1], before[1], "not a Murloc");
}

#[test]
fn timewarped_vaelastrasz_rally_gets_a_dragon() {
    // "Rally: Get a random Dragon." (golden: 2). A Rally fires when it attacks.
    let mut g = game(20);
    set_board(&mut g, 0, &["BG34_Giant_585_G"]);
    set_board(&mut g, 1, &["BG25_001"]);
    g.players[0].hand.clear();
    fight(&mut g);
    let dragons = g.players[0]
        .hand
        .iter()
        .filter(|h| db().get(h.item.card()).races.intersects(Races::DRAGON))
        .count();
    assert!(dragons >= 2, "got {dragons}");
}

#[test]
fn a_resilient_only_minion_counts_as_implemented() {
    // Hardy Felhound's text is just "Resilient"; a 37.2 review skipped whole rounds as if
    // the simulator lacked it.
    assert!(taverngym::script::implemented(cid("BG37_005")));
    assert!(taverngym::script::implemented(cid("BG37_005_G")));
}

#[test]
fn edit_minion_can_give_gained_deathrattles() {
    // A 37.2 log: a Wintergrasp Ghoul carried 14 Unholy Ritual Deathrattles (BG37_900e); with a
    // full board each one was an excess summon for Catacomb Crasher. A scene adds them this way.
    use taverngym::debug::{DebugCmd, run_debug};
    let mut g = game(21);
    set_board(&mut g, 0, &["BG34_694"]);
    let edit = |g: &mut Game, gained: Vec<String>| {
        run_debug(
            g,
            DebugCmd::EditMinion {
                p: 0,
                zone: "board".into(),
                index: 0,
                atk: None,
                hp: None,
                keywords: None,
                golden: None,
                attach: None,
                counter: None,
                gained,
            },
        )
    };
    assert!(
        edit(&mut g, vec!["BG25_001".into()]).is_err(),
        "Risen Rider: no Deathrattle"
    );
    edit(&mut g, vec![UNHOLY_RITUAL.into(), UNHOLY_RITUAL.into()]).unwrap();
    assert_eq!(g.players[0].board[0].gained_dr, vec![cid(UNHOLY_RITUAL); 2]);
}

#[test]
fn each_minion_summoned_onto_a_full_board_feeds_catacomb_crasher() {
    // "Whenever you would summon an excess minion, give your minions +2/+2 permanently." A 37.2
    // log: a Deathrattle summoning two Skeletons onto a full board triggered it twice.
    let mut g = game(22);
    set_board(
        &mut g,
        0,
        &[
            "BG30_129", "BG25_001", "BG25_001", "BG25_001", "BG25_001", "BG25_001", "BG25_001",
        ],
    );
    let before = stats(&g, 0);
    g.with_recruit(0, |c| c.summon_card(0, 0, cid("BG_ICC_026t"), 2));
    let after = stats(&g, 0);
    for (b, a) in before.iter().zip(&after) {
        assert_eq!((a.0, a.1), (b.0 + 6, b.1 + 4)); // 37.2.2: +3/+2 per excess minion
    }
}

#[test]
fn sr_scout_improves_by_two_tiers_at_the_end_of_each_turn() {
    // 37.2 logs: Tier 2 when bought, 4 after one end of turn, 6 after two (then it stays).
    const SR_SCOUT: &str = "BG37_Giant_895";
    let mut g = game(21);
    set_board(&mut g, 0, &[SR_SCOUT]);
    let e = eid_of(&g, 0, 0);
    let tier = |g: &Game| {
        let m = g.players[0].board.iter().find(|m| m.eid == e).expect("Sr. Scout on the board");
        (2 + m.counter).min(6)
    };
    assert_eq!(tier(&g), 2);
    g.with_recruit(0, |c| {
        c.run_board_hook(0, |s| s.end_of_turn, 1, "end of turn");
    });
    assert_eq!(tier(&g), 4);
    for _ in 0..2 {
        g.with_recruit(0, |c| {
            c.run_board_hook(0, |s| s.end_of_turn, 1, "end of turn");
        });
    }
    assert_eq!(tier(&g), 6);
}

#[test]
fn rite_of_atrocity_lets_you_choose_the_gift() {
    // "Choose a minion to get a plain copy of. Then choose a Dark Gift to give it."
    const RITE: &str = "BG37_Giant_886";
    const TARGET: &str = "BG26_146"; // Lullabot
    let mut g = game(31);
    g.turn = 10;
    set_board(&mut g, 0, &[TARGET]);
    give(&mut g, 0, RITE);
    let hand_before = g.players[0].hand.len() - 1;
    cast_on(&mut g, 0, 0);
    let Some(Pending::Discover { options, .. }) = g.players[0].pending.last().cloned() else {
        panic!("expected a Discover of the gift")
    };
    assert_eq!(options.len(), 3);
    let gifts: Vec<_> = options
        .iter()
        .map(|o| {
            let m = o.as_minion().expect("a minion");
            assert_eq!(m.card, cid(TARGET));
            assert_eq!(m.attached.len(), 1, "one Dark Gift each");
            m.attached[0]
        })
        .collect();
    let mut distinct = gifts.clone();
    distinct.sort_by_key(|x| x.0);
    distinct.dedup();
    assert_eq!(distinct.len(), 3, "three different gifts");
    g.apply(0, Action::Choose(1)).unwrap();
    assert_eq!(g.players[0].hand.len(), hand_before + 1);
    let got = g.players[0].hand.last().unwrap().item.as_minion().unwrap();
    assert_eq!(got.card, cid(TARGET));
    assert_eq!(got.attached, vec![gifts[1]]);
}
