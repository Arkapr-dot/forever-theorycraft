// Top bar: brand, pages (only the simulator exists yet), theme and build export.
import { Download, Moon, Sun } from "lucide-react";
import type { Tone } from "./App";
import type { Character } from "./engine";

const soon = ["Characters", "Gear upgrades", "Compare"];

/** Downloads the character as JSON; the CLI reads the same file (`forever-sim sim <file>`). */
function exportBuild(c: Character) {
  const a = document.createElement("a");
  a.href = URL.createObjectURL(new Blob([JSON.stringify(c, null, 2) + "\n"], { type: "application/json" }));
  a.download = `${(c.name || "character").replace(/[^\w-]+/g, "-").toLowerCase()}.json`;
  a.click();
  URL.revokeObjectURL(a.href);
}

export function Header({ tone, setTone, character }: { tone: Tone; setTone: (t: Tone) => void; character: Character }) {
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
          <button type="button" className="active" aria-current="page">Simulator</button>
          {soon.map((p) => (
            <button key={p} type="button" disabled title={`${p}: coming soon`}>{p} <small className="soon">soon</small></button>
          ))}
        </nav>
        <div className="tools">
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
