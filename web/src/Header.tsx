// Left rail (wordmark, pages) and the top bar (where you are, the open character, theme and build export).
import { ChevronDown, Download, GitCompare, Lock, Moon, Sun, Swords, Users } from "lucide-react";
import type { Page, Tone } from "./App";
import { exportBuild, type Store } from "./characters";
import type { Character } from "./engine";
import { version } from "../package.json";

const pages: [Page, string, typeof Swords][] = [["simulator", "Simulator", Swords], ["characters", "Characters", Users]];

export function Sidebar({ page, setPage }: { page: Page; setPage: (p: Page) => void }) {
  return (
    <aside className="sidebar">
      <a className="wordmark" href="./" aria-label="Forever Theorycraft"><span>Forever</span> <strong>Theorycraft</strong></a>
      <p className="navcaption">Workspace</p>
      <nav aria-label="Pages">
        {pages.map(([id, name, Icon]) => (
          <button key={id} type="button" className={page === id ? "navitem active" : "navitem"} aria-current={page === id ? "page" : undefined}
            onClick={() => setPage(id)}><Icon size={17} aria-hidden /> <span>{name}</span></button>
        ))}
        <button type="button" className="navitem" disabled title="Compare: coming soon">
          <GitCompare size={17} aria-hidden /> <span>Compare</span> <Lock size={12} className="lock" aria-label="coming soon" />
        </button>
      </nav>
      <div className="sidefoot">
        <p>Your fantasy.<br />Your build.<br /><em>Your rules.</em></p>
        <span>Version {version}</span>
      </div>
    </aside>
  );
}

interface Props {
  tone: Tone; setTone: (t: Tone) => void; character: Character;
  page: Page; store: Store; open: (id: string) => void;
}

export function Topbar({ tone, setTone, character, page, store, open }: Props) {
  return (
    <header className="topbar">
      <p className="crumb"><span>Workspace</span><i aria-hidden>/</i>{pages.find(([id]) => id === page)?.[1]}</p>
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
    </header>
  );
}
