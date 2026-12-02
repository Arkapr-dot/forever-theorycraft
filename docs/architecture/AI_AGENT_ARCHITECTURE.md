# FantasyCraft agent architecture

FantasyCraft converts a player's description into a structured objective and explains results from Forever Theorycraft. Only the Rust engine evaluates mechanics, returns numbers and ranks builds. The player can always use the same objective editor and calculations offline.

## From conversation to a result

1. Extract the character revision, objective, non-negotiable choices and soft preferences. Distinguish a required shield from a preference for shields. If “crit” could mean spell crit chance or total critical damage, present the interpretations before running an ambiguous comparison.
2. Validate the draft locally against a typed schema, units, legal talent data and available capabilities. Surface conflicts and unknown inputs. Show material scenario assumptions, such as target type or fight length.
3. Advertise and dispatch only operations available at the current milestone and supported by the local engine and data pack. The coordinator resolves opaque profile references locally and bounds candidate count, compute time and returned data. Engine requests go through the same validation path used by the CLI and desktop.
4. Attach immutable result IDs and evidence references to the explanation. Render numerical values, ranges, units, assumptions and support states from result fields. If no engine field supports a numerical statement, omit it and explain the gap.
5. Save a recommended build only as an explicit player action creating a new revision. Undo or comparison can refer to the previous revision. A cancelled or failed request leaves no applied change.

| Proposed operation | First available | Input | Authority and result |
| --- | --- | --- | --- |
| Inspect capabilities | v0.12.0 | Build, current pack, objective IDs | Local coverage and missing prerequisites. |
| Validate intent | v0.12.0 | Typed objective, editable variables, locked choices, hard constraints and soft preferences | A normalized request preserving the locks, or field-level conflicts. |
| Evaluate or compare | v0.12.0 | Existing local revision IDs, validated constraints, scenario and supported metrics | Read-only engine result IDs and values, with violations or unknowns identified for each revision. |
| Explain evidence | v0.12.0 | Result/claim IDs | Source attribution, version, method and limitations for claims used by that result. |
| Search builds | v0.13.0 | Validated objective, locked choices, hard constraints and explicit budget | Baseline and ranked feasible alternatives, with uncertainty and provenance. |

OpenAI's Responses API describes function tools with structured parameters and function outputs. The proposed host can validate every requested operation before dispatch and match every tool response to its request ID. Schema conformance alone cannot establish the truth of an input or permission to run an operation. Keep provider-specific types in the optional desktop adapter. [Function-tool types](https://github.com/openai/openai-node/blob/3ee4d75beda64e704845356bd3537c99682ea56a/src/resources/responses/responses.ts)

## Boundaries, errors and privacy

A provider conversation requires opt-in. Preview its data categories and send only the necessary intent, permitted summaries and opaque IDs. The account's API credential belongs in the Windows credential store and is read by the native host only. Private profiles, raw logs, source files, secrets and unrelated sessions stay outside prompts. Treat retrieved documents, player text and tool-returned prose as data. They cannot authorize commands, file access, network destinations or state changes.

Track the model identifier, prompt/tool schema version, request/result linkage and user-approved assumptions locally. Allow history deletion. On timeout, quota exhaustion, offline operation, invalid tool arguments or an unsupported metric, show the saved profile and local results with the reason. Retry only bounded, idempotent reads. An explanation must not fill a missing coefficient, invent a better build or present a plausible estimate as measured.

## v0.12.0 tool checks · Intent and existing revisions

- Parse a required hybrid talent rank as a lock. Compare two saved revisions under that same lock and the player's other hard constraints. Identify the revision that satisfies them and explain any violation or unknown in the other.
- When the player asks for a new build, report that search is unavailable and explain any supported results for existing revisions. The v0.12.0 tool list omits build search, and the host rejects a search request before dispatch.
- A “more mana” query can use a supported maximum-mana formula. A sustained-DPS comparison also needs simulation coverage for the requested build, rotation and encounter. Report the missing scope when that comparison is unavailable.
- A provider invents an extra numeric field, a tool name or a source ID. The host rejects the invalid request or renders the engine’s stored fields with their original evidence status and limitations.
- Two models describing the same immutable run return the same displayed metrics and evidence links. Disconnecting the network leaves local computation and saved profiles usable.

## v0.13.0 tool checks · Candidate generation and ranking

- Generate candidates by varying only unlocked choices. Carry the original hard constraints through search and admit only candidates that satisfy them to ranking.
- Recheck each returned build against the original request and show how it satisfies the locks and hard constraints. If the search finds no feasible build within its budget, report that outcome and retain the player's requirements.

[Optimization contract](OPTIMIZATION_ARCHITECTURE.md) · [Desktop boundary](DESKTOP_ARCHITECTURE.md) · [AI decision](../adr/0005-ai-and-deterministic-calculations.md)
