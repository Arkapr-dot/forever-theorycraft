// The Characters page: every character saved in this browser, as cards with their
// class, race, level, talent points per tree and last DPS.
import { Copy, Download, Pencil, Play, Plus, Trash2, Upload } from "lucide-react";
import { useRef, useState } from "react";
import { add, duplicate, exportBuild, newId, readBuild, remove, withEntry, type Entry, type Store } from "./characters";
import { classById, newCharacter } from "./classes";
import type { ClassData } from "./engine";
import { inTree, treeNames } from "./talents";
import { ART } from "./CharacterCard";
import { classColor, GameIcon } from "./ui";

interface Props {
  store: Store;
  setStore: (f: (s: Store) => Store) => void;
  /** Opens a character on the simulator. */
  open: (id: string) => void;
}

const ago = (t: number) => {
  const s = Math.max(0, (Date.now() - t) / 1000);
  if (s < 60) return "just now";
  if (s < 3600) return `${Math.floor(s / 60)} min ago`;
  if (s < 86400) return `${Math.floor(s / 3600)} h ago`;
  return new Date(t).toLocaleDateString();
};

function Card({ e, active, only, setStore, open }: { e: Entry; active: boolean; only: boolean } & Omit<Props, "store">) {
  const [renaming, setRenaming] = useState(false);
  const c = e.build;
  const cls = classById(c.class);
  const tree = (cls.data as ClassData).talents;
  const points = tree ? treeNames(tree).map((n) => inTree(tree, c.talents ?? {}, n)).join(" / ") : undefined;
  const race = cls.races.find((r) => r.id === c.race)?.name;
  return (
    <li className={`charcard${active ? " open" : ""}`} style={{ ["--cls" as string]: classColor[cls.id] ?? "#8a98ca" }}>
      <div className="charhead">
        {ART[cls.id] ? <img className="charart" src={ART[cls.id]} alt="" /> : <GameIcon icon={`classicon_${cls.id}`} name={cls.name} size={40} />}
        <div className="charname">
          {renaming ? (
            <input className="nameinput" autoFocus defaultValue={c.name} aria-label="Character name" maxLength={40}
              onBlur={(ev) => {
                const v = ev.target.value.trim();
                if (v && v !== c.name) setStore((s) => withEntry(s, e.id, (x) => ({ ...x, build: { ...x.build, name: v }, updated: Date.now() })));
                setRenaming(false);
              }}
              onKeyDown={(ev) => { if (ev.key === "Enter" || ev.key === "Escape") ev.currentTarget.blur(); }} />
          ) : <h3>{c.name}</h3>}
          <small>Level {c.level} {race} <span className="classname">{cls.name}</span></small>
        </div>
        {active && <span className="badge">Open</span>}
      </div>
      <dl className="charfacts">
        <div><dt>Talents</dt><dd>{points ?? "–"}</dd></div>
        <div><dt>Last DPS</dt><dd className="chardps">{e.dps !== undefined ? e.dps.toFixed(1) : "–"}</dd></div>
        <div><dt>Changed</dt><dd>{ago(e.updated)}</dd></div>
      </dl>
      <div className="charactions">
        <button type="button" className="btn" onClick={() => open(e.id)}><Play size={15} /> Open</button>
        <button type="button" className="iconbtn" aria-label={`Rename ${c.name}`} title="Rename" onClick={() => setRenaming(true)}><Pencil size={16} /></button>
        <button type="button" className="iconbtn" aria-label={`Duplicate ${c.name}`} title="Duplicate, to test a change against the original"
          onClick={() => setStore((s) => duplicate(s, e.id))}><Copy size={16} /></button>
        <button type="button" className="iconbtn" aria-label={`Export ${c.name}`} title="Download as JSON (the CLI reads it too)"
          onClick={() => exportBuild(c)}><Download size={16} /></button>
        <button type="button" className="iconbtn" aria-label={`Delete ${c.name}`} title={only ? "The last character cannot be deleted" : "Delete"} disabled={only}
          onClick={() => { if (window.confirm(`Delete ${c.name}? This cannot be undone.`)) setStore((s) => remove(s, e.id)); }}><Trash2 size={16} /></button>
      </div>
    </li>
  );
}

export function Characters({ store, setStore, open }: Props) {
  const file = useRef<HTMLInputElement>(null);
  const [error, setError] = useState<string>();
  const create = () => {
    const id = newId();
    setStore((s) => add(s, newCharacter(classById(undefined)), id));
    open(id);
  };
  const load = async (f: File) => {
    try {
      const build = readBuild(await f.text());
      setStore((s) => add(s, build));
      setError(undefined);
    } catch (e) {
      setError(`${f.name}: ${e instanceof Error ? e.message : String(e)}`);
    }
  };
  return (
    <section className="characters" aria-labelledby="chars-title">
      <div className="spread charbar">
        <div>
          <h2 id="chars-title">Characters</h2>
          <small>Saved in this browser. Duplicate a character to test a change against the original.</small>
        </div>
        <div className="row">
          <button type="button" className="btn" onClick={() => file.current?.click()}><Upload size={16} /> Import</button>
          <button type="button" className="primary" onClick={create}><Plus size={16} /> New character</button>
          <input ref={file} type="file" accept=".json,application/json" className="sr" aria-label="Import a build file" tabIndex={-1}
            onChange={(ev) => { const f = ev.target.files?.[0]; ev.target.value = ""; if (f) void load(f); }} />
        </div>
      </div>
      {error && <p className="alert" role="alert">{error}</p>}
      <ul className="charlist">
        {store.list.map((e) => (
          <Card key={e.id} e={e} active={e.id === store.open} only={store.list.length < 2} setStore={setStore} open={open} />
        ))}
      </ul>
    </section>
  );
}
