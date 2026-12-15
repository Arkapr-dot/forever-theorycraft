# Onyxia | Relative boss DPS by health band

**Forever Theorycraft • WoW Forever • Model 1.0 • Class data edition • 15 December 2026**

## Purpose

Compare a player's effective boss DPS in each 10 percentage points of Onyxia's health with their own reference DPS. A Rogue throwing continuously for 10% of normal output scores 10% in that interval. Both inactivity and weak attacks reduce this score. It does not measure time spent pressing buttons.

**Evidence status.** The 47 archived summaries support kill timing and all-target damage summaries. The class curves are editable scenarios. No spell-by-target data was available to fit the 20 specializations. Keep scenario results and measured results separate.

## Class and specialization data

**Nine classes, 20 DPS specializations, four shared starting profiles.** Each row has an independent configuration key. Two specs using the same parameters will have identical curves. Differences between those specs require measured damage by band or a rotation simulation.

### A. Model inputs and whole-fight output

The table uses the **600-second standard** with 159 s on the ground, 247 s in flight and 194 s after landing. Air output is retained damage, including fallback attacks. P3 loss is the fraction lost to fear and repositioning after the landing delay. The final column is the time-weighted output relative to the same player's DPS during 90–70% HP. All percentages here are **scenario values**.

| Class | Specialization | Profile | Air output | P3 loss | Fight DPS |
|---|---|---:|---:|---:|---:|
| Druid | Balance | caster | 80% | 8% | 89.09% |
| Druid | Feral | melee | 10% | 11% | 59.34% |
| Hunter | Beast Mastery | shots | 86% | 8% | 91.56% |
| Hunter | Marksmanship | shots | 86% | 8% | 91.56% |
| Hunter | Survival | shots | 86% | 8% | 91.56% |
| Mage | Arcane | caster | 80% | 8% | 89.09% |
| Mage | Fire | caster | 80% | 8% | 89.09% |
| Mage | Frost | caster | 80% | 8% | 89.09% |
| Paladin | Retribution | melee | 10% | 11% | 59.34% |
| Priest | Shadow | mobile | 85% | 8% | 91.15% |
| Rogue | Assassination | melee | 10% | 11% | 59.34% |
| Rogue | Combat | melee | 10% | 11% | 59.34% |
| Rogue | Subtlety | melee | 10% | 11% | 59.34% |
| Shaman | Elemental | caster | 80% | 8% | 89.09% |
| Shaman | Enhancement | melee | 10% | 11% | 59.34% |
| Warlock | Affliction | mobile | 85% | 8% | 91.15% |
| Warlock | Demonology | caster | 80% | 8% | 89.09% |
| Warlock | Destruction | caster | 80% | 8% | 89.09% |
| Warrior | Arms | melee | 10% | 11% | 59.34% |
| Warrior | Fury | melee | 10% | 11% | 59.34% |

All specs start with a 10 s pull delay, +50% burst for 30 s once, no execute bonus and a 6 s landing delay. For example, the fixed 10% melee air output is a test assumption. A measured Rogue profile should credit actual throwing damage, poisons, bleeds and any other damage to Onyxia.

### B. Damage by remaining boss health

Each number is a percentage of the player's reference DPS. Read left to right from pull to kill. A value of 10 means one tenth of reference DPS. The 70–60 band includes takeoff at 65%. The 40–30 band includes the delay after landing. The engine retains full precision.

