//! 37.2 client data (build 258741, Season 15): the card table passes 4096 entries, so CardId is
//! 32 bits wide; new cards are appended after the 37.0.3 table without moving any older index.
//! Card effects of the new content are not scripted yet: such cards report `implemented() ==
//! false`, which bg_advisor uses to skip a combat instead of playing them as blank minions.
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
    // Obsessive Artisan has a Mission effect, not just keywords: until it is scripted it must
    // not count as implemented.
    assert!(!implemented(cid("BG37_001")));
    assert!(implemented(cid("BG28_300")));
}

#[test]
fn a_state_from_the_37_0_3_table_still_loads() {
    // A game saved before 37.2 appended its cards: the same ids at the same indices, a shorter
    // pool table. It is widened and accepted; a table that is no prefix is still refused.
    let old_len = 3983;
    let mut g = game(37_203);
    g.pool.counts.truncate(old_len);
    g.card_table = db().prefix_fingerprints[old_len - 1];
    assert!(g.check_loaded().is_err());
    let mut other = g.clone();
    g.adopt_extended_table();
    assert!(g.check_loaded().is_ok());
    assert_eq!(g.pool.counts.len(), db().len());
    assert_eq!(g.card_table, db().fingerprint);
    other.card_table ^= 1;
    other.adopt_extended_table();
    assert!(other.check_loaded().is_err());
}
