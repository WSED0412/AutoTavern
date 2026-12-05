//! 37.2 client data (build 258741, Season 15): the card table passes 4096 entries, so CardId is
//! 32 bits wide; new cards are appended after the 37.0.3 table without moving any older index.
//! A card whose effect is not scripted (Squirky, Timewarped Holmes, ...) reports
//! `implemented() == false`, which bg_advisor uses to skip a combat instead of playing it as a
//! blank minion.
mod common;
use common::*;
use taverngym::script::implemented;

#[test]
fn table_passes_the_old_12_bit_limit() {
    assert_eq!(db().len(), 4311);
    let vanessa = cid("BG37_HERO_300");
    assert!(vanessa.idx() >= 4096, "{}", vanessa.idx());
    assert_eq!(db().get(vanessa).id, "BG37_HERO_300");
    assert_eq!(db().get(vanessa).name, "Vanessa the Ringleader");
}

#[test]
fn existing_indices_do_not_move() {
    // Indices of the 37.0.3 table (sorted by id) are kept; new cards come after them.
    assert_eq!(cid("BG28_300").idx(), 824);
    assert_eq!(cid("tt_004").idx(), 3982);
    assert!(cid("BG37_001").idx() >= 3983);
}

#[test]
fn instance_marks_keep_the_base_card() {
    for id in ["BG28_300", "BG37_HERO_300"] {
        let c = cid(id);
        assert_eq!(c.copy().base(), c);
        assert_eq!(c.copy().idx(), c.idx());
        assert_eq!(
            c.copy(),
            c.instance(1),
            "{id}: the first copy is instance 1"
        );
        let mut seen = std::collections::HashSet::new();
        for n in 0..CardId::INSTANCES {
            let i = c.instance(n);
            assert_eq!(i.base(), c, "{id} #{n}");
            assert_eq!(i.instance_ordinal(), n, "{id} #{n}");
            assert!(seen.insert(i), "{id} #{n} collides");
        }
    }
    assert_eq!(cid("BG28_300").instance(0), cid("BG28_300"));
}

#[test]
fn new_season_pools() {
    for id in ["BG37_HERO_300", "BG37_HERO_301"] {
        assert!(db().get(cid(id)).pools.hero, "{id}");
    }
    // New shop minions are offered; golden copies are not.
    assert!(db().get(cid("BG37_001")).pools.minion);
    assert!(!db().get(cid("BG37_001_G")).pools.minion);
    assert_eq!(db().get(cid("BG37_001")).tier, 2);
    // Rotated out in 37.2 (IS_BACON_POOL_MINION cleared): Mind Muck.
    assert!(!db().get(cid("BG23_357")).pools.minion);
}

#[test]
fn changed_stats_follow_the_client_data() {
    // BG32_891_G: Tier 5 -> 4, Attack 10 -> 8 in the 37.2 client data.
    let d = db().get(cid("BG32_891_G"));
    assert_eq!((d.tier, d.atk), (4, 8));
    // Fields the client data did not change keep the 37.0.3 server hotfix values.
    assert_eq!(db().get(cid("BG36_206")).tier, 5);
}

#[test]
fn unscripted_new_cards_are_not_implemented() {
    // Timewarped Holmes has an effect, not just keywords, and is not scripted: it must not
    // count as implemented.
    assert!(!implemented(cid("BG37_Giant_910")));
    assert!(implemented(cid("BG28_300")));
}

#[test]
fn ucha_monkey_is_improved_by_the_base_per_tavern_spell() {
    // A logged game: U'cha's counter rose 52, 54, 56, 58 with each Tavern spell, and its Monkey
    // came out 56/56. "Summon a 2/2 (4/4) Monkey. (Improved by each Tavern spell...)"
    for (id, k) in [("BG37_330", 1), ("BG37_330_G", 2)] {
        let mut g = game(37_330);
        set_board(&mut g, 0, &[id]);
        g.players[0].stats.tavern_spells_cast = 27;
        let mut c = combat_ctx(&mut g);
        let e = c.boards[0][0].eid;
        c.destroy(e);
        c.resolve_deaths();
        let m = &c.boards[0][0];
        assert_eq!((m.atk, m.hp), (56 * k, 56 * k), "{id}");
    }
}

#[test]
fn a_scene_can_set_the_deity_from_the_log() {
    // bg_advisor reads the Deity from the log's Secret Deity (its card and stats) and sets it
    // with this command; a player without one gets it.
    use taverngym::debug::{DebugCmd, run_debug};
    let mut g = game(1);
    g.players[0].deity = None;
    run_debug(
        &mut g,
        DebugCmd::SetDeity {
            p: 0,
            atk: 2356,
            hp: 2369,
            golden: false,
            card: Some("BGFYM_009".into()),
        },
    )
    .unwrap();
    let d = g.players[0].deity.clone().unwrap();
    assert_eq!((d.card, d.atk, d.hp), (cid("BGFYM_009"), 2356, 2369));
    assert_eq!(g.deity, Some(cid("BGFYM_009")));
    assert!(
        run_debug(
            &mut g,
            DebugCmd::SetDeity {
                p: 0,
                atk: 1,
                hp: 1,
                golden: false,
                card: Some("BG36_311".into()),
            },
        )
        .is_err(),
        "not a Deity"
    );
    // N'Zoth is Deity (3): three friendly Aberrations die, it awakens with those stats.
    set_board(&mut g, 0, &["BGFYM_002t", "BGFYM_002t", "BGFYM_002t"]);
    let mut c = combat_ctx(&mut g);
    for e in c.friendly(0) {
        c.destroy(e);
    }
    c.resolve_deaths();
    let woke = c.boards[0]
        .iter()
        .find(|m| m.is_card("BGFYM_009"))
        .map(|m| (m.atk, m.hp));
    assert_eq!(woke, Some((2356, 2369)));
}
