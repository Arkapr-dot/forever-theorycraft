# Character stat calculation interface v1

Run the synthetic level-1 Gnome Mage example from the repository root.

```sh
cd examples/stat-calculation
cargo run --locked --quiet -p forever-engine --bin forever-calc -- request.json profile.json pack.json
```

`forever-calc REQUEST.json PROFILE.json PACK.json` prints one JSON document. Exit `0` means a scalar result, a damage result or a completed statistics report, `2` means the request reached the engine and produced a gap, and `1` means an invocation, file or decoding/validation error. A spell range result with one or more metric gaps also exits 2 and preserves its available values. [Example files](../examples/stat-calculation/)

## Contract

The request carries `schemaVersion: 1`, the saved `characterRevisionId`, the selected pack's manifest `packDigest`, and the separately observed `observedBuild` for that revision. Build context includes product, version, region, locale and nullable hotfix. The original scalar request uses `statistic: "intellectSpellCritContribution"` and `basis: "observedFinal"`. Whole-sheet and individual stat requests also accept component inputs. Unknown selectors return explicit gaps. [Stat composition and comparison](STAT_COMPOSITION.md) [Example request](../examples/stat-calculation/request.json)

The profile file supplies its own `revisionId` and the existing schema-1 character `document`. The CLI also accepts the additional metadata on a stored profile. The pack goes through the v0.2.0 manifest and digest validator. A Rust caller passes the request, loaded revision ID, character and validated pack to `forever_engine::calculation::calculate` and can serialize the response in memory. The per-cast damage request uses the same entry point. [Spell damage request and example](SPELL_DAMAGE.md) [Shared interface](../crates/forever-engine/src/calculation.rs)

The response echoes the request and identifies the response schema. A calculated result carries its unit, formula ID and version, operands, contributions, rule and overall verification, and limitations with source identifiers. Field evidence IDs resolve in the exact pack's `data.evidence`. The original displayed decimal is preserved. Rational numerators and denominators are decimal strings so JSON clients retain every digit. An unavailable result carries `gaps[].code` and any nested `detail`, with no numerical value.

The fixture supplies `17.00` observed Intellect and a rate of `5/2` basis points per point. Its output includes the following fields. The fixture aura is already present in the sheet reading.

```json
{
  "status": "calculated",
  "formula": {"id": "intellect-spell-crit", "version": "v1"},
  "value": {"numerator": "85", "denominator": "2", "unit": "basisPoints"},
  "verification": "synthetic"
}
```

## Unknown hotfix

V1 uses V03-01's strict build check. Record a missing hotfix as JSON `null`. The resolver also treats the field-note labels `unknown` and `unreported` as missing. An otherwise eligible rule with either hotfix unknown returns `resolution / missingBuildContext`, including when both sides carry the same unknown label. This can prevent a useful provisional calculation even when every other observed build field matches. [Resolver](../crates/forever-engine/src/stat_inputs.rs)

**Recommendation for review.** Offer an explicit exploratory mode only for rules reviewed for use across an unknown hotfix. Require independently known, matching product, version, region and locale, compatible rule evidence and no known mismatch or conflict. Retain both hotfix values exactly as supplied, label the uncertainty in the trace and cap the result at provisional. Verified calculations keep the exact known-hotfix requirement. V1 exposes only the strict mode.
