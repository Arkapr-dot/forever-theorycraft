// Small shared pieces: names, game icons, bars, dialogs and time formats.
import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { X } from "lucide-react";
import type { ClassData } from "./engine";
import { iconUrl } from "./talents";

/** "aimed_shot" -> "Aimed shot". */
export const label = (s: string) => s.replace(/_/g, " ").replace(/^\w/, (c) => c.toUpperCase());

/** Seconds as m:ss. */
export const clock = (s: number) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}`;

/** Class colours as the game shows them. */
export const classColor: Record<string, string> = {
  hunter: "#abd473", warrior: "#c79c6e", paladin: "#f58cba", rogue: "#fff569", priest: "#e8e8e8",
  shaman: "#0070de", mage: "#69ccf0", warlock: "#9482c9", druid: "#ff7d0a",
};

/** Letters for a missing icon: "Whirlwind" Wh, "Aimed Shot" AiS, so few names share them. */
export function initials(name: string) {
  const [first, ...rest] = name.replace(/'s\b/g, "").split(/[\s_-]+/).filter(Boolean);
  return first ? first[0].toUpperCase() + first.slice(1, 2) + rest.slice(-1).map((w) => w[0].toUpperCase()).join("") : "";
}

/** A game icon from Blizzard's icon server, or initials when it has none or it fails to load. */
export function GameIcon({ icon, name, size = 32, dim = false }: { icon?: string | null; name: string; size?: number; dim?: boolean }) {
  const [failed, setFailed] = useState(false);
  useEffect(() => setFailed(false), [icon]);
  const style = { width: size, height: size };
  if (!icon || failed) return <span className={`gicon fallback${dim ? " dim" : ""}`} style={style} title={name} aria-hidden>{initials(name)}</span>;
  return <img className={`gicon${dim ? " dim" : ""}`} style={style} src={iconUrl(icon)} alt="" loading="lazy" referrerPolicy="no-referrer" onError={() => setFailed(true)} />;
}

/** Icon name of a damage source or ability, from the class data. */
export function iconOf(data: ClassData, source: string): string | undefined {
  if (source === data.auto_attack.name) return data.auto_attack.icon;
  if (source === data.shoot?.name) return data.shoot.icon;
  const v = data.abilities[source]?.value.icon;
  return typeof v === "string" ? v : undefined;
}

/** A thin horizontal bar, `value` out of `max`. */
export function Meter({ value, max, color }: { value: number; max: number; color?: string }) {
  const pct = max > 0 ? Math.max(0, Math.min(100, (100 * value) / max)) : 0;
  return <div className="meter"><div style={{ width: `${pct}%`, background: color }} /></div>;
}

/** A modal dialog with a title and a close button; closes on Escape and on the backdrop. */
export function Modal({ open, title, onClose, children }: { open: boolean; title: string; onClose: () => void; children: ReactNode }) {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const d = ref.current;
    if (!d) return;
    if (open && !d.open) d.showModal();
    if (!open && d.open) d.close();
  }, [open]);
  return (
    <dialog ref={ref} className="modal" onClose={onClose} onClick={(e) => { if (e.target === ref.current) onClose(); }}>
      <div className="modalhead">
        <h2>{title}</h2>
        <button type="button" className="iconbtn" aria-label="Close" onClick={onClose}><X size={18} /></button>
      </div>
      <div className="modalbody">{open && children}</div>
    </dialog>
  );
}

/** Width of an element, kept up to date. */
export function useWidth<T extends HTMLElement>(): [(el: T | null) => void, number] {
  const [w, setW] = useState(0);
  // A callback ref, so an element that appears after the first render (the Casts lanes once a result exists) is measured too.
  const ref = useCallback((el: T | null) => {
    if (!el) return;
    const ro = new ResizeObserver(([e]) => setW(e.contentRect.width));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  return [ref, w];
}
