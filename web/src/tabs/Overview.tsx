// Damage by ability, the opening sequence and the mana warning.
import { AlertTriangle, ChevronRight } from "lucide-react";
import { isBuff, type BuffValues, type ClassData, type GearSummary, type Goal, type SimResult } from "../engine";
import { clock, GameIcon, iconOf, label, Meter } from "../ui";

/** The first `n` ability uses of the first fight: cast starts, and instant uses that are not ticks. */
function opening(data: ClassData, sim: SimResult, n = 8) {
  const out: { time: number; source: string }[] = [];
  for (const e of sim.log) {
    if (e.source === data.auto_attack.name || e.event === "tick") continue;
    const castTime = Number(data.abilities[e.source]?.value.cast_time ?? 0);
    const use = castTime > 0 ? e.event === "cast start" : !out.some((o) => o.source === e.source && Math.abs(o.time - e.time) < 1e-6);
    if (use) out.push({ time: e.time, source: e.source });
    if (out.length >= n) break;
  }
  return out;
}

/** What a rotation ability spends, in words: "global cooldown, energy and combo points" or "global cooldown and mana". */
function spends(data: ClassData) {
  const v = Object.values(data.abilities).map((a) => a.value);
  const parts = [
    "global cooldown",
    v.some((x) => x.energy_cost !== undefined) && "energy",
    v.some((x) => x.mana_cost !== undefined) && "mana",
    v.some((x) => x.finisher) && "combo points",
  ].filter(Boolean) as string[];
  return parts.length > 1 ? `${parts.slice(0, -1).join(", ")} and ${parts[parts.length - 1]}` : parts[0];
}

