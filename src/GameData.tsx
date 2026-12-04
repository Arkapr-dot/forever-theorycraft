import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { failure } from "./characters";
import { Button } from "./ui";

export type Build = {
  product: string;
  version: string;
  region: string;
  locale: string;
  hotfix: string | null;
};
export interface Manifest {
  digest: string;
  build: Build;
  packVersion: string;
  records: number;
  fixtures: number;
}
interface Source {
  id: string;
  location: string;
  revision: string;
  family: string;
  parents: string[];
  rights: { attribution: string; basis: string };
}
interface Evidence {
  id: string;
  source: string;
  locator: string;
  conditions: string;
  verifiedOn: string;
  method: string;
  limitations: string[];
  origin: { class: string };
  conflicts: string[];
}
type Claim =
  | { state: "known"; value: unknown; evidence: string[] }
  | { state: "unknown"; reason: string; evidence: string[] }
  | {
      state: "conflicting";
      reason: string;
      alternatives: { value: unknown; evidence: string[] }[];
    };
export interface Inspection {
  manifest: Manifest;
  sources: Source[];
  evidence: Evidence[];
  talentReady: boolean;
  observedScope: { playability: string; abilityRank: string } | null;
  coverage: Record<string, number>;
  limitations: string[];
  gaps: { field: string; status: string; reason: string }[];
  records: { id: string; kind: string; fields: Record<string, Claim> }[];
}
type Library = { active: Inspection | null; retained: Manifest[] };
const caption = (m: Manifest) =>
  `${m.build.product} ${m.build.version} · ${m.build.region} · ${m.build.locale} · pack ${m.packVersion}`;
const readable = (key: string) =>
  key.replace(/([a-z])([A-Z])/g, "$1 $2").toLowerCase();
function observation(claim: Claim): string {
  if (claim.state === "unknown") return "Unknown · " + claim.reason;
  if (claim.state === "conflicting")
    return (
      claim.reason +
      " · " +
      claim.alternatives
        .map(
          (a) => JSON.stringify(a.value) + " (" + a.evidence.join(", ") + ")",
        )
        .join(" / ")
    );
  const v =
    typeof claim.value === "string" ? claim.value : JSON.stringify(claim.value);
  return v + " · " + claim.evidence.join(", ");
}
function Report({ report }: { report: Inspection }) {
  const { manifest: m } = report;
  return (
    <div className="pack-report">
      <p>
        {caption(m)} · Hotfix {m.build.hotfix ?? "unknown"}
      </p>
      <p>
        {report.observedScope &&
          report.observedScope.playability +
            " · " +
            report.observedScope.abilityRank +
            " · "}
        {m.records} records · {m.fixtures} allocation fixtures
      </p>
      <p>
        <strong>
          {report.talentReady
            ? "Talent validation supported for the declared scope"
            : "Talent validation unavailable"}
        </strong>
      </p>
      <ul>
        {report.limitations.map((v) => (
          <li key={v}>{v}</li>
        ))}
      </ul>
      <details>
        <summary>Records and coverage</summary>
        <p>
          {Object.entries(report.coverage)
            .map(([k, n]) => readable(k) + " " + n)
            .join(" · ")}
        </p>
        {report.records.map((r) => (
          <details key={r.id}>
            <summary>
              {r.id} · {readable(r.kind)}
            </summary>
            <dl>
              {Object.entries(r.fields).map(([k, v]) => (
                <div key={k}>
                  <dt>{readable(k)}</dt>
                  <dd>{observation(v)}</dd>
                </div>
              ))}
            </dl>
          </details>
        ))}
      </details>
      <details>
        <summary>
          Sources and verification ({report.sources.length} sources)
        </summary>
        <p>
          SHA-256 · <code>{m.digest}</code>
        </p>
        {report.sources.map((s) => (
          <details key={s.id}>
            <summary>
              {s.id} · {s.family}
            </summary>
            <p>{s.location}</p>
            <p>{s.revision}</p>
            {s.parents.length > 0 && <p>Derived from {s.parents.join(", ")}</p>}
            <p>{s.rights.attribution}</p>
            <p>{s.rights.basis}</p>
          </details>
        ))}
        {report.evidence.map((e) => (
          <details key={e.id}>
            <summary>
              {e.id} · {readable(e.origin.class)}
            </summary>
            <p>
              {e.source} · {e.locator} · Reviewed {e.verifiedOn}
            </p>
            <p>{e.method}</p>
            <p>{e.conditions}</p>
            {e.limitations.map((v) => (
              <p key={v}>{v}</p>
            ))}
            {e.conflicts.length > 0 && (
              <p>Disputed by {e.conflicts.join(", ")}</p>
            )}
          </details>
        ))}
      </details>
      <details>
        <summary>Missing or disputed evidence ({report.gaps.length})</summary>
        <ul>
          {report.gaps.map((g) => (
            <li key={g.field + g.reason}>
              <strong>{g.field}</strong> · {g.status} · {g.reason}
            </li>
          ))}
        </ul>
      </details>
    </div>
  );
}
export function PackCompatibility({
  build,
  characterBuild,
}: {
  build: Build | null;
  characterBuild: string;
}) {
  const [match, setMatch] = useState("");
  useEffect(() => {
    let current = true;
    setMatch("");
    if (build)
      void invoke<string>("pack_compatibility", {
        build,
        observed: characterBuild,
      })
        .then((value) => {
          if (current) setMatch(value);
        })
        .catch(() => {
          if (current) setMatch("unknown");
        });
    return () => {
      current = false;
    };
  }, [build, characterBuild]);
  return match ? (
    <p className="pack-compat" role="status">
      {match === "buildDiffers"
        ? "Character build differs from active pack " + build?.version + "."
        : match === "buildMatches"
          ? "Character build matches the active pack. Hotfix and character scope require separate evidence."
          : "Character build compatibility is unknown."}
    </p>
  ) : null;
}

