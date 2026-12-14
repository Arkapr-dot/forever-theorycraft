# Sources

Every `sourced` value in the data files names one of these. Facts and numbers are taken, prose is not copied. A community source is not a game check: `sourced` values stay open until verified in game or in a combat log.

| Id | Source | Revision / date | Covers |
| --- | --- | --- | --- |
| `fh-wiki` | [Forever Hunter wiki](https://github.com/classic-hunter/forever-hunter/wiki) (community, includes a [testing methodology](https://github.com/classic-hunter/forever-hunter/wiki/Hunter-Testing-Methodology)) | wiki commit `ca7c415`, 8 Nov 2026, read 14 Dec 2026 | Stats, attack table, damage formulas, shot timing, ability changes, patch notes |
| `gamerguides` | [Gamer Guides: WoW Forever hunter talents](https://gamer-guides.com/warcraft-forever/hunter-talents-changes/) | read 14 Dec 2026 | Aimed Shot mana cost, Lone Wolf (20%) |
| `wowgg` | [wow.gg: Forever Marksmanship overview](https://wow.gg/guides/hunter-marksmanship-forever-overview) | read 14 Dec 2026 | Lone Wolf (20%) |
| `user` | Tooltip read by the project owner in game | 14 Dec 2026 | Lone Wolf (15%) |

## Open conflicts

- **Lone Wolf:** `user` reports 15%, while `fh-wiki`, `gamerguides` and `wowgg` say 20%. The data file keeps 15% marked `conflict` until the tooltip is re-checked (it may have changed in a patch).