export function Overview({ data, sim, goal, seconds, gear, buffs, manaOut, openRotation }: { data: ClassData; sim?: SimResult; goal?: Goal; /** What the DPS figures divide by (whole fight or active time). */ seconds: number; gear?: GearSummary; buffs?: BuffValues; manaOut?: number; openRotation: () => void }) {
  if (!sim) return <p className="muted pad">No results yet. Set up the character (level, race, talents, rotation, target), then press Simulate.</p>;
  const casts = sim.sources.slice(1).reduce((s, x) => s + x.casts, 0);
  // Ignoring adds, damage to adds does not count.
  const counted = (s: SimResult["sources"][number]) => (goal === "boss" ? s.damage : s.damage + s.add_damage);
  const total = (goal === "boss" ? sim.dps_mean : sim.total_dps_mean) * sim.duration_seconds / seconds;
  // A buff's value is a fight-DPS difference; over active time it scales like the rest.
  // Active time with the boss alone counted leaves out the add phases, so add damage keeps the whole fight.
  const addSeconds = goal === "boss" ? sim.duration_seconds : seconds;
  const buffValue = (name: string) => (buffs?.[name] === undefined ? undefined : buffs[name] * sim.duration_seconds / seconds);
  const shareOf = (s: SimResult["sources"][number]) => (total > 0 ? (100 * counted(s)) / seconds / total : 0);
  const top = Math.max(...sim.sources.map(shareOf), 1);
  const open = opening(data, sim);
  const uses = spends(data);
  // Most damage first; a buff ranks by the DPS lost without it, and waits at the end until that is known.
  const isBuffRow = (s: SimResult["sources"][number]) => isBuff(sim, s.name) && s.damage === 0 && s.casts > 0;
  const rank = (s: SimResult["sources"][number]) => isBuffRow(s) ? buffValue(s.name) ?? -Infinity : counted(s) / seconds;
  const rows = [...sim.sources].sort((a, b) => rank(b) - rank(a));
  const worse = sim.sources.filter((s) => isBuff(sim, s.name) && s.damage === 0 && s.casts > 0 && (buffs?.[s.name] ?? 0) < -0.05);
  return (
    <div className="overview">
      <div className="sectionhead spread">
        <h2>Damage by ability</h2>
        <small title="Rotation abilities used per fight, average of all fights">{casts.toFixed(0)} casts</small>
      </div>
      <div className="damage abil legend" aria-hidden>
        <span>Ability</span><span className="meterslot" /><span>DPS</span><span>Share</span><span>Casts</span>
      </div>
      {rows.map((s, i) => {
        const buff = isBuffRow(s);
        const value = buffValue(s.name);
        const share = value === undefined ? 0 : (100 * value) / total;
        return buff ? (
          <div className="damage abil buff" key={s.name}
            title={`${label(s.name)} deals no damage itself. Its value is the DPS lost when it is taken out of the rotation, in the same fights: it raises the damage of other abilities, and without it its ${uses} go to them instead.`}>
            <span className="row"><GameIcon icon={iconOf(data, s.name)} name={label(s.name)} size={32} /><b>{label(s.name)}</b><span className="tag">buff</span></span>
            <Meter value={Math.max(0, share)} max={top} color={`var(--bar${i % 4})`} />
            <span className="num strong">{value === undefined ? "…" : `${value >= 0 ? "+" : "−"}${Math.abs(value).toFixed(1)}`}</span>
            <span className="num">{value === undefined ? "" : `${value >= 0 ? "+" : "−"}${Math.abs(share).toFixed(1)}%`}</span>
            <span className="num">{s.casts.toFixed(0)}</span>
          </div>
        ) : (
          <div className="damage abil" key={s.name} title={`${s.crits.toFixed(1)} crits · ${s.misses.toFixed(1)} misses${s.ticks ? ` · ${s.ticks.toFixed(1)} ticks` : ""} per fight${s.add_damage > 0 ? ` · ${(s.add_damage / addSeconds).toFixed(1)} DPS on adds` : ""}`}>
            <span className="row"><GameIcon icon={iconOf(data, s.name)} name={label(s.name)} size={32} /><b>{label(s.name)}</b></span>
            <Meter value={shareOf(s)} max={top} color={`var(--bar${i % 4})`} />
            <span className="num strong">{(counted(s) / seconds).toFixed(1)}</span>
            <span className="num">{shareOf(s).toFixed(1)}%</span>
            <span className="num">{s.casts.toFixed(0)}</span>
          </div>
        );
      })}
      {sim.sources.some((s) => isBuff(sim, s.name) && s.damage === 0 && s.casts > 0) && (
        <p className="muted small buffnote">{`Buffs show the DPS lost without them (same fights, ability taken out of the rotation). Their share is not part of the 100%: that damage is already in the other rows. A negative value means the fights went better without it: its ${uses} did more on other abilities.`}</p>
      )}

      {sim.buffs?.length > 0 && (
        <div className="uptimes">
          <div className="sectionhead spread"><h3>Buff uptime</h3><small>Share of the time the boss can be hit that each buff is up, average of all fights</small></div>
          {sim.buffs.map((b, i) => (
            <div className="uptime" key={b.name}>
              <span className="row"><GameIcon icon={iconOf(data, b.name)} name={label(b.name)} size={26} /><b>{label(b.name)}</b></span>
              <Meter value={b.uptime_percent} max={100} color={`var(--bar${i % 4})`} />
              <span className="num strong">{b.uptime_percent.toFixed(1)}%</span>
            </div>
          ))}
        </div>
      )}

      {open.length > 0 && (
        <div className="opening">
          <div><b>Opening sequence</b><small>First fight, in priority order</small></div>
          <ol className="opener">
            {open.map((o, i) => (
              <li key={i} title={`${clock(o.time)}.${String(Math.round((o.time % 1) * 10))} ${label(o.source)}`}>
                <GameIcon icon={iconOf(data, o.source)} name={label(o.source)} size={34} />
                <small>{o.time.toFixed(1)} s</small>
              </li>
            ))}
          </ol>
        </div>
      )}

      <p className="muted small raidbuffs">
        {sim.raid_buffs?.applied.length ? `Raid buffs, debuffs and consumables: ${sim.raid_buffs.applied.join(", ")}.` : "No raid buffs, debuffs or consumables (Fight tab)."}
        {sim.raid_buffs?.not_simulated.length ? ` Not simulated yet: ${sim.raid_buffs.not_simulated.map((e) => e.split(":")[0]).join(", ")}.` : ""}
      </p>

      <Unsimulated items={[...(sim.talents_not_simulated ?? []), ...(gear?.not_simulated ?? []), ...(sim.raid_buffs?.not_simulated ?? [])]} />

      {worse.map((s) => (
        <button type="button" className="warnline" key={s.name} onClick={openRotation}>
          <span className="row"><AlertTriangle size={17} aria-hidden /> Taking {label(s.name)} out of the rotation raised DPS by {Math.abs(buffs![s.name]).toFixed(1)} in these fights. Consider removing it.</span>
          <ChevronRight size={17} aria-hidden />
        </button>
      ))}

      {manaOut !== undefined && (
        <button type="button" className="warnline" onClick={openRotation}>
          <span className="row"><AlertTriangle size={17} aria-hidden /> Mana limits casts from {clock(manaOut)}. Review the rotation.</span>
          <ChevronRight size={17} aria-hidden />
        </button>
      )}
    </div>
  );
}

/** Everything in this build the simulator leaves out: talents, gear, set and enchant effects, buffs. */
function Unsimulated({ items }: { items: string[] }) {
  if (!items.length) return null;
  return (
    <details className="small unsimulated">
      <summary><AlertTriangle size={15} aria-hidden /> {items.length} {items.length === 1 ? "part" : "parts"} of this build {items.length === 1 ? "is" : "are"} not simulated yet, so real DPS may differ</summary>
      <ul>{items.map((x) => <li key={x}>{x}</li>)}</ul>
      <p className="muted">Each is tracked as a <a href="https://github.com/Arkapr-dot/forever-theorycraft/issues?q=is%3Aissue+is%3Aopen+label%3Abug" target="_blank" rel="noreferrer">known gap</a>.</p>
    </details>
  );
}
