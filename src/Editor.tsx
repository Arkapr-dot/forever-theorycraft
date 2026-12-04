import {
  groups,
  groupNames,
  observation,
  type Draft,
  type Observation,
  type ObservationContext,
} from "./characters";
import { ComponentInputs } from "./ComponentInputs";
import type { Stat } from "./statResults";
import { Button, Icon } from "./ui";

interface Props {
  catalog: Stat[];
  draft: Draft;
  change: (d: Draft) => void;
  busy: boolean;
}
export function Editor({ draft, change, busy, catalog }: Props) {
  const set = <K extends keyof Draft>(key: K, value: Draft[K]) =>
    change({ ...draft, [key]: value });
  const context = <K extends keyof ObservationContext>(
    key: K,
    value: ObservationContext[K],
  ) => set("context", { ...draft.context, [key]: value });
  const editRow = (idx: number, patch: Partial<Observation>) =>
    set(
      "observations",
      draft.observations.map((row, i) =>
        i === idx ? { ...row, ...patch } : row,
      ),
    );
  return (
    <fieldset disabled={busy} className="editor-fields">
      <section className="panel editor-section" id="identity">
        <header>
          <Icon name="user" />
          <h2>Identity</h2>
        </header>
        <div className="grid identity">
          <label>
            Character name <span className="required">(required)</span>
            <input
              id="character-name"
              autoFocus
              autoComplete="off"
              value={draft.name}
              onChange={(e) => set("name", e.target.value)}
              placeholder="Character name or alias"
              required
            />
          </label>
          <label>
            Level
            <input
              inputMode="numeric"
              value={draft.level}
              onChange={(e) => set("level", e.target.value)}
              placeholder="Unknown"
            />
          </label>
          <label>
            Race
            <input
              value={draft.race ?? ""}
              onChange={(e) => set("race", e.target.value || null)}
              placeholder="Enter race"
            />
          </label>
          <label>
            Class
            <input
              value={draft.className ?? ""}
              onChange={(e) => set("className", e.target.value || null)}
              placeholder="Enter class"
            />
          </label>
        </div>
        <p className="hint">
          Race, class and level are recorded as entered. Game-rule validation is
          unavailable.
        </p>
      </section>
      <section className="panel editor-section" id="sheet">
        <header>
          <Icon name="sheet" />
          <h2>Sheet observations</h2>
        </header>
        <p className="hint">
          Record final sheet values with their displayed precision and units. Use
          a decimal point and omit thousands separators. Leave unknown values blank.
        </p>
        {groups.map((group) => (
          <section className="stat-group" key={group}>
            <h3>{groupNames[group]}</h3>
            {draft.observations.some((r) => r.group === group) && (
              <div className="stat-row column-labels" aria-hidden="true">
                <span>Stat</span>
                <span>Observed value</span>
                <span>Unit</span>
              </div>
            )}
            {draft.observations.map(
              (row, i) =>
                row.group === group && (
                  <div className="stat-row" key={i}>
                    <input
                      aria-label={groupNames[group] + " stat name " + (i + 1)}
                      value={row.label}
                      placeholder="Stat name"
                      onChange={(e) => editRow(i, { label: e.target.value })}
                    />
                    <input
                      aria-label={(row.label || "New stat") + " value"}
                      inputMode="decimal"
                      value={row.value ?? ""}
                      placeholder="Unknown"
                      onChange={(e) =>
                        editRow(i, { value: e.target.value || null })
                      }
                    />
                    <input
                      aria-label={(row.label || "New stat") + " unit"}
                      value={row.unit}
                      placeholder="Unit"
                      onChange={(e) => editRow(i, { unit: e.target.value })}
                    />
                    <button
                      type="button"
                      className="icon-btn"
                      aria-label={"Remove " + (row.label || "new stat")}
                      onClick={() =>
                        set(
                          "observations",
                          draft.observations.filter((_, n) => n !== i),
                        )
                      }
                    >
                      <Icon name="close" size={16} />
                    </button>
                  </div>
                ),
            )}
            <Button
              icon="plus"
              onClick={() =>
                set("observations", [...draft.observations, observation(group)])
              }
            >
              Add stat to {groupNames[group].toLowerCase()}
            </Button>
          </section>
        ))}
      </section>
      <section className="panel editor-section" id="context">
        <header>
          <Icon name="pen" />
          <h2>Observation context</h2>
        </header>
        <p className="hint">
          Record the conditions already reflected in your sheet values.
        </p>
        <div className="grid">
          <label>
            Game build
            <input
              value={draft.context.gameBuild ?? ""}
              onChange={(e) => context("gameBuild", e.target.value || null)}
              placeholder="Unknown"
            />
          </label>
          <label>
            Observation date
            <input
              type="date"
              value={draft.context.observedOn ?? ""}
              onChange={(e) => context("observedOn", e.target.value || null)}
            />
          </label>
          <label>
            Buff state
            <select
              value={draft.context.buffState}
              onChange={(e) =>
                context(
                  "buffState",
                  e.target.value as ObservationContext["buffState"],
                )
              }
            >
              <option value="unknown">Unknown</option>
              <option value="unbuffed">Unbuffed</option>
              <option value="buffed">Buffed</option>
            </select>
          </label>
          <label>
            Active buffs
            <input
              value={draft.context.activeBuffs ?? ""}
              onChange={(e) => context("activeBuffs", e.target.value || null)}
              placeholder="Names, if known"
            />
          </label>
          <label>
            Form or stance
            <input
              value={draft.context.form ?? ""}
              onChange={(e) => context("form", e.target.value || null)}
              placeholder="Unknown"
            />
          </label>
          <label className="wide">
            Observation notes
            <textarea
              rows={3}
              value={draft.context.notes ?? ""}
              onChange={(e) => context("notes", e.target.value || null)}
              placeholder="Target, included effects or other conditions"
            />
          </label>
        </div>
        <details className="build-details">
          <summary>Observed build details</summary>
          <p className="hint">
            Use the region, client locale and hotfix observed for this revision.
            Leave unknown fields blank.
          </p>
          <div className="grid">
            {(["region", "locale", "hotfix"] as const).map((key) => (
              <label key={key}>
                {
                  {
                    region: "Observed region",
                    locale: "Observed locale",
                    hotfix: "Observed hotfix",
                  }[key]
                }
                <input
                  value={draft.context[key] ?? ""}
                  onChange={(e) => context(key, e.target.value || null)}
                />
              </label>
            ))}
          </div>
        </details>
      </section>
      <ComponentInputs
        catalog={catalog}
        entries={draft.components ?? {}}
        change={(v) => set("components", v)}
      />
    </fieldset>
  );
}