| Class | Specialization | 100–90 | 90–80 | 80–70 | 70–60 | 60–50 | 50–40 | 40–30 | 30–20 | 20–10 | 10–0 |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Druid | Balance | 111.01 | 100.00 | 100.00 | 86.30 | 80.00 | 80.00 | 80.62 | 92.00 | 92.00 | 92.00 |
| Druid | Feral | 111.01 | 100.00 | 100.00 | 38.35 | 10.00 | 10.00 | 77.99 | 89.00 | 89.00 | 89.00 |
| Hunter | Beast Mastery | 111.01 | 100.00 | 100.00 | 90.41 | 86.00 | 86.00 | 80.62 | 92.00 | 92.00 | 92.00 |
| Hunter | Marksmanship | 111.01 | 100.00 | 100.00 | 90.41 | 86.00 | 86.00 | 80.62 | 92.00 | 92.00 | 92.00 |
| Hunter | Survival | 111.01 | 100.00 | 100.00 | 90.41 | 86.00 | 86.00 | 80.62 | 92.00 | 92.00 | 92.00 |
| Mage | Arcane | 111.01 | 100.00 | 100.00 | 86.30 | 80.00 | 80.00 | 80.62 | 92.00 | 92.00 | 92.00 |
| Mage | Fire | 111.01 | 100.00 | 100.00 | 86.30 | 80.00 | 80.00 | 80.62 | 92.00 | 92.00 | 92.00 |
| Mage | Frost | 111.01 | 100.00 | 100.00 | 86.30 | 80.00 | 80.00 | 80.62 | 92.00 | 92.00 | 92.00 |
| Paladin | Retribution | 111.01 | 100.00 | 100.00 | 38.35 | 10.00 | 10.00 | 77.99 | 89.00 | 89.00 | 89.00 |
| Priest | Shadow | 111.01 | 100.00 | 100.00 | 89.72 | 85.00 | 85.00 | 80.62 | 92.00 | 92.00 | 92.00 |
| Rogue | Assassination | 111.01 | 100.00 | 100.00 | 38.35 | 10.00 | 10.00 | 77.99 | 89.00 | 89.00 | 89.00 |
| Rogue | Combat | 111.01 | 100.00 | 100.00 | 38.35 | 10.00 | 10.00 | 77.99 | 89.00 | 89.00 | 89.00 |
| Rogue | Subtlety | 111.01 | 100.00 | 100.00 | 38.35 | 10.00 | 10.00 | 77.99 | 89.00 | 89.00 | 89.00 |
| Shaman | Elemental | 111.01 | 100.00 | 100.00 | 86.30 | 80.00 | 80.00 | 80.62 | 92.00 | 92.00 | 92.00 |
| Shaman | Enhancement | 111.01 | 100.00 | 100.00 | 38.35 | 10.00 | 10.00 | 77.99 | 89.00 | 89.00 | 89.00 |
| Warlock | Affliction | 111.01 | 100.00 | 100.00 | 89.72 | 85.00 | 85.00 | 80.62 | 92.00 | 92.00 | 92.00 |
| Warlock | Demonology | 111.01 | 100.00 | 100.00 | 86.30 | 80.00 | 80.00 | 80.62 | 92.00 | 92.00 | 92.00 |
| Warlock | Destruction | 111.01 | 100.00 | 100.00 | 86.30 | 80.00 | 80.00 | 80.62 | 92.00 | 92.00 | 92.00 |
| Warrior | Arms | 111.01 | 100.00 | 100.00 | 38.35 | 10.00 | 10.00 | 77.99 | 89.00 | 89.00 | 89.00 |
| Warrior | Fury | 111.01 | 100.00 | 100.00 | 38.35 | 10.00 | 10.00 | 77.99 | 89.00 | 89.00 | 89.00 |

### C. Observed class data from the 29 qualifying kills

Applying the 720 s cutoff to 47 summaries leaves 897 damage-table entries. Of these, 809 map to the 20 modeled specializations. The remaining 80 Protection and 8 Guardian entries are excluded. Feral entries can include bear play. A player appearing in three kills contributes three rows.

**Raid share** gives the median percentage of the raid's displayed all-target DPS contributed by one player of that spec. For each kill, divide each player's displayed DPS by the sum of all damage-table DPS values. Take the median by spec inside that kill and then the median across contributing kills. Gear, raid composition, add assignments and deaths all affect this statistic. It cannot determine boss uptime, burst strength or the airborne coefficient. Arms and Destruction have only two entries each.

