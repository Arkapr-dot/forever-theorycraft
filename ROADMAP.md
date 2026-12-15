# Roadmap

Goal: a Forever theorycrafting tool that simulates DPS, lets you pick talents, items and a raid boss, and has an AI that builds characters for a goal. The engine runs in the browser and the CLI. Earlier evidence-first roadmap: Git history, `ca060c0`.

Working rules are in [AGENTS.md](AGENTS.md). Each milestone ends with something you can use.

## Done

- **M0 Reset** · small repo, one CI workflow.
- **M1 Hunter stats** · attack power, crit, miss, Auto Shot speed. Attack table follows the Forever hunter wiki (weapon skill, hit and crit suppression).
- **M2, M3 Simulation** · seeded fights, Auto Shot, rotation priority list, shared cooldowns, Aimed Shot and Multi-Shot normalized attack power, Serpent Sting that crits and follows attack power, mana, GCD, armor, Lone Wolf. Auto Shot fires during casts, as in Forever.
- **M4 Web app** · the engine in the browser, a saved character, a public demo on GitHub Pages. Redesigned in December 2026 with dark and day themes.
- **M5 Stat weights** · DPS per stat point with 95% intervals and CSV.

## Next

### M6 · Accuracy, ongoing
Close gaps by research: the remaining placeholders (mana costs, Multi-Shot cast time and bonus damage, Hunter's Mark, attack power per level), starting with the current ForeverChanges pages. Then the combat-log import: turn real logs into a dataset and compare it with the simulation. **Done:** gap list shrinks; one real fight compared with the sim.

### M7 · Talent tree
The hunter talent trees (including the milestone talents such as Sniper Shot at 31 points and Lone Wolf) as data, a clickable tree in the app, and talent effects as modifiers in the simulation. Lone Wolf becomes a talent, not a fixed bonus. **Done:** change a talent and see DPS change.
- **M7a (done):** Hunter tree in the app (click adds, right-click removes), build rules (first point at level 10, 51 at 60, 5 points per tier, prerequisites), 14 talents with simulated effects, a 51-point Lone Wolf build as the default.
- **M7b:** talents that need new mechanics. Done: spirit mana regeneration, the five-second rule, Rapid Recuperation, Resourcefulness, Bestial Discipline, Sniper Shot (ranks by level). Open: Aspect of the Hawk (Deadly Aspects), pets and hawks (Beast Mastery).

### M8 · Items
An item database for the Forever build and an item picker: slots, stats, weapon speed and damage, ammo, quivers, sets and enchants. Gear stat totals are computed from the selection, replacing the stand-in weapon a character without gear uses today. **Done:** pick a full gear set from a list and simulate it. Rules the picker enforces: two ring and two trinket slots (and two one-hand weapons when dual wielding), but a unique item can be equipped only once, so the second slot needs a different item. Each item lists its source: raid and boss, dungeon and boss, quest, or reputation faction.
- **M8a (done):** `data/items.json` from ForeverChanges (level 50+ blue and better gear, below 50 only use and proc items), an item picker per slot with enchants, and gear totals and set bonuses in the engine and CLI.
- **M8b:** simulate the common item effects: on-use trinkets ("Use: +X attack power for N sec") and chance-on-hit procs.

### M9 · Raid and boss benchmark
Selectable raid and boss with their stats (level, armor, resistances, fight length, adds, phases where they matter), so DPS and stat weights are measured against a chosen encounter and optimised for it. **Done:** pick a boss, see DPS and stat weights for that boss.
- **M9a (done):** a boss picker grouped by raid (`data/raids.json`, raids and bosses in ForeverChanges order); Onyxia as the first benchmark: Classic level and armor, the typical full-raid kill time (607 s), and what each phase allows (ranged attacks only in flight, nothing while she lands or fears) applied by the engine.
- **M9b:** the other bosses. Hyjal Summit and five Barrow Deeps bosses are selectable with kill times, an assumed mechanics model and stand-in level and armor; real level and armor are still missing. Mechanics are access windows (done): a phase or mechanic allows everything, only ranged attacks or nothing, never a damage share. Adds in reach are extra targets (counts mostly placeholders, Onyxia's whelps from the Classic script).

### M10 · More classes
- **M10a (done):** class picker in the web app; one data folder per class (`data/<class>/`); a `ClassRules` module per class for the few formulas that differ. Hunter moved over with no change in numbers.
- **M10b:** Rogue (Subtlety) through the `rogue-builder` agent: melee attack table, off hand, energy, combo points, poisons. **Done:** a level 60 Hemorrhage rogue simulated from data; Shank, Poised, Death Mark, openers and bleeds come next.
- **M10c:** the other classes, one `<class>-builder` agent each. Phase 0 (done for all seven): data, spellbook, talent tree and stats in the engine. Next: a spell model (casts, channels, damage over time, spell power, spell hit and crit) and rage, then each class simulated, Paladin Holy damage first.

### M11 · Optimizer
A deterministic search over talents, gear and rotation for a goal and constraints, against the chosen boss, with the same engine as the simulator. **Done:** "best DPS under these rules" returns a build with the reasoning trace. The rotation search also tunes each entry's “When” (targets in reach), and the goal can be total or boss DPS. First slice shipped: a Find best rotation button searches the rotation's entries, order and conditions for the current talents, gear and fight. Next: search talents and gear with it.

### M12 · Fantasy builder and AI
Describe a build in words ("a Paladin that does the highest possible Holy damage per second"). The AI turns it into a goal and constraints, the optimizer finds the build, and the AI explains the result. The AI never calculates numbers; it only requests runs and explains results. **Decided:** a fantasy build is an unusual but legal build within the character's own class trees (for example a petless hunter or a Holy-damage Paladin). **Open:** how the AI is paid for (visitor's own key, or a hosted proxy); decided when M12 starts. **Done:** type a goal, get a build with an explanation you can inspect.

### Later
Healing and tanking, saved builds shared by link, desktop wrapper.
