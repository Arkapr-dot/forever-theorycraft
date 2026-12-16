// Top bar: brand, pages, the open character, theme and build export.
import { ChevronDown, Download, Moon, Sun } from "lucide-react";
import type { Page, Tone } from "./App";
import { exportBuild, type Store } from "./characters";
import type { Character } from "./engine";

const soon = ["Compare"];
const pages: [Page, string][] = [["simulator", "Simulator"], ["characters", "Characters"]];

interface Props {
  tone: Tone; setTone: (t: Tone) => void; character: Character;
  page: Page; setPage: (p: Page) => void; store: Store; open: (id: string) => void;
}

export function Header({ tone, setTone, character, page, setPage, store, open }: Props) {
  return (
    <header className="top">
      <div className="wrap bar">
        <a className="brand" href="./" aria-label="Forever Theorycraft">
          <svg viewBox="0 0 46 46" width="40" height="40" fill="none" aria-hidden="true">
            <path fill="currentColor" d="M2 7h42L33 17h-9l5.5-5H13l5 5h-7zm9 13h21L22 30v-5l-4.5-5H11zm3 3 6 6v11l-6-6z" />
            <path d="M25 31 39 18 25 39z" className="brandmark" />
          </svg>
          <span>Forever <i>Theorycraft</i></span>
        </a>
        <nav aria-label="Pages">
          {pages.map(([id, name]) => (
            <button key={id} type="button" className={page === id ? "active" : ""} aria-current={page === id ? "page" : undefined}
              onClick={() => setPage(id)}>{name}</button>
          ))}
          {soon.map((p) => (
            <button key={p} type="button" disabled title={`${p}: coming soon`}>{p} <small className="soon">soon</small></button>
          ))}
        </nav>
        <div className="tools">
          <label className="switcher pick" title="Open another character">
            <span>{character.name}</span>
            <ChevronDown size={14} aria-hidden />
            <select value={store.open} aria-label="Open character" onChange={(e) => open(e.target.value)}>
              {store.list.map((e) => <option key={e.id} value={e.id}>{e.build.name}</option>)}
            </select>
          </label>
          <button type="button" className="iconbtn" onClick={() => setTone(tone === "day" ? "night" : "day")}
            aria-label={tone === "day" ? "Switch to the dark theme" : "Switch to the light theme"} title={tone === "day" ? "Dark theme" : "Light theme"}>
            {tone === "day" ? <Moon size={18} /> : <Sun size={18} />}
          </button>
          <button type="button" className="save" onClick={() => exportBuild(character)} title="Download this build as JSON (the CLI reads it too)">
            <Download size={17} /> <span>Export build</span>
          </button>
        </div>
      </div>
    </header>
  );
}
