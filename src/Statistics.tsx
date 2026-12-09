import { Fragment, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { failure, type Profile } from "./characters";
import type { Inspection } from "./GameData";
import { Button, Icon } from "./ui";
import {
  gapText,
  label,
  observed,
  quantity,
  unitName,
  type Available,
  type Basis,
  type Quantity,
  type Report,
  type Stat,
  type StatResult,
} from "./statResults";

const sections = {
  attributes: "Primary Attributes",
  resources: "Resources",
  offense: "Offensive Stats",
  defense: "Defensive Stats",
} as const;
const exact = (q: Quantity) => quantity(q) + " " + unitName(q.unit);
export type StatSource =
  | { kind: "demo" }
  | { kind: "saved"; profile: Profile; pack: Inspection | null };
type Props = { source: StatSource; catalog: Stat[]; reload: () => void };

function Trace({
  row,
  stat,
  pack,
}: {
  row: StatResult;
  stat: Stat;
  pack: Inspection | null;
}) {
  if (row.status === "unavailable")
    return (
      <div
        className="stat-trace"
        role="region"
        aria-label={stat.label + " evidence gap"}
      >
        <h3>{stat.label} evidence gap</h3>
        <p>{gapText(row.gap)}</p>
        {row.observed && (
          <p>
            Sheet reading {row.observed.displayed} {row.observed.displayedUnit}{" "}
            · {label(row.observed.verification)}
          </p>
        )}
      </div>
    );
  const source = observed(row);
  return (
    <div
      className="stat-trace"
      role="region"
      aria-label={stat.label + " trace"}
    >
      <h3>{stat.label} trace</h3>
      <p>
        {label(row.basis)} ·{" "}
        {row.formula
          ? row.formula.id + "/" + row.formula.version
          : "Character sheet"}
        {row.rule && (
          <>
            {" "}
            · <code>{row.rule}</code> ·{" "}
            {label(row.ruleVerification ?? row.verification)}
          </>
        )}
      </p>
      {source && (
        <p>
          Original sheet reading{" "}
          <strong>
            {source.displayed} {source.displayedUnit}
          </strong>{" "}
          · {label(source.verification)}
        </p>
      )}
      {row.comparison?.status === "unavailable" && (
        <p>Comparison unavailable · {gapText(row.comparison.gap)}</p>
      )}
      {row.inventoryClaim && (
        <p>
          Inventory claim · <code>{row.inventoryClaim}</code>
        </p>
      )}
      <ol className="trace-steps">
        {row.trace.map((s, i) => (
          <li key={i}>
            <div>
              <strong>
                {s.operation === "modifiers"
                  ? label(s.stacking) + " modifiers"
                  : label(s.operation)}
              </strong>
              <span className="trace-after">{exact(s.after)}</span>
            </div>
            {s.operation === "base" && <code>{s.record}</code>}
            {s.operation === "observation" && (
              <span>
                {s.reading.displayed} {s.reading.displayedUnit} on this revision
              </span>
            )}
            {s.operation === "floor" && <span>Round down at this stage</span>}
            {s.operation === "modifiers" && (
              <>
                <span>{s.layers.map(label).join(" · ")}</span>
                {s.inputs.length ? (
                  <ul>
                    {s.inputs.map((m) => (
                      <li key={m.id}>
                        {m.id} · {label(m.layer)} · {m.value ?? "Unknown"}{" "}
                        {unitName(m.unit)} · {m.claim}
                      </li>
                    ))}
                  </ul>
                ) : (
                  <span> · Recorded inventory has no applicable entries</span>
                )}
              </>
            )}
            {s.operation === "dependency" && (
              <span>
                {label(s.statistic)} · {exact(s.input)} ·{" "}
                {s.step.op === "scaled"
                  ? "rate " + s.step.rate
                  : "threshold " +
                    s.step.threshold +
                    ", rates " +
                    s.step.below +
                    " / " +
                    s.step.above}
              </span>
            )}
            {s.operation === "intellectConversion" && (
              <span>
                Intellect {exact(s.input)} · coefficient {exact(s.coefficient)}
              </span>
            )}
          </li>
        ))}
      </ol>
      {Object.keys(row.evidence).length > 0 && (
        <details>
          <summary>Field evidence ({Object.keys(row.evidence).length})</summary>
          <dl className="evidence-list">
            {Object.entries(row.evidence).map(([field, ids]) => (
              <div key={field}>
                <dt>{field}</dt>
                <dd>{ids.join(", ")}</dd>
              </div>
            ))}
          </dl>
          {pack?.evidence
            .filter((e) =>
              Object.values(row.evidence).some((ids) => ids.includes(e.id)),
            )
            .map((e) => {
              const source = pack.sources.find((s) => s.id === e.source);
              return (
                <details key={e.id} className="source-note">
                  <summary>
                    {e.id} · {label(e.origin.class)}
                  </summary>
                  <p>
                    {e.locator} · Reviewed {e.verifiedOn}
                  </p>
                  <p>
                    {e.method} · {e.conditions}
                  </p>
                  {source && (
                    <p>
                      {source.id} · {source.location} · {source.revision}
                    </p>
                  )}
                  {e.limitations.map((l) => (
                    <p key={l}>{l}</p>
                  ))}
                </details>
              );
            })}
        </details>
      )}
      {row.limitations.map((l) => (
        <p key={l} className="hint">
          {l}
        </p>
      ))}
    </div>
  );
}

function ResultTable({
  report,
  catalog,
  pack,
}: {
  report: Extract<Report, { status: "statistics" }>;
  catalog: Stat[];
  pack: Inspection | null;
}) {
  const [group, setGroup] = useState<keyof typeof sections>("attributes");
  const [open, setOpen] = useState("");
  const unmapped = Object.keys(report.statistics).filter(
    (id) => !catalog.some((s) => s.id === id),
  );
  return (
    <>
      <nav className="stat-groups" aria-label="Statistic groups">
        {Object.entries(sections).map(([id, title]) => (
          <button
            key={id}
            type="button"
            aria-pressed={group === id}
            onClick={() => {
              setGroup(id as keyof typeof sections);
              setOpen("");
            }}
          >
            {title}
          </button>
        ))}
      </nav>
      <section className="panel stats-panel" aria-label={sections[group]}>
        <div className="stat-scroll">
          <table className="stat-table">
            <caption className="sr-only">{sections[group]}</caption>
            <thead>
              <tr>
                <th>Statistic</th>
                <th>Observed</th>
                <th>Calculated</th>
                <th>Difference</th>
                <th>Evidence</th>
              </tr>
            </thead>
            <tbody>
              {catalog
                .filter((s) => s.group === group)
                .map((stat) => {
                  const row = report.statistics[stat.id];
                  if (!row) return null;
                  const reading = observed(row);
                  const data: Available | undefined =
                    row.status === "available" ? row : undefined;
                  const delta =
                    data?.comparison && data.comparison.status !== "unavailable"
                      ? data.comparison.delta
                      : undefined;
                  const discrepancy =
                    data?.comparison?.status === "discrepancy";
                  const observedValue =
                    reading &&
                    (reading.displayedUnit === stat.unit
                      ? reading.displayed
                      : quantity(reading.value));
                  const calculatedValue =
                    data && data.basis !== "observed"
                      ? quantity(data.value)
                      : undefined;
                  const difference = delta && quantity(delta);
                  const cellName = (
                    column: string,
                    value: string | undefined,
                  ) =>
                    [
                      stat.label,
                      column,
                      value === undefined
                        ? "unavailable"
                        : value + " " + unitName(stat.unit),
                    ].join(" ");
                  const support = data?.verification ?? reading?.verification;
                  return (
                    <Fragment key={stat.id}>
                      <tr
                        className={open === stat.id ? "inspected" : undefined}
                      >
                        <th scope="row">
                          <button
                            type="button"
                            aria-label={"Inspect " + stat.label}
                            aria-expanded={open === stat.id}
                            onClick={() =>
                              setOpen(open === stat.id ? "" : stat.id)
                            }
                          >
                            <Icon name="chevron" size={13} />
                            {stat.label}
                          </button>
                          <small>{unitName(stat.unit)}</small>
                        </th>
                        <td
                          aria-label={cellName("observed", observedValue)}
                          title={
                            reading &&
                            reading.displayed + " " + reading.displayedUnit
                          }
                        >
                          {observedValue ?? "—"}
                        </td>
                        <td
                          aria-label={cellName("calculated", calculatedValue)}
                        >
                          {calculatedValue ?? "—"}
                        </td>
                        <td
                          aria-label={
                            cellName("difference", difference) +
                            (discrepancy ? " (discrepancy)" : "")
                          }
                          className={discrepancy ? "difference" : undefined}
                        >
                          {difference ?? "—"}
                        </td>
                        <td>
                          {support && (
                            <span className="evidence-state">
                              {label(support)}
                            </span>
                          )}
                          {row.status === "unavailable" && (
                            <small className="stat-gap">
                              {gapText(row.gap)}
                            </small>
                          )}
                          {discrepancy && (
                            <small className="difference">Discrepancy</small>
                          )}
                        </td>
                      </tr>
                      {open === stat.id && (
                        <tr>
                          <td colSpan={5} className="trace-cell">
                            <Trace row={row} stat={stat} pack={pack} />
                          </td>
                        </tr>
                      )}
                    </Fragment>
                  );
                })}
            </tbody>
          </table>
        </div>
      </section>
      {unmapped.length > 0 && (
        <details className="panel stat-context">
          <summary>Unrecognized inputs</summary>
          {unmapped.map((id) => {
            const r = report.statistics[id];
            return (
              <p key={id}>
                {id} ·{" "}
                {r.status === "unavailable" ? gapText(r.gap) : label(r.basis)}
              </p>
            );
          })}
        </details>
      )}
    </>
  );
}

function Calculation({
  source,
  catalog,
  basis,
  reload,
  pack,
}: Props & { basis: Basis; pack: Inspection | null }) {
  const [report, setReport] = useState<Report | null>(null);
  const [error, setError] = useState("");
  const id = source.kind === "saved" ? source.profile.id : null;
  const revision = source.kind === "saved" ? source.profile.revisionId : null;
  const digest = source.kind === "saved" ? source.pack?.manifest.digest : null;
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    if (id && !digest) return;
    let current = true;
    let checking = false;
    const selection = { id, revision, digest };
    function invalidate(e: unknown) {
      if (!current) return;
      current = false;
      setReport(null);
      setError(failure(e).message);
    }
    const check = async () => {
      if (!current || !id || checking || document.hidden) return;
      checking = true;
      try {
        await invoke("check_stat_selection", selection);
      } catch (e) {
        invalidate(e);
      } finally {
        checking = false;
      }
    };
    const compute = async () => {
      try {
        const value = id
          ? await invoke<Report>("calculate_character_stats", {
              ...selection,
              basis,
            })
          : await invoke<Report>("calculate_stat_demo", { basis });
        if (!current) return;
        if (
          value.request.basis !== basis ||
          (id &&
            (value.request.characterRevisionId !== revision ||
              value.request.packDigest !== digest)) ||
          (!id && value.request.observedBuild?.product !== "synthetic")
        )
          throw Error(
            "The result identifies different inputs. Reload and retry.",
          );
        setReport(value);
      } catch (e) {
        invalidate(e);
      }
    };
    setError("");
    setReport(null);
    void compute();
    // Other desktop processes can update the two local databases.
    const timer = id ? window.setInterval(check, 4000) : undefined;
    window.addEventListener("focus", check);
    document.addEventListener("visibilitychange", check);
    return () => {
      current = false;
      window.clearInterval(timer);
      window.removeEventListener("focus", check);
      document.removeEventListener("visibilitychange", check);
    };
  }, [id, revision, digest, basis, attempt]);
  if (id && !digest)
    return (
      <p className="panel calc-message">
        Select a validated Forever pack in Game data below to calculate this
        saved revision.
      </p>
    );
  if (error)
    return (
      <div role="alert" className="alert">
        {error}
        <Button onClick={id ? reload : () => setAttempt((n) => n + 1)}>
          Reload inputs
        </Button>
      </div>
    );
  if (!report)
    return (
      <p role="status" className="panel calc-message">
        Calculating statistics…
      </p>
    );
  const req = report.request;
  const savedContext =
    source.kind === "saved" ? source.profile.document.context : null;
  const partialContext =
    savedContext &&
    [
      savedContext.gameBuild ?? "version unknown",
      savedContext.region ?? "region unknown",
      savedContext.locale ?? "locale unknown",
      "hotfix " + (savedContext.hotfix ?? "unknown"),
    ].join(" · ");
  return (
    <>
      <details className="panel stat-context">
        <summary>Calculation inputs and limitations</summary>
        <dl>
          <dt>Character revision</dt>
          <dd>
            <code>{req.characterRevisionId}</code>
          </dd>
          {pack?.manifest.digest === req.packDigest && (
            <>
              <dt>Selected data pack</dt>
              <dd>
                {pack.manifest.packVersion} · {pack.manifest.build.product}{" "}
                {pack.manifest.build.version} · {pack.manifest.build.region} ·{" "}
                {pack.manifest.build.locale} · hotfix{" "}
                {pack.manifest.build.hotfix ?? "unknown"}
              </dd>
            </>
          )}
          <dt>Data pack SHA-256</dt>
          <dd>
            <code>{req.packDigest}</code>
          </dd>
          <dt>Observed build context</dt>
          <dd>
            {req.observedBuild
              ? [
                  req.observedBuild.product,
                  req.observedBuild.version,
                  req.observedBuild.region,
                  req.observedBuild.locale,
                  "hotfix " + (req.observedBuild.hotfix ?? "unknown"),
                ].join(" · ")
              : (partialContext ?? "Unknown")}
          </dd>
        </dl>
        {report.limitations.map((l, i) => (
          <p key={i}>{l.message}</p>
        ))}
      </details>
      {report.status === "unavailable" ? (
        <div role="alert" className="alert">
          {report.gaps.map((g, i) => (
            <p key={i}>{gapText(g)}</p>
          ))}
        </div>
      ) : (
        <ResultTable
          report={report}
          catalog={catalog}
          pack={pack?.manifest.digest === req.packDigest ? pack : null}
        />
      )}
    </>
  );
}

