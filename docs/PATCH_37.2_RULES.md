# 37.2 rules to implement (step 2)

Source: [37.2 patch notes](https://hearthstone.blizzard.com/en-us/news/24316976/3702-patch-notes)
(read 2026-12-04). Card numbers come from the client data (`TAG_SCRIPT_DATA_NUM_n`, resolved
into the card texts by `tools/hsdata_overlay.py`).

## Season rules

- **Resilient** (new Bonus Keyword): "your minion takes half damage when attacked (rounded
  up)". Added to the Bonus Keyword pool; **Stealth leaves the pool**. Not stated: damage
  that is not from an attack (taken as unaffected), Divine Shield (the shield pops first).
- **Mission**: a goal with a one-time reward; "(N left!)" counter; "(Done!)" after.
- **Elemental Invocations** (1-Cost Tavern spells): Earth T2 +3/+3 (Elemental: Taunt until
  next turn), Fire T3 +4/+4 (Reborn), Air T4 +5/+5 (Windfury), Water T5 +6/+6 (Divine
  Shield). Command the Elements (T5, 3 Cost): get all 4.
- **Deities**: each has its own count of friendly Aberrations that must die each combat:
  C'Thun 4, Y'Shaarj 4, N'Zoth 3. It is summoned where the most recent Aberration died.
- **Trinkets rotate out** of regular lobbies. Heroes that use the Trinket pool (Marin the
  Manager, Buttons) still get them.
- **"When you have space in combat"** effects trigger after all Start of Combat effects.
- **Timewarped Tavern** on turns 6 and 9 (Minor: cards cost 1-2 Chronum; Major: 1-3).
- Hero lobby rules: Zerek's Timewarp restriction removed; Sindragosa and Millhouse banned
  from Pirate lobbies; Murozond and Morchie no longer banned from Aberration lobbies.

## New heroes

- Vanessa the Ringleader: Discover a Tier 1 minion (improved by each minion bought this
  turn).
- Eternus: skip your first turn to visit the Major Timewarp instead; cards you buy are
  locked until you spend 45 Gold.

## Order of work

1. Season rules above (they affect every game).
2. Eternus, Deity and discard cards (seen in the first logged games).
3. Missions, then tribes by how often they block a logged combat.
