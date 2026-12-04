# TavernGym 37.2 card data (partial)

TavernGym 1.2.0 loads the Battlegrounds **37.2** card data (client **37.2.0.258741**, Season 15
"Warped Empire", 2026-12-01). This first step makes the engine know the new content; most new
card **effects are not scripted yet**.

## What changed

- **CardId is 32 bits.** 37.2 takes the table from 3983 to 4311 entries, past the 4096 that the
  12-bit index allowed. The low 16 bits are now the table index, the instance mark (Eclipse,
  Souvenir Stand, Cubes) moved from bits 12-15 to bits 16-19 with the same encoding, and
  `CardId::COPY` is `0x8_0000`. Every unmarked index is unchanged.
- **Saved states from 1.1.x do not load** (`check_loaded` refuses another card table): their
  instance-marked ids use the old 16-bit layout and would read as other cards. The released
  TavernBench set (`tavernbench/data/eval`) was saved with 37.0.3; its harness test is skipped
  until the set is rebuilt.
- **New cards are appended.** `tools/overlays/37.2.json` has a `new_cards` section; they come
  after the 37.0.3 table instead of being sorted in, so no existing CardId moves.
- **Card table** from the client data diff (HearthSim/hsdata `31b034c` → `79371753`), made by
  `tools/hsdata_overlay.py`:
  - 328 new cards: 67 shop minions with their golden copies and tokens, 21 Tavern spells
    (incl. Elemental Invocations and Timewarped spells), the heroes Vanessa the Ringleader and
    Eternus with their Hero Powers, and hero skins.
  - 184 changed cards (tier, stats, cost, races, keywords, names, texts). Fields the client
    data does not change keep their earlier values, so the 37.0.3 hotfix numbers survive.
  - **110 of them are marked `"reworked": true`**: their effect text or behaviour keywords
    changed, so the script they have plays the 37.0.3 effect. `card_json` reports the flag;
    bg_advisor refuses a scene with them as it does with unimplemented cards. Remove the flag
    from a card when its script follows 37.2.
  - Pools: shop minions 245 → 244 (67 new and 41 returning, 109 rotated out, incl. Naga),
    heroes 116 → 118, Tavern spells 70 → 74, Trinkets 233 → 215, Timewarp 253 → 404.

## Not done yet

- **About 100 of the 244 shop minions have no script** (the 67 new ones and most of the 41
  returning ones), so the simulated shop universe leaves them out and bg_advisor skips scenes
  with them.
- **Effects** of the new minions, spells, Hero Powers and Timewarped cards. They report
  `implemented() == false` (`debug::card_json` / `catalog_json`), so a caller can refuse a
  scene with them instead of playing them as blank minions.
- New keywords and mechanics: Resilient, Mission, Elemental Invocation, Timewarped Tavern.
- **Server rules the client data does not carry**: Trinkets are no longer offered in regular
  lobbies this season; Timewarp weights and lobby requirements of new Timewarped cards;
  Trinket offer races; lobby exclusions such as Sindragosa and Millhouse Manastorm in Pirate
  lobbies.
- Gentle Djinni (BGS_121) returns to the shop pool because the client data tags it a pool
  minion again; the 37.0.3 temporary ban list is server data and was not rechecked.
- 70 changed card texts keep their old wording: the client data leaves their numbers as `{0}`
  (`meta.unresolved_texts` in the overlay).

## Tests waiting for step 2

19 tests are `#[ignore = "37.2 ..."]` (run them with `cargo test -- --ignored`): they use a
reworked card (Hooktusk, Tichondrius, Rescue Bot, Stone Age Slab, Tentacular, Gentle Djinni,
Scarlet Survivor), a card that left the pool (Nadina the Red, Eudora, Spark Snapper, Utility
Drone), the superseded 37.0.2 data check, or seeded draws and Timewarp fixtures whose numbers
changed. Tests whose only change was a fixture's stats or pool membership were updated
(Lurking Leviathan 3/8, Shoalfin Mystic 3/3, Devilish Distractor 5/8, Timewarped Rewinder 4/6,
Risen Rider and Corrupted Coin as pool fixtures).

## Regenerating

```
git show <commit before 37.2>:crates/taverngym/data/cards.json > cards_3703.json
python tools/hsdata_overlay.py CardDefs.Bacon-256589.xml CardDefs.Bacon-258741.xml \
    RaceTagMap.xml --version 37.2 --client 37.2.0.258741 --hsdata-commit 79371753e30a \
    --table cards_3703.json
git checkout crates/taverngym/data/cards.json
python tools/gen_carddb.py --table tools/overlays/37.2.json
```

## Sources

- [HearthSim/hsdata 37.2.0.258741](https://github.com/HearthSim/hsdata/commit/79371753e30a)
- [37.2 patch notes summary (theclick.gg)](https://www.theclick.gg/?p=142830)
