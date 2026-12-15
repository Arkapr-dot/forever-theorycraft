# Sources

Every `sourced` value in the data files names one of these. Facts and numbers are taken, prose is not copied. A community source is not a game check: `sourced` values stay open until verified in game or in a combat log.

| Id | Source | Revision / date | Covers |
| --- | --- | --- | --- |
| `fh-wiki` | [Forever Hunter wiki](https://github.com/classic-hunter/forever-hunter/wiki) (community, includes a [testing methodology](https://github.com/classic-hunter/forever-hunter/wiki/Hunter-Testing-Methodology)) | wiki commit `ca7c415`, 8 Nov 2026, read 14 Dec 2026 | Stats, attack table, damage formulas, shot timing, ability changes, patch notes |
| `gamerguides` | [Gamer Guides: WoW Forever hunter talents](https://gamer-guides.com/warcraft-forever/hunter-talents-changes/) | read 14 Dec 2026 | Aimed Shot mana cost, Lone Wolf (20%) |
| `wowgg` | [wow.gg: Forever Marksmanship overview](https://wow.gg/guides/hunter-marksmanship-forever-overview) | read 14 Dec 2026 | Lone Wolf (20%) |
| `fc-site` | [ForeverChanges](https://foreverchanges.pro/): races and racials (`/racials`, used for `data/races.json`), patch notes, talents, builds, spells, items, sets, raids, BiS for the current Forever build | build `1.60.1.71427`, Dec 14 2026 hotfix, read 14 Dec 2026 | Current talent tooltips (best source for patch-fresh values); item, raid and BiS data for M7 to M9 |
| `cmangos` | [cmangos classic-db](https://github.com/cmangos/classic-db) (Classic 1.12 server data), tables `player_levelstats` and `player_classlevelstats` | commit `199a4bb`, read 15 Dec 2026 | Base strength, agility, stamina, intellect, spirit, health and mana per race, class and level 1 to 60. Converted by `scripts/import_base_stats.py` into `data/base-stats.json` and the `races` section of each class file. Race/class pairs new in Forever are estimated (placeholder); Skyborne has no data. Also `creature_template` 10184 for Onyxia's level, armor and nature resistance. |
| `cmangos` core | [cmangos mangos-classic](https://github.com/cmangos/mangos-classic) (Classic 1.12 server code), `Unit::OCTRegenMPPerSpirit`, `Player::UpdateManaRegen`, `Player::RegenerateAll`, `Unit::SetLastManaUse` | commit `e3e1c68`, read 15 Dec 2026 | Hunter mana per 2 s tick = 15 + spirit / 5; spirit regeneration pauses 5 s after spending mana while mp5 continues; "while casting" effects add up to 100% of spirit regeneration. The Forever wiki confirms the five-second rule but gives no numbers. |
| `onyxia-model` | Onyxia relative-DPS model (Model 1.0, class data edition), supplied by the user, kept at [data/raw/onyxia-model.md](raw/onyxia-model.md); built from 47 WoW Forever Progress kill summaries, [PullPlan](https://pullplan.net/onyxias-lair/onyxia.html) phase timings, [Swing Timer](https://swingtimer.com/raids/onyxias-lair/), [foreversync](https://foreversync.app/raids/onyxias-lair/onyxia), [zephras spell 1335243](https://zephras.com/forever/enUS/spell/1335243/) and the [raid nerf tracker](https://wowforeverraid.com/raid-nerfs) (enrage timer) | 15 Dec 2026 | Kill time 607 s (median of 29 kills under the 720 s timer; biased low because longer archived kills are dropped), phase shares 175/272/214, and uptime per spec family (air output, phase-3 loss, 10 s pull delay, 6 s landing gap; demonstration values, placeholder). Math re-derived here. Only the uptime curve is used; the opener burst is left out because the engine simulates cooldowns. Not fetched directly: those hosts are outside this project's network. |
| `fc-site` raids | [foreverchanges.pro/raids](https://foreverchanges.pro/raids) | build 1.60.1.71427, read 15 Dec 2026 | Raid list and boss order in `data/raids.json` (site listing order, not confirmed as kill order). |
| `fc-site` spellbook | [foreverchanges.pro/spellbook/hunter](https://foreverchanges.pro/spellbook/hunter) | build 1.60.1.71427, read 15 Dec 2026 | Ability icon names in `data/hunter/class.json` (display only). Also says Multi-Shot is instant in Forever (our data has a 0.5 s cast placeholder; to fix separately). |
| `user` | Tooltip and character sheets read by the project owner in game | 14 and 15 Dec 2026 | Lone Wolf (15%); Human Hunter level 1 sheet (`data/hunter/checks.json`); Sniper Shot ranks 1 to 3 (talent tooltip and trainer, build 1.60.1): 365 mana, 3.5 s cast, 15 s cooldown, weapon damage plus 320 / 450 (level 48) / 590 (level 58) |

## Using ForeverChanges

Its `robots.txt` allows the public pages but disallows `/api/`, `/search` and `/spell/`. Read only the allowed pages, at a low rate, and keep a copy of what a result depends on in this repository's data files instead of calling the site from the app. The site shows the Forever build it reflects, so record that build next to each value.

## Open conflicts

None. Lone Wolf (15% vs 20%) was resolved: `user` and `fc-site` (build 1.60.1.71427) say 15%, while `fh-wiki`, `gamerguides` and `wowgg` say 20% from older patches.

## Talent data (M7)

- `data/hunter/talents.json`: 50 Hunter talents (positions, max rank, rank texts, prerequisites) from the foreverchanges.pro `/talents/hunter` page, build 1.60.1.71427, saved by the user as a .har file and converted with `scripts/import_talents.py`. The site marks all 50 as read from the game client (`client_data`), so they are `sourced`, not yet `verified` in game. The .har itself is not committed.
- Each talent's `icon` is the game icon file name from the same page; the web app loads the image from Blizzard's icon server (`render.worldofwarcraft.com`), so no images are committed.
- Talent ids are shortened (`calc-hunter-marksmanship-lone-wolf` becomes `lone_wolf`) and `requires` names the prerequisite's id.
- `effects` are written by hand from the rank texts (amount per rank, or per rank as a list when not linear, like Improved Stings 6/13/20%); a test checks every rank against its tooltip. Scope assumptions (which attacks Mortal Shots and Ranged Weapon Specialization cover, Improved Tracking on a boss) are `placeholder`. Lone Wolf is `verified` (in-game tooltip).
- Build rules: first talent point at level 10, one per level, 51 at 60 (`verified`, user, 15 Dec 2026); 5 points per tier and prerequisites at full rank are Classic rules (`placeholder`).
