// Top bar: wordmark, pages, the open character, theme and build export.
import { Download, Moon, MoreHorizontal, Sun } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import type { Page, Tone } from "./App";
import { exportBuild, type Store } from "./characters";
import type { Character } from "./engine";

const pages: [Page, string][] = [["simulator", "Simulator"], ["characters", "Characters"]];

interface Props {
  tone: Tone; setTone: (t: Tone) => void; character: Character;
  page: Page; setPage: (p: Page) => void; store: Store; open: (id: string) => void;
}

export function Header({ tone, setTone, character, page, setPage, store, open }: Props) {
  // On phones the character switcher and Export live in this menu.
  const [menu, setMenu] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!menu) return;
    const away = (e: Event) => { if (!ref.current?.contains(e.target as Node)) setMenu(false); };
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape") setMenu(false); };
    document.addEventListener("pointerdown", away);
    document.addEventListener("keydown", esc);
    return () => { document.removeEventListener("pointerdown", away); document.removeEventListener("keydown", esc); };
  }, [menu]);
  return (
    <header className="top">
      <div className="bar">
        <h1 className="brandh"><a className="brand" href="./" aria-label="Forever Theorycraft">
          <svg viewBox="0 0 30 30" width="24" height="24" aria-hidden="true">
            <path fill="currentColor" d="M17 1l2 5 5 2-5 2-2 5-2-5-5-2 5-2z" />
            <path d="M2 21l10-4 5 1 11-5M2 24l14 1 12-6" fill="none" stroke="currentColor" strokeWidth="1.7" />
          </svg>
          Theorycraft
        </a></h1>
        <nav aria-label="Pages">
          {pages.map(([id, name]) => (
            <button key={id} type="button" className={page === id ? "active" : ""} aria-current={page === id ? "page" : undefined}
              onClick={() => setPage(id)}>{name}</button>
          ))}
          <button type="button" disabled title="Compare: coming soon">Compare <small className="soon">soon</small></button>
        </nav>
        <div className="tools">
          <select className="switcher" value={store.open} aria-label="Open character" title="Open another character" onChange={(e) => open(e.target.value)}>
            {store.list.map((e) => <option key={e.id} value={e.id}>{e.build.name}</option>)}
          </select>
          <button type="button" className="iconbtn framed" onClick={() => setTone(tone === "day" ? "night" : "day")}
            aria-label={tone === "day" ? "Switch to the dark theme" : "Switch to the light theme"} title={tone === "day" ? "Dark theme" : "Light theme"}>
            {tone === "day" ? <Moon size={16} /> : <Sun size={16} />}
          </button>
          <div className="phonemenu" ref={ref}>
            <button type="button" className="iconbtn framed" aria-label="Character and export" aria-haspopup="true" aria-expanded={menu} onClick={() => setMenu((m) => !m)}>
              <MoreHorizontal size={16} />
            </button>
            {menu && (
              <div className="menupop">
                <label>Character
                  <select value={store.open} aria-label="Open character (menu)" onChange={(e) => { open(e.target.value); setMenu(false); }}>
                    {store.list.map((e) => <option key={e.id} value={e.id}>{e.build.name}</option>)}
                  </select>
                </label>
                <button type="button" className="btn" onClick={() => { exportBuild(character); setMenu(false); }}>
                  <Download size={15} aria-hidden /> Export build
                </button>
              </div>
            )}
          </div>
          <button type="button" className="btn save" onClick={() => exportBuild(character)} title="Download this build as JSON (the CLI reads it too)">
            <Download size={15} aria-hidden /> <span>Export build</span>
          </button>
        </div>
      </div>
    </header>
  );
}