export function Statistics(props: Props) {
  const [basis, setBasis] = useState<Basis>(
    props.source.kind === "demo" ? "calculatedComponents" : "observedFinal",
  );
  const [demoPack, setDemoPack] = useState<Inspection | null>(null);
  const [evidenceError, setEvidenceError] = useState("");
  useEffect(() => {
    if (props.source.kind !== "demo") return;
    let current = true;
    void invoke<Inspection>("stat_demo_pack")
      .then((p) => {
        if (current) setDemoPack(p);
      })
      .catch((e) => {
        if (current) setEvidenceError(failure(e).message);
      });
    return () => {
      current = false;
    };
  }, [props.source.kind]);
  return (
    <div className="stats-view">
      {evidenceError && (
        <p role="alert" className="alert">
          Source details unavailable · {evidenceError}
        </p>
      )}
      <div className="stats-controls">
        <div
          role="group"
          aria-label="Calculation basis"
          className="basis-switch"
        >
          {(["observedFinal", "calculatedComponents"] as const).map((x) => (
            <button
              key={x}
              type="button"
              aria-pressed={x === basis}
              onClick={() => setBasis(x)}
            >
              {x === "observedFinal"
                ? "Observed final"
                : "Calculated components"}
            </button>
          ))}
        </div>
        <span className="basis-help">
          {basis === "observedFinal"
            ? "Saved sheet readings"
            : "Difference = calculated − observed"}
        </span>
      </div>
      {props.catalog.length ? (
        <Calculation
          key={basis}
          {...props}
          basis={basis}
          pack={props.source.kind === "demo" ? demoPack : props.source.pack}
        />
      ) : (
        <p className="hint">Waiting for statistic definitions.</p>
      )}
    </div>
  );
}
