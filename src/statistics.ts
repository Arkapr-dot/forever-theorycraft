import type { Build } from "./GameData";
import type { Group } from "./characters";

export type Basis = "observedFinal" | "calculatedComponents";
export interface Stat {
  id: string;
  label: string;
  group: Group;
  unit: string;
}
export interface Modifier {
  id: string;
  layer: "racial" | "equipment" | "talent" | "buff" | "debuff";
  kind: "flat" | "percent";
  unit: string;
  value: string | null;
  claim: string;
}
export interface Inventory {
  claim: string;
  entries: Modifier[];
}
export type Components = Record<string, Inventory>;
export interface Quantity {
  numerator: string;
  denominator: string;
  unit: string;
}
export interface Reading {
  displayed: string;
  displayedUnit: string;
  verification: string;
  value: Quantity;
}
export interface Gap {
  code: string;
  detail?: unknown;
}
type Comparison =
  | { status: "match" | "discrepancy"; observed: Reading; delta: Quantity }
  | { status: "unavailable"; gap: Gap };
type Trace = { after: Quantity } & (
  | { operation: "base"; record: string }
  | { operation: "observation"; reading: Reading }
  | {
      operation: "modifiers";
      layers: string[];
      stacking: string;
      inputs: Modifier[];
    }
  | {
      operation: "dependency";
      statistic: string;
      input: Quantity;
      step: {
        op: string;
        rate?: string;
        threshold?: string;
        below?: string;
        above?: string;
      };
    }
  | { operation: "intellectConversion"; input: Quantity; coefficient: Quantity }
  | { operation: "floor" }
);
export interface Available {
  status: "available";
  basis: "observed" | "derived" | "composed";
  value: Quantity;
  verification: string;
  formula: { id: string; version: string } | null;
  rule: string | null;
  ruleVerification: string | null;
  trace: Trace[];
  evidence: Record<string, string[]>;
  limitations: string[];
  comparison?: Comparison;
  inventoryClaim?: string;
}
export type StatResult =
  | Available
  | { status: "unavailable"; gap: Gap; observed?: Reading };
export type Report = {
  request: {
    characterRevisionId: string;
    packDigest: string;
    observedBuild: Build | null;
    basis: Basis;
  };
  limitations: { source: string; message: string }[];
} & (
  | { status: "statistics"; statistics: Record<string, StatResult> }
  | { status: "unavailable"; gaps: Gap[] }
);

export const label = (id: string) =>
  id.replace(/([a-z])([A-Z])/g, "$1 $2").replace(/^./, (c) => c.toUpperCase());
export const quantity = (q: Quantity) =>
  q.denominator === "1" ? q.numerator : q.numerator + "/" + q.denominator;
export const unitName = (id: string) =>
  ({
    basisPoints: "basis points",
    manaPerSecond: "mana/s",
    healthPerSecond: "health/s",
    basisPointsPerIntellectPoint: "basis points per Intellect",
  })[id] ?? id;
export function observed(row: StatResult): Reading | undefined {
  if (row.status === "unavailable") return row.observed;
  if (row.comparison && row.comparison.status !== "unavailable")
    return row.comparison.observed;
  const step = row.trace.find((s) => s.operation === "observation");
  return step?.reading;
}
export function gapText(gap: Gap): string {
  const d = gap.detail;
  if (d === undefined) return label(gap.code);
  if (d && typeof d === "object" && "code" in d && typeof d.code === "string")
    return gapText(d as Gap);
  if (d && typeof d === "object" && "statistic" in d && "cause" in d)
    return label(String(d.statistic)) + " → " + gapText(d.cause as Gap);
  const detail =
    typeof d === "string"
      ? d
      : Array.isArray(d)
        ? d.join(" → ")
        : JSON.stringify(d);
  return label(gap.code) + " · " + detail;
}