| Class | Specialization | Player entries | Kills with spec | Raid share per player |
|---|---|---:|---:|---:|
| Druid | Balance | 27 | 21 | 4.06% |
| Druid | Feral | 57 | 28 | 2.95% |
| Hunter | Beast Mastery | 23 | 13 | 3.54% |
| Hunter | Marksmanship | 67 | 25 | 3.69% |
| Hunter | Survival | 20 | 16 | 3.07% |
| Mage | Arcane | 57 | 26 | 3.21% |
| Mage | Fire | 9 | 8 | 3.24% |
| Mage | Frost | 35 | 19 | 2.93% |
| Paladin | Retribution | 62 | 28 | 2.96% |
| Priest | Shadow | 51 | 26 | 3.35% |
| Rogue | Assassination | 13 | 13 | 3.80% |
| Rogue | Combat | 41 | 21 | 3.49% |
| Rogue | Subtlety | 59 | 27 | 4.12% |
| Shaman | Elemental | 13 | 11 | 3.64% |
| Shaman | Enhancement | 68 | 25 | 3.33% |
| Warlock | Affliction | 85 | 29 | 3.87% |
| Warlock | Demonology | 17 | 13 | 3.71% |
| Warlock | Destruction | 2 | 2 | 3.06% |
| Warrior | Arms | 2 | 2 | 1.56% |
| Warrior | Fury | 101 | 29 | 3.17% |

