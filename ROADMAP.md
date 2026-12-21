# Roadmap

Goal: a downloadable Forever theorycrafting app that simulates DPS, lets you pick talents, items and a raid boss, and has an AI that builds characters for a goal. The same engine runs in the CLI, the browser demo and the desktop app. Earlier evidence-first roadmap: Git history, `ca060c0`.

Working rules are in [AGENTS.md](AGENTS.md). Each milestone ends with something you can use.

## Done

- **M0 Reset** · small repo, one CI workflow.
- **M1 Hunter stats** · attack power, crit, miss, Auto Shot speed. Attack table follows the Forever hunter wiki (weapon skill, hit and crit suppression).
- **M2, M3 Simulation** · seeded fights, Auto Shot, rotation priority list, shared cooldowns, Aimed Shot and Multi-Shot normalized attack power, Serpent Sting that crits and follows attack power, mana, GCD, armor, Lone Wolf. Auto Shot fires during casts, as in Forever.
- **M4 Web app** · the engine in the browser, several saved characters, a public demo on GitHub Pages. Redesigned in December 2026 with dark and day themes.
- **M5 Stat weights** · DPS per stat point with 95% intervals and CSV.

## Next

### Order from December 2026
Each step is one branch and one pull request.
1. **Bug fixes:** the simulation gaps found in the December audit, each a [`bug` issue](https://github.com/Arkapr-dot/forever-theorycraft/issues?q=is%3Aissue+label%3Abug); results list the gaps a build touches.
2. **Characters page:** several saved characters in the web app (M4). **Done.**
3. **Game data as a relational database:** one table per kind (items, sets, enchants, abilities, talents, buffs, bosses) with keys, statuses and sources, kept as text in git and built into SQLite. **Done:** 46 tables with foreign keys and checks; the JSON the engine and the web read is generated from them.
4. **Engine split:** the simulation in modules by concern and class, with no change in numbers. **Done:** `sim/` in seven modules; every example's output is byte-identical.
5. **Rogue completeness:** item effects (M8b), Mutilate, Vanish, Expose Armor, adds as targets, consumables and world buffs. Consumables: Elemental Sharpening Stone and Thistle Tea done, Goblin Sapper Charge left out by the owner's decision; world buffs fall off in raid instances in Forever, so they are left out.
6. **Desktop app:** the web screens with the native engine and build files, released for Windows, macOS and Linux. **Started:** `src-tauri` hosts the web build and runs the native engine; unsigned draft-release workflow (`release.yml`, runs on a `v*` tag, never run yet) builds the three bundles. Open: code signing and macOS notarization, an updater and its channel, saved characters in an app data folder (they stay in the webview storage).
7. **Calibration from combat logs** (M6): a parser reads a raw combat log once and stores no raw log, names or IDs. Each group (log, pull, the player's number within that log, ability, hand, outcome) keeps its count, mean and M2, min, max and a fixed-bin histogram, so the spread is kept and logs still add up. Partial resists are read from each hit's resisted amount, as a histogram per magic school. Gear differences are taken out: each pull's `COMBATANT_INFO` gives every player's gear and talents, from which the engine predicts that player's rates and damage, and only the difference from the prediction is pooled; gear-independent ratios (crit multiplier, glancing, resists) need no gear. Hits under temporary buffs (trinkets, procs) are grouped by the buffs up. Each rate gets a 95% interval, and a value changes only after review. Real play is not optimal, so logs only measure the game's numbers and never train a rotation.

### M6 · Accuracy, ongoing
Close gaps by research: the remaining placeholders (mana costs, Multi-Shot cast time and bonus damage, Hunter's Mark, attack power per level), starting with the current ForeverChanges pages. Then the combat-log import: summed counts without names (step 7), compared with the simulation. **Done:** gap list shrinks; one real fight compared with the sim.

### M7 · Talent tree
The hunter talent trees (including the milestone talents such as Sniper Shot at 31 points and Lone Wolf) as data, a clickable tree in the app, and talent effects as modifiers in the simulation. Lone Wolf becomes a talent, not a fixed bonus. **Done:** change a talent and see DPS change.
- **M7a (done):** Hunter tree in the app (click adds, right-click removes), build rules (first point at level 10, 51 at 60, 5 points per tier, prerequisites), 14 talents with simulated effects, a 51-point Lone Wolf build as the default.
- **M7b:** talents that need new mechanics. Done: spirit mana regeneration, the five-second rule, Rapid Recuperation, Resourcefulness, Bestial Discipline, Sniper Shot (ranks by level). Open: Aspect of the Hawk (Deadly Aspects), pets and hawks (Beast Mastery).

### M8 · Items
An item database for the Forever build and an item picker: slots, stats, weapon speed and damage, ammo, quivers, sets and enchants. Gear stat totals are computed from the selection, replacing the stand-in weapon a character without gear uses today. **Done:** pick a full gear set from a list and simulate it. Rules the picker enforces: two ring and two trinket slots (and two one-hand weapons when dual wielding), but a unique item can be equipped only once, so the second slot needs a different item. Each item lists its source: raid and boss, dungeon and boss, quest, or reputation faction.
- **M8a (done):** `data/items.json` from ForeverChanges (level 50+ blue and better gear, below 50 only use and proc items), an item picker per slot with enchants, and gear totals and set bonuses in the engine and CLI.
- **M8b:** simulate the common item effects. **Done:** chance-on-hit damage, damage over time, extra attacks and buffs, on-use trinkets used on cooldown, gear haste, and attack power against the boss's creature type. Left: weapon enchants other than Crusader and Fiery Weapon, ranged-weapon procs, and set bonuses that change ability costs.
- **M8c (done):** Mutilate, Vanish with Preparation, and Expose Armor with Improved Expose Armor (does not stack with Sunder Armor).

### M9 · Raid and boss benchmark
Selectable raid and boss with their stats (level, armor, resistances, fight length, adds, phases where they matter), so DPS and stat weights are measured against a chosen encounter and optimised for it. **Done:** pick a boss, see DPS and stat weights for that boss.
- **M9a (done):** a boss picker grouped by raid (`data/raids.json`, raids and bosses in ForeverChanges order); Onyxia as the first benchmark: Classic level and armor, the typical full-raid kill time (607 s), and what each phase allows (ranged attacks only in flight, nothing while she lands or fears) applied by the engine.
- **M9b:** the other bosses. Hyjal Summit and five Barrow Deeps bosses are selectable with kill times, an assumed mechanics model; a combat log (16 Dec 2026) verified level, armor, health and some add windows of the nine Hyjal bosses killed in it, the rest is still stand-ins. Mechanics are access windows (done): a phase or mechanic allows everything, only ranged attacks or nothing, never a damage share. Adds in reach are extra targets (counts mostly placeholders, Onyxia's whelps from the Classic script). Before simulating, the player picks a role on fights with adds: boss first, adds first (the add with its own level and armor is the target) or ignore adds; a buff window gives the raid haste and mana regeneration (Nythus).

### M10 · More classes
- **M10a (done):** class picker in the web app; one data folder per class (`data/<class>/`); a `ClassRules` module per class for the few formulas that differ. Hunter moved over with no change in numbers.
- **M10b:** Rogue (Subtlety) through the `rogue-builder` agent: melee attack table, off hand, energy, combo points, poisons. **Done:** a level 60 Hemorrhage rogue simulated from data; Shank, Poised, Death Mark, openers and bleeds come next.
- **M10c:** the other classes, one `<class>-builder` agent each. Phase 0 (done for all seven): data, spellbook, talent tree and stats in the engine. Done: the spell model (casts, channels, damage over time, spell power, spell hit and crit) and rage, and all nine classes simulated with their DPS talents (the Retribution paladin first: Seals, Judgement, Holy Strike, Holy damage as a spell). Open: values still `placeholder` or `conflict` in the tables, found by research and combat logs (M6).

### M11 · Optimizer
A deterministic search over the rotation for the chosen talents, gear and boss, with the same engine as the simulator. Shipped: a Find best rotation button searches the rotation's entries, order and conditions (targets in reach), and the EP calculator and the search measure the same goal (all targets or the boss alone). Gear upgrade and talent searches are dropped for now: stat weights cover gear.

### M12 · Fantasy builder and AI
Describe a build in words ("a Paladin that does the highest possible Holy damage per second"). The AI turns it into a goal and constraints, the optimizer finds the build, and the AI explains the result. The AI never calculates numbers; it only requests runs and explains results. **Decided:** a fantasy build is an unusual but legal build within the character's own class trees (for example a petless hunter or a Holy-damage Paladin). **Open:** how the AI is paid for (visitor's own key, or a hosted proxy); decided when M12 starts. **Done:** type a goal, get a build with an explanation you can inspect.

#### Fantasy goal optimizer, phases A to E
- **A (done):** a goal as data (`Goal`: the damage of some schools and kinds, plus a class and excluded kinds; presets in `data/goals.json`) and `forever-sim goal <character.json> --preset <id>`. It alternates a talent hill-climb (move one point, same fights for every candidate, legality from the engine's talent check, plus a rebuild around each tree) with the rotation search counting the same objective, and prints the build, the objective and DPS before and after, damage by school, and the non-verified values it depends on. Gear is given. Limits: one-point moves and a few rebuilt starts, no mana or survival constraint, no Holy Nova (not modelled).
- **B (done):** ideas for theorycrafting meme and fantasy builds, not the meta build. A player states an idea and the search maximises total DPS inside it; `data/ideas.json` holds presets (`holy_priest`, `holy_purist`, `no_pet_hunter`, `fire_only_mage`, `no_poison_rogue`, `bleed_rogue`, `melee_only_shaman`) and `forever-sim goal <character.json> --idea <id>` runs one. Identity rules (`main_tree`, `dominant_school`, `min_points_in_tree`, `focus`) say what the build is and leave other spells allowed; hard rules (`forbid`, `require`, `only_schools`, `max_points_in_tree`, gear slots, item types, `max_item_quality`) are kept to the letter. A build that breaks a rule scores far below one that keeps it, and the result lists every rule with whether it holds. The same search without the rules (same class, gear, seed, iterations) gives the cost of the idea in DPS and percent, and dropping each rule alone (up to 8 rules) gives what each costs. A looser set of rules never reports less than a stricter one found. Limits: the search is heuristic, so a cost is an estimate.
- **C (done):** `--gear` (a checkbox in the app) also chooses items and enchants from the whole item database among what the class can use and the rules allow: slot by slot, then item sets and one-hander plus off-hand pairs, alternating with the talent and rotation search. Limits: every item in the database counts as obtainable, and effects the engine does not simulate count for nothing.
- **D (done):** an Ideas tab in the web and desktop apps: presets per class or your own main tree and main damage school, the build with and without the idea, what the idea costs (and each rule, on request), and Use this build. Open: the other rules (forbidden abilities, item quality) in the app's own-idea form.
- **E:** free text: the AI turns words into a `Goal` with rules, the search runs it, and the AI explains the result; it never calculates numbers.

### Later
Healing and tanking, saved builds shared by link. Machine learning that learns from the engine: a fast DPS estimate to shortlist changes, and rotations learned by play, turned back into a readable priority list that the engine confirms.
