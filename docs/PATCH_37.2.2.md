# TavernGym 37.2.2

Battlegrounds **37.2.2** (client 37.2.2.260263, 2026-12-10). Source: the official patch notes
(news/24323167) and the HearthSim/hsdata diff `79371753` -> `22e9205de899`.

## Data

`tools/overlays/37.2.2.json` (252 changed cards, applied after 37.2 by `tools/gen_carddb.py`):
stats, tiers, costs, keywords, texts, hero armor, and the shop pool (Leyline Surfacer and Air
Baller return; Arcane Absorption returns). 90 stat/tier/cost lines of the notes were checked
against the table: no mismatch.

## Scripts updated (all listed in the overlay's `meta.rescripted`, so none is flagged `reworked`)

Dragons: Nether Drake +2/+1, Reverber Drake (any friendly minion), Kalecgos +3/+3.
Neutral: Sin'dorei Straight Shot removes Taunt, Reborn and Resilient only; Eclectic Musician +4/+3.
Beasts: Humming Bird (all minions), Goldrinn +6/+6, Goldrinn's Blessing +2/+2, Lurking Leviathan
+3, Loti 40, Treasure Parrot 30, Ribbiting Magician Avenge (3) +2/+1, Elder Moonbeast +3/+3.
Undead: Unholy Ritual one Skeleton, Colossus +12, Abomination +3/+3 (+9/+9), Crasher +3/+2, Shackled
Shade +3, Plaguerunner +3 (+6), Crypt Crawler 15.
Mechs: Sanctify +4/+2, Light Generator +2, Ancestral Automaton +4/+2 per other one.
Others: Rogers 10 Gold, Ambitious Cannoneer 6 Attack, Freedom Fighter +5/+5, Void Pup Trainer +5/+5,
Ashen Corruptor +1/+1, Devilish Distractor +1/+2, Waveling +6/+6, Easterly Winds +10/+10, Land
Upheaver +3/+2, Wave Watcher +4/+3, Greymist Infiltrator counts damage it deals (15), Shadow of
Doubt +5/+5, Thorn-witch +2/+2, Geopriestess and Earthsong Shaman affect other minions only,
Dauntless Adventurer is now Activate (1) on another friendly minion, Last One Standing +8/+8,
Stone Age Slab +30/+30.

Timewarp: Scourfin, Nomi, Interpreter, Saurolisk, Murcules, Rewinder, Jazzer, Kil'jaeden, Peggy,
Hyena, Traveler (Avenge 3), Ghoul-acabra, Jungle King +4/+4, Overfiend, Imp-filtrator, Squallfin,
Raider, Bandit (3 Gems), Anub'arak, Evolution 40/40, Recyclebot (2 Satellites; golden 2 Golden),
Cage Gnawer (Avenge 3), Engineer, Mosher +30, Soldier (only outside combat), Duke +3/+3, K'Thir +3/+3,
Converter +3/+3, Spawn of N'Zoth (Attack only), Mycologist Activate (2), Sabercat +2, Clan Trainer
Activate (3), Morchie Activate (2). Pool bans: Clan Trainer and Skipper (Voone, Reno, Zerek,
Eternus, Morchie, Sylvanas), Future Fighter (see `timewarp.rs`).

## Not simulated

Voidpriest banned in Duos and Voidpriest Cloner (no Duos mode), the Double Time offer rule, the
removed "appearance boost for new Timewarped cards" (server weights), and the bug fixes for
Hooktusk + Amalgam, Huhuran (already ran both effects) and Efficient Engineer + Murk-Eye (the
engine already triggers Murk-Eye).
