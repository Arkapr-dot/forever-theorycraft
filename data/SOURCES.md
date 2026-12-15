# Sources

Every `sourced` value in the data files names one of these. Facts and numbers are taken, prose is not copied. A community source is not a game check: `sourced` values stay open until verified in game or in a combat log.

| Id | Source | Revision / date | Covers |
| --- | --- | --- | --- |
| `fh-wiki` | [Forever Hunter wiki](https://github.com/classic-hunter/forever-hunter/wiki) (community, includes a [testing methodology](https://github.com/classic-hunter/forever-hunter/wiki/Hunter-Testing-Methodology)) | wiki commit `ca7c415`, 8 Nov 2026, read 14 Dec 2026 | Stats, attack table, damage formulas, shot timing, ability changes, patch notes |
| `gamerguides` | [Gamer Guides: WoW Forever hunter talents](https://gamer-guides.com/warcraft-forever/hunter-talents-changes/) | read 14 Dec 2026 | Aimed Shot mana cost, Lone Wolf (20%) |
| `wowgg` | [wow.gg: Forever Marksmanship overview](https://wow.gg/guides/hunter-marksmanship-forever-overview) | read 14 Dec 2026 | Lone Wolf (20%) |
| `fc-site` | [ForeverChanges](https://foreverchanges.pro/): patch notes, talents, builds, spells, items, sets, raids, BiS for the current Forever build | build `1.60.1.71427`, Dec 14 2026 hotfix, read 14 Dec 2026 | Current talent tooltips (best source for patch-fresh values); item, raid and BiS data for M7 to M9 |
| `user` | Tooltip read by the project owner in game | 14 Dec 2026 | Lone Wolf (15%) |

## Using ForeverChanges

Its `robots.txt` allows the public pages but disallows `/api/`, `/search` and `/spell/`. Read only the allowed pages, at a low rate, and keep a copy of what a result depends on in this repository's data files instead of calling the site from the app. The site shows the Forever build it reflects, so record that build next to each value.

## Open conflicts

None. Lone Wolf (15% vs 20%) was resolved: `user` and `fc-site` (build 1.60.1.71427) say 15%, while `fh-wiki`, `gamerguides` and `wowgg` say 20% from older patches.

## Talent data (M7)

- `data/hunter/talents.json`: 50 Hunter talents (positions, max rank, rank texts, prerequisites) from the foreverchanges.pro `/talents/hunter` page, build 1.60.1.71427, saved by the user as a .har file and converted with `scripts/import_talents.py`. The site marks all 50 as read from the game client (`client_data`), so they are `sourced`, not yet `verified` in game. The .har itself is not committed.
