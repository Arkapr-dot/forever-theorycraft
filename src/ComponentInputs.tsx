import { useState } from "react";
import { Button } from "./ui";
import {
  label,
  unitName,
  type Components,
  type Inventory,
  type Modifier,
  type Stat,
} from "./statResults";

export function ComponentInputs({
  catalog,
  entries,
  change,
}: {
  catalog: Stat[];
  entries: Components;
  change: (v: Components) => void;
}) {
  const [id, setId] = useState("intellect");
  const inventory = entries[id];
  const stat = catalog.find((s) => s.id === id);
  const update = (value: Inventory) => change({ ...entries, [id]: value });
  const edit = (index: number, patch: Partial<Modifier>) =>
    update({
      ...inventory,
      entries: inventory.entries.map((m, i) =>
        i === index ? { ...m, ...patch } : m,
      ),
    });
  return (
    <details className="panel editor-section component-inputs" id="components">
      <summary>Component inventories</summary>
      <p className="hint">
        Record each stat’s equipment, racial, talent, buff and debuff effects
        for this revision. A claim with an empty list means you observed no
        modifiers. Leave unknown inventories unrecorded.
      </p>
      <label>
        Statistic
        <select value={id} onChange={(e) => setId(e.target.value)}>
          {catalog.map((s) => (
            <option key={s.id} value={s.id}>
              {s.label}
              {entries[s.id] ? " · recorded" : ""}
            </option>
          ))}
        </select>
      </label>
      {!inventory ? (
        <Button
          disabled={!stat}
          onClick={() => update({ claim: "", entries: [] })}
        >
          Record inventory
        </Button>
      ) : (
        <>
          <label>
            Inventory claim
            <input
              value={inventory.claim}
              placeholder="Source or observation reference"
              onChange={(e) => update({ ...inventory, claim: e.target.value })}
            />
          </label>
          {inventory.entries.map((m, index) => (
            <fieldset className="modifier" key={index}>
              <legend>Modifier {index + 1}</legend>
              <div className="grid">
                <label>
                  Effect ID
                  <input
                    value={m.id}
                    onChange={(e) => edit(index, { id: e.target.value })}
                  />
                </label>
                <label>
                  Layer
                  <select
                    value={m.layer}
                    onChange={(e) =>
                      edit(index, {
                        layer: e.target.value as Modifier["layer"],
                      })
                    }
                  >
                    {["racial", "equipment", "talent", "buff", "debuff"].map(
                      (l) => (
                        <option key={l} value={l}>
                          {label(l)}
                        </option>
                      ),
                    )}
                  </select>
                </label>
                <label>
                  Modifier kind
                  <select
                    value={m.kind}
                    onChange={(e) => {
                      const kind = e.target.value as Modifier["kind"];
                      edit(index, {
                        kind,
                        unit: kind === "percent" ? "%" : (stat?.unit ?? m.unit),
                      });
                    }}
                  >
                    <option value="flat">Flat</option>
                    <option value="percent">Percentage</option>
                  </select>
                </label>
                <label>
                  Value ({unitName(m.unit)})
                  <input
                    inputMode="decimal"
                    value={m.value ?? ""}
                    placeholder="Unknown"
                    onChange={(e) =>
                      edit(index, { value: e.target.value || null })
                    }
                  />
                </label>
                <label className="wide">
                  Effect claim
                  <input
                    value={m.claim}
                    onChange={(e) => edit(index, { claim: e.target.value })}
                  />
                </label>
              </div>
              <Button
                onClick={() =>
                  update({
                    ...inventory,
                    entries: inventory.entries.filter((_, i) => i !== index),
                  })
                }
              >
                Remove modifier
              </Button>
            </fieldset>
          ))}
          <div className="actions">
            <Button
              disabled={!stat}
              icon="plus"
              onClick={() =>
                stat &&
                update({
                  ...inventory,
                  entries: [
                    ...inventory.entries,
                    {
                      id: "",
                      layer: "equipment",
                      kind: "flat",
                      unit: stat.unit,
                      value: null,
                      claim: "",
                    },
                  ],
                })
              }
            >
              Add modifier
            </Button>
            <Button
              onClick={() => {
                const next = { ...entries };
                delete next[id];
                change(next);
              }}
            >
              Remove inventory
            </Button>
          </div>
        </>
      )}
    </details>
  );
}
