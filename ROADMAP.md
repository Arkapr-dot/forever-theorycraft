# Roadmap

Goal: a Forever theorycrafting tool that simulates DPS, lets you pick talents, items and a raid boss, and has an AI that builds characters for a goal. The engine runs in the browser and the CLI. Earlier evidence-first roadmap: Git history, `ca060c0`.

## Rules for every milestone

- **Done means it runs.** Each milestone ends with something you can use.
- **Research before asking.** Numbers come from public sources first (see [data/SOURCES.md](data/SOURCES.md)). Only what no trustworthy source covers, or where sources disagree, becomes a request to check in game.
- **Numbers live in data.** Status per value: `verified`, `sourced`, `conflict`, `placeholder`. Results show every non-verified value they used.
- **Lean tests.** Hand-calculated cases for formulas, one fixed-seed golden test per simulation feature, CI on every PR.

## Done

- **M0 Reset** · small repo, one CI workflow.
- **M1 Hunter stats** · attack power, crit, miss, Auto Shot speed. Attack table follows the Forever hunter wiki (weapon skill, hit and crit suppression).
- **M2, M3 Simulation** · seeded fights, Auto Shot, rotation priority list, shared cooldowns, Aimed Shot and Multi-Shot normalized attack power, Serpent Sting that crits and follows attack power, mana, GCD, armor, Lone Wolf. Auto Shot fires during casts, as in Forever.
- **M4 Web app** · live results, presets, saved character, public demo on GitHub Pages.
- **M5 Stat weights** · DPS per stat point with 95% intervals and CSV.

## Next

### M6 · Accuracy, ongoing
Close gaps by research: the remaining placeholders (mana costs, Multi-Shot bonus damage, Hunter's Mark, attack power per level), starting with the current ForeverChanges pages. Then the combat-log import: turn real logs into a dataset and compare it with the simulation. **Done:** gap list shrinks; one real fight compared with the sim.

### M7 · Talent tree
The hunter talent trees (including the milestone talents such as Sniper Shot at 31 points and Lone Wolf) as data, a clickable tree in the app, and talent effects as modifiers in the simulation. Lone Wolf becomes a talent, not a fixed bonus. **Source:** ForeverChanges talents pages (allowed in this session). **Done:** change a talent and see DPS change.
- **M7a (done):** Hunter tree in the app (click adds, right-click removes), build rules (first point at level 10, 51 at 60, 5 points per tier, prerequisites), 14 talents with simulated effects, a 51-point Lone Wolf build as the default.
- **M7b:** talents that need new mechanics. Done: spirit mana regeneration, the five-second rule, Rapid Recuperation, Resourcefulness, Bestial Discipline. Open: Sniper Shot (cost and cooldown unknown), Aspect of the Hawk (Deadly Aspects), pets and hawks (Beast Mastery).

### M8 · Items
An item database for the Forever build and an item picker: slots, stats, weapon speed and damage, ammo, quivers, sets and enchants. Gear stat totals are computed from the selection, replacing the stand-in weapon a character without gear uses today. **Source:** ForeverChanges items, sets and BiS pages (allowed in this session). **Done:** pick a full gear set from a list and simulate it.

### M9 · Raid and boss benchmark
Selectable raid and boss with their stats (level, armor, resistances, fight length, adds, phases where they matter), so DPS and stat weights are measured against a chosen encounter and optimised for it. **Done:** pick a boss, see DPS and stat weights for that boss.
- **M9a (done):** raid then boss picker (`data/raids.json`, raids and bosses in ForeverChanges order); Onyxia as the first benchmark: Classic level and armor, the typical full-raid kill time (607 s), and a damage-uptime curve per spec family (flight, landing, fear) applied by the engine.
- **M9b:** the other bosses once their stats and typical kill times are found; mechanics only where they stop damage (invulnerability, untargetable phases).

### M10 · More classes
- **M10a (done):** class picker in the web app; one data folder per class (`data/<class>/`); a `ClassRules` module per class for the few formulas that differ. Hunter moved over with no change in numbers.
- **M10b:** Paladin Holy damage: spell power, schools, seals, auras. **Done:** a Paladin simulated from data.
- **M10c:** the other classes, one branch each, possibly one subagent per class following the Paladin pattern.

### M11 · Optimizer
A deterministic search over talents, gear and rotation for a goal and constraints, against the chosen boss, with the same engine as the simulator. **Done:** "best DPS under these rules" returns a build with the reasoning trace.

### M12 · Fantasy builder and AI
Describe a build in words ("a Paladin that does the highest possible Holy damage per second"). The AI turns it into a goal and constraints, the optimizer finds the build, and the AI explains the result. The AI never calculates numbers; it only requests runs and explains results. **Decided:** a fantasy build is an unusual but legal build within the character's own class trees (for example a petless hunter or a Holy-damage Paladin). **Open:** how the AI is paid for (visitor's own key, or a hosted proxy); decided when M12 starts. **Done:** type a goal, get a build with an explanation you can inspect.

### Later
Healing and tanking, saved builds shared by link, desktop wrapper.
