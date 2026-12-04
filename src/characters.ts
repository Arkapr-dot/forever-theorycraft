import type { Components } from "./statResults";
import { invoke } from "@tauri-apps/api/core";

export const groups = [
  "attributes",
  "offense",
  "defense",
  "resources",
  "other",
] as const;
export type Group = (typeof groups)[number];
export const groupNames: Record<Group, string> = {
  attributes: "Attributes",
  offense: "Offense",
  defense: "Defense",
  resources: "Resources",
  other: "Other observations",
};
export interface Observation {
  label: string;
  group: Group;
  unit: string;
  value: string | null;
  basis: "observedFinal";
}
export interface ObservationContext {
  gameBuild: string | null;
  region?: string | null;
  locale?: string | null;
  hotfix?: string | null;
  observedOn: string | null;
  buffState: "unknown" | "unbuffed" | "buffed";
  activeBuffs: string | null;
  form: string | null;
  notes: string | null;
}
export interface Character {
  schemaVersion: 1;
  name: string;
  race: string | null;
  className: string | null;
  level: number | null;
  context: ObservationContext;
  observations: Observation[];
  components?: Components;
}
export type Draft = Omit<Character, "level"> & { level: string };
export interface Profile {
  id: string;
  revisionId: string;
  parentRevision: string | null;
  copiedFromRevision: string | null;
  createdMs: number;
  modifiedMs: number;
  document: Character;
}
export interface Summary {
  id: string;
  revisionId: string;
  name: string;
  race: string | null;
  className: string | null;
  level: number | null;
  modifiedMs: number;
}
export type Change =
  | {
      kind: "save";
      profileId: string;
      expectedRevision: string | null;
      document: Character;
    }
  | {
      kind: "duplicate";
      profileId: string;
      sourceId: string;
      expectedRevision: string;
    }
  | { kind: "delete"; profileId: string; expectedRevision: string };
export const library = {
  list: () => invoke<Summary[]>("list_characters"),
  open: (id: string) => invoke<Profile>("open_character", { id }),
  change: (requestId: string, change: Change) =>
    invoke<Profile | null>("change_character", {
      request: { requestId, change },
    }),
};

export function observation(
  group: Group,
  label = "",
  unit = "points",
): Observation {
  return { label, group, unit, value: null, basis: "observedFinal" };
}
export function blankDraft(): Draft {
  return {
    schemaVersion: 1,
    name: "",
    race: null,
    className: null,
    level: "",
    context: {
      gameBuild: null,
      observedOn: null,
      buffState: "unknown",
      activeBuffs: null,
      form: null,
      notes: null,
    },
    observations: [
      ...["Strength", "Agility", "Stamina", "Intellect", "Spirit"].map((name) =>
        observation("attributes", name),
      ),
      observation("offense", "Critical strike", "%"),
      observation("defense", "Armor"),
      observation("resources", "Maximum health"),
      observation("resources", "Maximum mana"),
    ],
  };
}
export function toDraft(doc: Character): Draft {
  return { ...doc, level: doc.level?.toString() ?? "" };
}
export function toCharacter(draft: Draft): Character {
  const name = draft.name.trim();
  if (!name) throw new Error("Enter a character name.");
  const level = draft.level === "" ? null : Number(draft.level);
  if (
    level !== null &&
    (!/^\d+$/.test(draft.level) ||
      !Number.isSafeInteger(level) ||
      level < 1 ||
      level > 4294967295)
  )
    throw new Error(
      "Enter a positive whole level that fits the profile format, or leave it unknown.",
    );
  const labels = new Set<string>();
  for (const row of draft.observations) {
    const label = row.label.trim().toLowerCase();
    if (!label || !row.unit.trim())
      throw new Error("Every observation needs a stat name and unit.");
    if (labels.has(label))
      throw new Error("Each stat name must be unique within the sheet.");
    labels.add(label);
    if (row.value !== null && !/^[+-]?\d+(?:\.\d+)?$/.test(row.value))
      throw new Error(
        "Enter a decimal value for " +
          row.label +
          " or leave it blank for unknown.",
      );
  }
  return { ...draft, name, level };
}
export function failure(reason: unknown): { kind: string; message: string } {
  if (
    reason &&
    typeof reason === "object" &&
    "message" in reason &&
    typeof reason.message === "string"
  )
    return {
      kind: "kind" in reason ? String(reason.kind) : "validation",
      message: reason.message,
    };
  return {
    kind: "storage",
    message:
      "The local desktop service could not complete this action. Retry in Forever Theorycraft.",
  };
}