export function GameData({
  onActivePack,
}: {
  onActivePack: (pack: Inspection | null) => void;
}) {
  const [open, setOpen] = useState(false);
  const [library, setLibrary] = useState<Library | null>(null);
  const [preview, setPreview] = useState<{
    report: Inspection;
    content: string | null;
    expected: string | null;
  } | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const working = useRef(false);
  const active = library?.active;
  async function refresh() {
    const next = await invoke<Library>("pack_library");
    setLibrary(next);
    onActivePack(next.active);
  }
  useEffect(() => {
    let current = true;
    void invoke<Library>("pack_library")
      .then((next) => {
        if (current) {
          setLibrary(next);
          onActivePack(next.active);
        }
      })
      .catch((e) => {
        if (current) {
          setError(failure(e).message);
          onActivePack(null);
        }
      });
    return () => {
      current = false;
    };
  }, []);

  async function work(job: () => Promise<void>) {
    if (working.current) return;
    working.current = true;
    setBusy(true);
    setError("");
    try {
      await job();
    } catch (e) {
      setPreview(null);
      setError(failure(e).message);
      try {
        await refresh();
      } catch {
        setLibrary(null);
        onActivePack(null);
      }
    } finally {
      working.current = false;
      setBusy(false);
    }
  }
  async function inspect(file?: File) {
    setPreview(null);
    if (file && file.size > 4 * 1024 * 1024)
      throw Error("The selected pack exceeds 4 MiB.");
    const expected = active?.manifest.digest ?? null;
    const content = file ? await file.text() : null;
    const report = await invoke<Inspection>("preview_pack", { content });
    setPreview({ report, content, expected });
  }
  return (
    <section className="panel game-data" aria-label="Game data settings">
      <button
        className="pack-toggle"
        type="button"
        aria-label="Game data"
        aria-expanded={open}
        aria-controls="game-data-panel"
        onClick={() => setOpen(!open)}
      >
        Game data
      </button>
      {open && (
        <div id="game-data-panel" className="pack-panel">
          <h3>
            {active
              ? "Active pack · " + active.manifest.build.version
              : "Active pack"}
          </h3>
          {active ? (
            <Report report={active} />
          ) : (
            <p>
              {library
                ? "No active game data pack."
                : "Pack library unavailable."}
            </p>
          )}
          {error && (
            <p role="alert" className="alert">
              {error}
            </p>
          )}
          <div className="pack-actions">
            <Button
              disabled={busy}
              onClick={() =>
                void work(async () => {
                  setPreview(null);
                  await refresh();
                })
              }
            >
              Refresh pack library
            </Button>
            <Button
              disabled={busy || !library}
              onClick={() => void work(() => inspect())}
            >
              Preview included pack
            </Button>
            <label>
              Open a local pack{" "}
              <input
                type="file"
                accept=".json,application/json"
                disabled={busy || !library}
                onChange={(e) => {
                  const file = e.currentTarget.files?.[0];
                  e.currentTarget.value = "";
                  if (file) void work(() => inspect(file));
                }}
              />
            </label>
          </div>
          {preview && (
            <section aria-label="Pack preview">
              <h3>Pack preview</h3>
              <Report report={preview.report} />
              <p>
                Activation uses the source and rights declarations shown above.
              </p>
              <Button
                disabled={busy}
                tone="gold"
                onClick={() =>
                  void work(async () => {
                    onActivePack(null);
                    await invoke("activate_pack", {
                      content: preview.content,
                      digest: preview.report.manifest.digest,
                      expected: preview.expected,
                    });
                    setPreview(null);
                    await refresh();
                  })
                }
              >
                Activate pack
              </Button>
            </section>
          )}
          {library &&
            library.retained.some(
              (m) => m.digest !== active?.manifest.digest,
            ) && (
              <section>
                <h3>Previously activated packs</h3>
                {library.retained
                  .filter((m) => m.digest !== active?.manifest.digest)
                  .map((m) => (
                    <Button
                      key={m.digest}
                      disabled={busy}
                      onClick={() =>
                        void work(async () => {
                          onActivePack(null);
                          await invoke("select_pack", {
                            digest: m.digest,
                            expected: active?.manifest.digest ?? null,
                          });
                          setPreview(null);
                          await refresh();
                        })
                      }
                    >
                      Use {caption(m)}
                    </Button>
                  ))}
              </section>
            )}
        </div>
      )}
    </section>
  );
}
