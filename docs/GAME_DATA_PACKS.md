# Game data packs

The v0.2.0 Game Data Infrastructure is accepted for offline ingestion, validation, comparison and pack management. The observation pack covers **Troll / WARLOCK / level 28**, product **wowf**, build **1.60.1.71139**. It contains eight records, four source entries from one collection family, three external evidence records and zero allocation fixtures. The separate US build-index pack contains one regional identity record. The six outstanding game-backed allocation cases are a v0.9.0 talent requirement. [Milestone criteria](../ROADMAP.md#v090--talent-calculator--talent-modifiers) · [Source and rights ledger](research/V02_SOURCE_VALIDATION.md)

## Infrastructure acceptance evidence

The RCR-002 review recomputed the SHA-256 of each checked-in pack’s canonical `data` payload. Both matched their manifests and the digests below. The data, Rust crates, desktop pack paths, smoke script and Character Builder workflow on merged main `2808d5c` match the versions exercised at `cc8cd4c`. All three jobs passed, including installation and offline activation on Windows. [Reviewed CI run](https://github.com/Arkapr-dot/forever-theorycraft/actions/runs/46718839974) · [v0.2.0 criteria](../ROADMAP.md#v020--game-data-infrastructure)

| What was verified | Evidence |
| --- | --- |
| Repeatable ingestion and build identity | The CLI round trip checks the shipped observation bytes and preserves a different existing output. The two source adapters check digests and reject incompatible identity or layout. [Pack and CLI checks](../crates/forever-data/tests/packs.rs) |
| Validation, provenance and limited coverage | Wrong digests, unsupported schemas, duplicate IDs and invalid joins are rejected. Rights, lineage and conflicting claims remain inspectable. Synthetic talent cases exercise coverage diagnostics and cannot activate as real data. [Schema and evidence checks](../crates/forever-data/tests/synthetic.rs) · [Rust CI](https://github.com/Arkapr-dot/forever-theorycraft/actions/runs/46718839974/job/142898334180) |
| Semantic change detection | A changed field or its evidence invalidates dependent records and fixtures through old and new graph edges. Tests retain unrelated records for replay. [Semantic diff checks](../crates/forever-data/tests/synthetic.rs) |
| Offline activation and previous-pack retention | Storage checks exercise invalid candidates, stale previews, rollback and recovery after interruption. The installed Windows app previews and activates the bundled pack and reopens a profile with a different build. [Storage checks](../crates/forever-storage/tests/packs.rs) · [Smoke script](../scripts/windows-smoke.ps1) · [Installed Windows CI](https://github.com/Arkapr-dot/forever-theorycraft/actions/runs/46718839974/job/142900860101) |

These checks establish software behavior. The game-backed scope is limited to the facts and sources in each pack. Talent legality and the Shadow Bolt damage formula remain unresolved. Engine evaluation and initial stat work can use the current packs and synthetic software fixtures. The Research Toolkit is optional. [Evidence limits](research/V02_SOURCE_VALIDATION.md#talent-evidence-and-continuation)

## Inspect and activate on Windows

Open **Character Builder → Game data → Preview included pack**. Review the build, selected records, sources, evidence and gaps. **Activate pack** saves that exact digest in the local library. **Open a local pack** reads a selected JSON file for the same review. **Previously activated packs** lets you switch back. Loading, inspecting and switching work offline. A local file's verified digest identifies its contents. Source ownership and the accuracy of its declarations still require review.

Every sheet keeps the build text the player entered. While editing, the app reports a differing or unknown build. A match compares the exact product/version string with the observed version and leaves region, hotfix and scope to the evidence. The SQLite pack library is `data-packs.sqlite3`, next to `characters.sqlite3`. One transaction retains the immutable payload and switches the active pointer after verifying the previewed digest and expected current pack. A rejected or interrupted transaction preserves the previous committed state. Pack activation has no character write path. [Character storage and backup](DESKTOP_CHARACTER_BUILDER.md)

## Schema 1

The normalized dataset carries `schema`, `packVersion`, `build`, `observedScope`, optional hybrid `scope`, sources, evidence, records, dependencies, fixtures and limitations. A pack wraps it in `{manifest, data}`. The manifest repeats build, pack version, declared scopes when present, inventory counts and a SHA-256 digest. The digest covers the canonical compact UTF-8 serialization of **data**. The build comprises product, four-part version, region, locale and a nullable hotfix. An unreported region and an unknown hotfix preserve distinct uncertainties. The immutable library identity combines the entire build context and the pack version. Bump pack version when changing facts, scope, rights or evidence within that context.

| Record | Typed fields and interpretation |
| --- | --- |
| BuildIndex | Regional sequence and two configuration identifiers. |
| Race, Class, Level, Playability | Stable race/class IDs, numeric level, and the scoped claim that the combination is playable. |
| BaseStat | Scope, stat, exact decimal string and unit. No real base-stat record is present in the initial pack. |
| StatConversion | Stable rule ID, input and output stat IDs, exact race/class/level, rational coefficient, input and output units, formula version, verification status and limitations. The rule inherits the full pack build, including region, locale and hotfix. |
| StatFormula | A stat ID, reference to its pre-modifier BaseStat, ordered typed steps, formula version, verification and limitations. The base supplies the unit and exact Playability scope. Each field retains a pack claim. [Operations and fixture](STAT_COMPOSITION.md) |
| Ability, AbilityRank | Class association, name, ability ID and positive rank. External spell or trainer identifiers belong to a source namespace. |
| Effect, DisplayedRange | Parent rank, effect index, kind, value and unit. Separate display endpoints reference an effect. The bundled range is one tooltip reading with known conditions. |
| DamageFormula | Direct-effect and Playability references, target, school, exact coefficient and unit, fixed resource cost and unit, rounding, formula version, verification and limitations. The range formula adds base endpoints, distribution and cast time with its unit. [Cast contract and fixture](SPELL_DAMAGE.md) |
| Tree, Tier | Class, member-node inventory, tree-relative tier, threshold and counting rule. The witness checker understands spending in lower tiers of the same tree. |
| Node, TalentRank | Owning tree and tier, cap, prerequisite rank IDs, exclusions, individual rank number and cost. A prerequisite can target a rank in a second tree. |
| Budget | Class, level, covered trees, point count and whether the pool is shared. |

Each field has a `known` value with evidence IDs, an `unknown` reason, or `conflicting` alternatives with their individual references. A known zero, false or empty exclusion list is an explicit evidence-backed assertion. A known external report can still receive an **unverified** diagnostic. Sources retain revision, URL or path, ancestry, family, rights basis, permitted use and attribution. Evidence retains its class, locator, applicable build, verification date, method/version, conditions, limitations, tests, related and conflicting evidence. The seven origin categories and their intended uses are described in the provenance contract. [Rust types](../crates/forever-data/src/model.rs) · [Field registry](../crates/forever-data/src/schema.rs) · [Provenance contract](architecture/MECHANICS_PROVENANCE.md)

Use stable project record IDs across pack versions. A source alias has the form `@source/table/key`. Ingestion resolves the alias to a typed internal reference, checks actual membership, rejects collisions and verifies prerequisite and declared dependency graphs. Source schemas, duplicate JSON object keys, duplicate identities, bad joins, malformed claims, changed raw hashes, incompatible evidence and non-distributable sources are rejected at their respective boundaries. Unavailable but optional facts can be encoded explicitly. The inspect report counts records by kind and lists field-specific gaps, unsupported scope and verification status. Talent readiness requires applicable primary evidence of all material rules plus the six replayable witnesses. Multiple ports of the same model cannot satisfy the evidence gate. Synthetic input can exercise the checker and remains ineligible for desktop activation.

### Stat conversion rules

The coefficient has an unsigned 64-bit integer `numerator` and a positive 32-bit integer `denominator`. It expresses output units per input unit. For `intellect-spell-crit/v1`, the stat IDs are `intellect` and `spellCritChance` and the units are `points` and `basisPoints`. Race and class claims match the saved sheet strings exactly. Each known field links to applicable build-scoped evidence through the existing claim format. The resolver accepts `verified` claims backed by official documentation or live verification, `provisional` claims, and `synthetic` claims in synthetic packs. Unresolved evidence conflicts block the calculation.

The existing v0.2.0 packs retain their original bytes and digests. They have no conversion rules, so the resolver returns a missing-rule gap. [Resolver contract](architecture/ENGINE_ARCHITECTURE.md#stat-input-resolution)

## Reproduce the reviewed observations

Run from the repository root with the pinned Rust toolchain. Stage public inputs outside the checkout. The adapter verifies the recorded SHA-256 values, source identity, schema, build, locale, CC BY declaration, selected row and observation context. It selects only approved fields. The following commands download inert data and run the project's own reader.

```sh
stage=$(mktemp -d)
rev=1fbd6d34ae32d6aa9489f33cd96384c10f67f929
url="https://raw.githubusercontent.com/JIVESCORP/eg-link-output-wowf/$rev/data/wowf/1.60.1.71139"
for name in character_stats.json rank_scan.enUS.json trainers.json; do
  curl --fail --silent --show-error "$url/$name" --output "$stage/$name" || exit 1
done
cargo run --locked -p forever-data -- ingest-observations data/recipes/wowf-warlock-71139.json \
  "$stage/character_stats.json" "$stage/rank_scan.enUS.json" "$stage/trainers.json" "$stage/observed.json"
cargo run --locked -p forever-data -- validate "$stage/observed.json"
cmp "$stage/observed.json" data/packs/wowf-warlock-71139.json
```

Expected manifest digest is `8eae61181506b68c3c4a76c38619d81c96ba805f2c5034e8254fa903faedde35`. The rank is 2. Source-specific range endpoints are 57 and 64. Effect table index, actual effect magnitude and spell ownership remain unknown. The reader's 19 spent talent points provide no level budget.

The separate official-index pack contains one regional identity record. The endpoint is mutable. Reproduction from a future live response requires that its bytes still match the pinned digest, or that a lawful copy of the exact prior response is available in private staging. The shipped pack remains independently verifiable after the index advances. A new snapshot needs a reviewed recipe and a new identity.

```sh
curl --fail --silent --show-error https://us.version.battle.net/v2/products/wowf/versions --output "$stage/versions"
cargo run --locked -p forever-data -- ingest-versions data/recipes/wowf-us-71139.json "$stage/versions" "$stage/index.json"
cargo run --locked -p forever-data -- validate "$stage/index.json"
cmp "$stage/index.json" data/packs/wowf-us-71139.json
```

Expected index manifest digest is `18cf3925aa27e2a59a551a2bf9c6894816ad426f3626a024f557c4af93c8a69d`. The two packs have different region/locale contexts. Comparing them demonstrates changes of coverage on the same game build. It does not show a historical patch changing combat.

## Ingest other reviewed records and compare snapshots

```sh
cargo run --locked -p forever-data -- ingest normalized.json new-pack.json
cargo run --locked -p forever-data -- validate new-pack.json
cargo run --locked -p forever-data -- diff old-pack.json new-pack.json
cargo test --locked -p forever-data -p forever-storage -p forever-engine
```

Separate private/raw input from normalized staging and distributable output. The generic `ingest` takes the schema-1 dataset without the manifest. It sorts unordered collections, preserves exact decimal strings, resolves references and generates a new manifest. File inputs and output packs are capped at 4 MiB. Output is published from a flushed temporary sibling. Repeating an identical output is safe and different existing bytes are preserved. A source declaring local-only or reference-only use must stay in research/staging.

The diff reports added, removed and modified record IDs plus individual field, metadata, source, evidence and fixture paths. Invalidation follows the old and new dependency graphs, including scope rules used by the witness checker. Altering evidence can invalidate a result without changing a field's stated value. Changing build context invalidates all scoped inputs. A narrowly changed field leaves unrelated records replayable. Store a new immutable pack, review its diff and activate it explicitly.

The six original synthetic test witnesses exercise a legal hybrid, over-budget allocation, rank overflow, missing prerequisite, insufficient tier spending and a fixed-total move that locks a retained upper talent. They are isolated under `crates/forever-data/tests`. The real pack has no fixtures to replay. Storage tests cover stale or malformed candidates, identity collision, rollback after an injected write failure, abrupt process exit, previous-pack selection and byte-preservation of an existing character database. The Windows installation test separately activates the bundled pack offline and reopens a character with a different build. [Synthetic expectations](../crates/forever-data/tests/fixtures/synthetic-witnesses.json) · [CI workflow](../.github/workflows/character-builder.yml)