Source data comes from the anonymized player rows in Onyxia-Forever.html (the user's copy; not in this repository). The file contains all 47 source links and an export option. The timing archive alone does not include player DPS.

### D. Copy-ready configuration

Save this block as **Onyxia-Classes.json** or use the companion JSON directly. The keys match the v1.0 JavaScript module exactly. Rates are fractions and times are seconds. The command below uses the 12-minute cutoff and 90–70% reference. An observed enrage or kill at the cutoff still counts as a wipe.

~~~sh
node run.mjs scenario Onyxia-Classes.json 720 sustained
~~~

~~~json
{
  "phases": [159, 247, 194],
  "profiles": {
    "Druid / Balance": {"air":0.8,"pull":10,"burst":0.5,"duration":30,"repeat":0,"execute":0,"fear":0.08,"landing":6},
    "Druid / Feral": {"air":0.1,"pull":10,"burst":0.5,"duration":30,"repeat":0,"execute":0,"fear":0.11,"landing":6},
    "Hunter / Beast Mastery": {"air":0.86,"pull":10,"burst":0.5,"duration":30,"repeat":0,"execute":0,"fear":0.08,"landing":6},
    "Hunter / Marksmanship": {"air":0.86,"pull":10,"burst":0.5,"duration":30,"repeat":0,"execute":0,"fear":0.08,"landing":6},
    "Hunter / Survival": {"air":0.86,"pull":10,"burst":0.5,"duration":30,"repeat":0,"execute":0,"fear":0.08,"landing":6},
    "Mage / Arcane": {"air":0.8,"pull":10,"burst":0.5,"duration":30,"repeat":0,"execute":0,"fear":0.08,"landing":6},
    "Mage / Fire": {"air":0.8,"pull":10,"burst":0.5,"duration":30,"repeat":0,"execute":0,"fear":0.08,"landing":6},
    "Mage / Frost": {"air":0.8,"pull":10,"burst":0.5,"duration":30,"repeat":0,"execute":0,"fear":0.08,"landing":6},
    "Paladin / Retribution": {"air":0.1,"pull":10,"burst":0.5,"duration":30,"repeat":0,"execute":0,"fear":0.11,"landing":6},
    "Priest / Shadow": {"air":0.85,"pull":10,"burst":0.5,"duration":30,"repeat":0,"execute":0,"fear":0.08,"landing":6},
    "Rogue / Assassination": {"air":0.1,"pull":10,"burst":0.5,"duration":30,"repeat":0,"execute":0,"fear":0.11,"landing":6},
    "Rogue / Combat": {"air":0.1,"pull":10,"burst":0.5,"duration":30,"repeat":0,"execute":0,"fear":0.11,"landing":6},
    "Rogue / Subtlety": {"air":0.1,"pull":10,"burst":0.5,"duration":30,"repeat":0,"execute":0,"fear":0.11,"landing":6},
    "Shaman / Elemental": {"air":0.8,"pull":10,"burst":0.5,"duration":30,"repeat":0,"execute":0,"fear":0.08,"landing":6},
    "Shaman / Enhancement": {"air":0.1,"pull":10,"burst":0.5,"duration":30,"repeat":0,"execute":0,"fear":0.11,"landing":6},
    "Warlock / Affliction": {"air":0.85,"pull":10,"burst":0.5,"duration":30,"repeat":0,"execute":0,"fear":0.08,"landing":6},
    "Warlock / Demonology": {"air":0.8,"pull":10,"burst":0.5,"duration":30,"repeat":0,"execute":0,"fear":0.08,"landing":6},
    "Warlock / Destruction": {"air":0.8,"pull":10,"burst":0.5,"duration":30,"repeat":0,"execute":0,"fear":0.08,"landing":6},
    "Warrior / Arms": {"air":0.1,"pull":10,"burst":0.5,"duration":30,"repeat":0,"execute":0,"fear":0.11,"landing":6},
    "Warrior / Fury": {"air":0.1,"pull":10,"burst":0.5,"duration":30,"repeat":0,"execute":0,"fear":0.11,"landing":6}
  }
}
~~~

## 1. Decide which pulls count

Use seconds since pull at full precision. Let $T$ be encounter duration and $E$ the applicable timer.

$$
\text{valid}=\text{killed}\ \land\ \neg\text{enrageReached}\ \land\ (0<T<E).
$$

Default $E=720$ seconds. Use $600$ when the older timer is known to apply. A known enrage event takes precedence even if it happens earlier. Exclude the entire pull from every kill and damage statistic upon failure. Never truncate a long kill at the cutoff. Missing or malformed data is an input error.

Applying the current timer uniformly to the archived 47 successful reports retains 29 kills from 25 guilds. Mean 597.38 s, median 607 s, middle half 546–643 s. The remaining 18 count as model wipes. This archive excludes actual failures, so it cannot estimate wipe probability. The timer is a model rule. Its in-game expiration effect is uncertain.

## 2. Measure one player on one valid kill

Index bands $j=0,\ldots,9$. Let $h_j=100-10j$ and let $t_j$ be the first time Onyxia crosses that health threshold, with $t_0=0$ and $t_{10}=T$. Use actual timestamps when available. Use a single actor identity for Onyxia. Remove duplicate events before aggregation.

$$
\Delta t_j=t_{j+1}-t_j,\quad
D_{ij}=\sum_{e\in B_j,\ \mathrm{owner}(e)=i,\ \mathrm{target}(e)=\mathrm{Onyxia}}d_e,\quad
P_{ij}=D_{ij}/\Delta t_j .
$$

Band $B_j=(t_j,t_{j+1}]$ includes the hit that crosses its lower threshold. Include time zero in the first band. If the event stream resolves order within a timestamp, assign crossing hits before switching bands. Reject zero-length intervals or use finer timestamps.

- Count effective damage after mitigation and excluding overkill. Include every throw, shot, wand hit, DoT, credited pet attack, proc and direct hit against Onyxia exactly once. Attribute guardians and pets to the correct owner before importing.
- Exclude damage to adds from the boss numerator. Keep time spent on adds, moving, feared or dead in the denominator. Preserve actual damage after a death, including lingering effects or damage after a resurrection.
- Keep a separate survivor cohort for mechanical performance. Never silently remove dead players from the main cohort. A zero-damage band is zero only when observation was complete. Missing events must not be filled with zeros.

Default reference is the player's time-weighted DPS over 90–70% HP. Optional opener reference uses 100–90%.

$$
R_i=\frac{D_{i1}+D_{i2}}{\Delta t_1+\Delta t_2}
\qquad\text{or}\qquad
R_i^{\mathrm{open}}=D_{i0}/\Delta t_0 .
$$

$$
Q_{ij}=100\frac{P_{ij}}{R_i},\qquad
Q_{i,\mathrm{fight}}=100\frac{\sum_jD_{ij}}{T R_i}
=\frac{\sum_j Q_{ij}\Delta t_j}{T}.
$$

Exclude and report a player with a zero reference. Flag unusually small reference damage for review. Do not cap results at 100%. A ratio of 135% means 35% more DPS than the player's reference. Multiplying all damage by a positive constant cancels exactly. Differences in gear that change rotation, proc timing or resource use may remain.

## 3. Combine players without overweighting class stacking

Within each kill $k$, take the median normalized result for each spec $s$. Then take the median of those kill medians, separately for every band and the whole fight.

$$
M_{sj}=\mathrm{median}_k\left(\mathrm{median}_{i\in(s,k)} Q_{ij}\right).
$$

Report the contributing player-kill count, contributing kill count and 25th/75th percentiles across kill medians. A missing spec contributes no vote. Never compute the whole-fight score by averaging the ten displayed medians. To report a class, pool its player rows inside each kill before taking medians, and label the spec mix. Keep Feral and Balance or Enhancement and Elemental separate for simulation.

## 4. Generate a scenario when events are unavailable

The standard simulation uses $(A,B,C)=(159,247,194)$ seconds, rescaling the filmed phase proportions to 600 s. The browser calculator and reference configuration use the original $(175,272,214)$ seconds. This is a fixed raid timeline. Changing one player's DPS does not move the phase transitions.

$$
t(h)=\begin{cases}
A(100-h)/35 & 65\le h\le100\\
A+B(65-h)/25 & 40\le h<65\\
A+B+C(40-h)/40 & 0\le h<40 .
\end{cases}
$$

Define $L=A+B$, initial delay $d$, landing delay $\ell$, retained airborne damage $a$, and P3 loss $f$. Ground delay assumes no residual output for that interval. Replace it with actual channel damage when modeling DoTs or pets.

$$
g(t)=\begin{cases}
0 & t<d\\
1 & d\le t<A\\
a & t\ge d,\ A\le t<L\\
0 & t\ge d,\ L\le t<L+\ell\\
1-f & t\ge d,\ t\ge L+\ell .
\end{cases}
$$

Let $I(t)$ equal 1 during a burst window and 0 otherwise. Windows start at $d+nP$ and last $w$ seconds. If $P=0$, use only the opener. Overlapping copies of the same buff count once. With baseline scale $S>0$, burst bonus $b$ and below-20% bonus $x$,

$$
D_{ij}^{\mathrm{sim}}=S\int_{t_j}^{t_{j+1}}
 g(t)\,[1+bI(t)]\,[1+x\,\mathbf{1}_{j\ge8}]\,dt .
$$

Integrate by time overlap. The supplied implementation uses cumulative buff seconds for exact integration. Apply the same reference and normalization equations as above. The default $S=1$ gives equivalent baseline seconds. Setting $S$ to a player's sustained ground DPS gives scenario damage units.

| Spec family | Air output $a$ | P3 loss $f$ | Initial members |
|---|---:|---:|---|
| Melee | 10% | 11% | Rogue, Arms, Fury, Retribution, Feral, Enhancement |
| Shots | 86% | 8% | Marksmanship, Beast Mastery, Survival |
| Hard casts | 80% | 8% | Arcane, Frost, Fire, Balance, Elemental, Demonology, Destruction |
| Mobile casting | 85% | 8% | Shadow, Affliction |

All default to $d=10$, $\ell=6$, $b=0.50$, $w=30$, $P=0$, $x=0$. These are demonstration parameters. Fractions in the code correspond to percentages in the UI. Each spec has an independent override. Do not multiply a simulated rotation by an observed profile if the engine already models the same cooldowns, movement and execute effects.

**Worked example.** In the 661 s reference kill, 70–60% crosses takeoff. There are 25 ground seconds and 54.4 air seconds. With 10% airborne output and no burst in that band, a Rogue retains $100(25+0.10\times54.4)/79.4=38.34\%$. A Mage at 80% air output retains 86.30%. Both are illustrative.

## 5. Interpretation and calibration

A drop in DPS alone cannot identify the cause. Align aura starts and expirations, cast and target changes, flight, fear, death and resurrection with each player's timestamps. Separate the fraction of time using a rotation from the damage rate while using it. For mutually exclusive time states $m$, the exact decomposition is $Q=100\sum_m (t_m/\Delta t)(P_m/R)$. Include residual damage in the state during which it landed. Alternatively sum damage by channel without assigning overlapping time shares.

At fixed encounter composition, use held-out guilds to compare simulated and observed medians by band and inspect the errors around takeoff, landing and execute range. Report sample sizes. The 90–70% reference may still contain buffs. Run the opener sensitivity check and use aura-free reference windows where the data supports them.

## 6. Portable implementation

Open **Onyxia-DPS-Enrage.html** offline for the original interactive model. For reproducible calculations use Node.js 20+ from the extracted folder. No packages or credentials are required.

~~~sh
node test.mjs
node run.mjs timings timings.json 720
node run.mjs scenario
node run.mjs scenario reference.json 720 sustained
node run.mjs scenario reference.json 720 opener
node run.mjs measure example.json 720 sustained
~~~

Edit **reference.json** to change the three durations in seconds or individual class parameters. Use 0.1 for 10% and 1.0 for 100%. The default **scenario** command uses the 600 s standard. The two output files named **standard-output.json** and **reference-output.json** reproduce both presets.

The input for **measure** is a JSON array with one unique id per fight. Each valid kill must contain 11 crossing times in seconds and one record per player with class, spec and ten damage totals. See **example.json**, which is synthetic. The module also accepts a player events array instead of damage. Each event needs t in seconds, amount in effective damage and boss as a boolean. The caller must resolve ownership, target identity, overkill and duplicate events first. The browser accepts band totals only. Neither reader accepts raw Warcraft Logs URLs.

~~~js
import { simulate, aggregate } from './onyxia.mjs';
const result = simulate('Rogue / Subtlety', {
  phases: [159, 247, 194], timer: 720, base: 'sustained',
  params: { air: 0.10, burst: 0.50, duration: 30, repeat: 180 }
});
if (result.status === 'valid') console.log(result.profile.ratioPct);
// aggregate(preparedFights) returns timing, exclusions and per-spec quartiles.
~~~

## Sources and scope

- [PullPlan](https://pullplan.net/onyxias-lair/onyxia.html) supplies the filmed reference timings.
- [Swing Timer](https://swingtimer.com/raids/onyxias-lair/) describes cast-marker uncertainty and the approximately 6.04 M damage-to-kill estimate. The optional constant 6,043,280 is a [world-first damage proxy](https://foreversync.app/raids/onyxias-lair/onyxia). Relative damage profiles require no assumed HP, armor or resistance.
- [Spell 1335243](https://zephras.com/forever/enUS/spell/1335243/) and [hotfix tracker](https://wowforeverraid.com/raid-nerfs) supply timer values.
- **timings.json** lists the 47 WoW Forever Progress summaries and original report links. The timing archive cannot establish class-specific damage curves. See the opening tables for the additional player data.
