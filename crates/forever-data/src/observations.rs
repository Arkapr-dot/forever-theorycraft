//! A deliberately narrow adapter for three reviewed Efficient Games observation tables.
//! Select by source keys and reader conditions. Never distribute upstream tooltip prose.
use crate::{
    validate::{hex, require},
    wire::upstream,
    *,
};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Recipe {
    pub build: Build,
    pub pack_version: String,
    pub verified_on: String,
    pub revision: String,
    pub sheets_sha256: String,
    pub ranks_sha256: String,
    pub trainers_sha256: String,
}
const FAMILY: &str = "efficient-games-link";
const CREDIT: &str = "Efficient Games (https://efficient.games), CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/). Forever Theorycraft selected identifiers and numeric observations and normalized them into records.";
const RIGHTS: &str = "CC BY 4.0 for Efficient Games' original observations and compilation. Only referential identifiers and selected observed facts are included.";
fn source(recipe: &Recipe, id: &str, path: &str, digest: Option<&str>) -> Source {
    Source {
        id: id.into(),
        location: format!(
            "https://github.com/JIVESCORP/eg-link-output-wowf/blob/{}/{path}",
            recipe.revision
        ),
        revision: match digest {
            Some(hash) => format!("{}; sha256 {hash}", recipe.revision),
            None => recipe.revision.clone(),
        },
        family: FAMILY.into(),
        parents: if digest.is_some() {
            vec![FAMILY.into()]
        } else {
            vec![]
        },
        rights: Rights {
            usage: Usage::Distributable,
            basis: RIGHTS.into(),
            attribution: CREDIT.into(),
        },
    }
}
fn table(raw: &[u8], digest: &str, name: &str, recipe: &Recipe) -> Result<Value> {
    require(
        raw.len() <= MAX_BYTES && sha256(raw) == digest,
        format!("{name} source digest mismatch"),
    )?;
    let data = upstream(raw)?;
    let m = &data["meta"];
    require(
        m["schemaVersion"] == 1
            && m["dataset"] == name
            && m["product"] == recipe.build.product
            && m["clientBuild"] == recipe.build.version
            && m["license"] == "CC BY 4.0"
            && (name != "rank_scan" || m["locale"] == recipe.build.locale),
        format!("{name} source metadata mismatch"),
    )?;
    Ok(data)
}
fn evidence(
    recipe: &Recipe,
    id: &str,
    source: &str,
    locator: &str,
    conditions: String,
    limits: &str,
) -> Evidence {
    Evidence{id:id.into(),source:source.into(),build:Some(recipe.build.clone()),locator:locator.into(),
        method:"Read the selected entry as data, checked its identifiers and retained its stated observation conditions.".into(),
        method_version:"eg-wowf-observations-1".into(),verified_on:recipe.verified_on.clone(),conditions,
        limitations:vec![limits.into()],related:vec![],conflicts:vec![],tests:vec!["observation_pack_contract".into()],
        origin:Origin::ExternalImplementation{path:locator.into()}}
}
fn fact(value: Value, ev: &str) -> Claim {
    Claim::Known {
        value,
        evidence: vec![ev.into()],
    }
}
fn unknown(reason: &str) -> Claim {
    Claim::Unknown {
        reason: reason.into(),
        evidence: vec![],
    }
}
fn record(
    id: &str,
    kind: Kind,
    key: Option<(&str, &str, &str)>,
    fields: &[(&str, Claim)],
) -> Record {
    Record {
        id: id.into(),
        kind,
        external: key
            .into_iter()
            .map(|(s, t, k)| ExternalKey {
                source: s.into(),
                table: t.into(),
                key: k.into(),
            })
            .collect(),
        fields: fields
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect(),
    }
}
fn damage_range(text: &str) -> Result<(u32, u32)> {
    // One enUS hit range, one school, no trailing periodic component.
    let words: Vec<_> = text.split_whitespace().collect();
    let fail = "unrecognized enUS single-hit Shadow range";
    let [prefix @ .., low, "to", high, "Shadow", "damage."] = words.as_slice() else {
        return Err(fail.into());
    };
    require(
        !prefix.is_empty() && !prefix.iter().any(|w| w.bytes().any(|c| c.is_ascii_digit())),
        fail,
    )?;
    let lo = low.parse::<u32>().map_err(|_| fail)?;
    let hi = high.parse::<u32>().map_err(|_| fail)?;
    require(lo <= hi, fail)?;
    Ok((lo, hi))
}

pub fn ingest_observations(
    recipe: Recipe,
    sheets: &[u8],
    ranks: &[u8],
    trainers: &[u8],
) -> Result<Pack> {
    require(
        hex(&recipe.revision, 40)
            && recipe.build.product == "wowf"
            && recipe.build.locale == "enUS"
            && recipe.build.region == "unreported"
            && recipe.build.hotfix.is_none(),
        "unsupported observation context",
    )?;
    let chars = table(sheets, &recipe.sheets_sha256, "character_stats", &recipe)?;
    let spells = table(ranks, &recipe.ranks_sha256, "rank_scan", &recipe)?;
    let training = table(trainers, &recipe.trainers_sha256, "trainers", &recipe)?;
    let key = "Troll|WARLOCK|28";
    let sheet = &chars["stats"][key]["forms"]["0"];
    require(
        chars["stats"][key]["sources"] == 1
            && sheet["readings"] == 1
            && sheet["withAuras"] == 1
            && sheet["withTalents"] == 1,
        "selected character scope or reading conditions changed",
    )?;
    let list = spells["readings"]
        .as_array()
        .ok_or("missing rank readings")?;
    let mut found = list.iter().enumerate().filter(|(_, r)| {
        r["class"] == "WARLOCK"
            && r["level"] == 28
            && r["stats"]["spellDamage"]["6"] == 58
            && r["talentPoints"] == 19
    });
    let (index, reader) = found.next().ok_or("selected rank reader absent")?;
    require(
        found.next().is_none()
            && reader["statsAfter"].is_null()
            && reader["sources"] == 1
            && spells["listBuilds"][&recipe.build.version] == 1,
        "ambiguous or changed reader context",
    )?;
    let (low, high) = damage_range(
        reader["descriptions"]["695"]
            .as_str()
            .ok_or("missing spell reading")?,
    )?;
    let trainer = &training["trainers"]["459"];
    let service = &trainer["services"]["695"];
    require(
        service["spellId"] == 695 && service["name"] == "Shadow Bolt" && service["sources"] == 1,
        "trainer spell identity mismatch",
    )?;
    let rank = service["rankText"]
        .as_str()
        .and_then(|v| v.strip_prefix("Rank "))
        .and_then(|v| v.parse::<u32>().ok())
        .ok_or("no trainer rank")?;
    let seen = trainer["lastSeen"]
        .as_str()
        .ok_or("no trainer observation window")?;
    let folder = format!("data/wowf/{}", recipe.build.version);
    let sources = vec![
        source(&recipe, FAMILY, "README.md", None),
        source(
            &recipe,
            "sheets",
            &format!("{folder}/character_stats.json"),
            Some(&recipe.sheets_sha256),
        ),
        source(
            &recipe,
            "rank-reader",
            &format!("{folder}/rank_scan.enUS.json"),
            Some(&recipe.ranks_sha256),
        ),
        source(
            &recipe,
            "trainer",
            &format!("{folder}/trainers.json"),
            Some(&recipe.trainers_sha256),
        ),
    ];
    let sheet_claim = "observed-sheet";
    let trainer_claim = "observed-rank";
    let read_claim = "displayed-hit";
    let evidence = vec![
        evidence(
            &recipe, sheet_claim, "sheets", "stats[Troll|WARLOCK|28].forms[0]",
            "One character-sheet reading, unshifted, with auras and spent talents.".into(),
            "No character, individual capture date, equipment or aura breakdown is published.",
        ),
        evidence(
            &recipe, trainer_claim, "trainer", "trainers[459].services[695]",
            format!("The snapshot lists a trainer service with the rank label. Trainer last seen {seen}."),
            "The service has no individual capture date. A trainer list does not establish a player's learned spells.",
        ),
        evidence(
            &recipe, read_claim, "rank-reader", &format!("readings[{index}].descriptions[695]"),
            "enUS WARLOCK level 28, Shadow spell damage 58, 19 points spent. One reading, no reported change of stats during scan.".into(),
            concat!("Reader race and individual observation date unreported. The display is context-dependent. ",
                "Actual damage, coefficients and server resolution are unknown."),
        ),
    ];
    let play = "troll-warlock-28";
    let ability = "shadow-bolt";
    let rank_id = "shadow-bolt-id695";
    let effect = "id695-direct";
    let records = vec![
        record(
            "troll",
            Kind::Race,
            Some(("sheets", "race", "Troll")),
            &[("name", fact(json!("Troll"), sheet_claim))],
        ),
        record(
            "warlock",
            Kind::Class,
            Some(("sheets", "class", "WARLOCK")),
            &[("name", fact(json!("WARLOCK"), sheet_claim))],
        ),
        record(
            "level-28",
            Kind::Level,
            None,
            &[("level", fact(json!(28), sheet_claim))],
        ),
        record(
            play,
            Kind::Playability,
            Some(("sheets", "stats", key)),
            &[
                ("race", fact(json!("troll"), sheet_claim)),
                ("class", fact(json!("warlock"), sheet_claim)),
                ("level", fact(json!("level-28"), sheet_claim)),
                ("allowed", fact(json!(true), sheet_claim)),
            ],
        ),
        record(
            ability,
            Kind::Ability,
            None,
            &[
                (
                    "class",
                    unknown(
                        "The rank reader can query other classes. A learned-spell or class restriction record was not captured.",
                    ),
                ),
                ("name", fact(service["name"].clone(), trainer_claim)),
            ],
        ),
        record(
            rank_id,
            Kind::AbilityRank,
            Some(("trainer", "spellId", "695")),
            &[
                ("ability", fact(json!(ability), trainer_claim)),
                ("rank", fact(json!(rank), trainer_claim)),
            ],
        ),
        record(
            effect,
            Kind::Effect,
            None,
            &[
                ("rank", fact(json!(rank_id), read_claim)),
                (
                    "index",
                    unknown("A description does not expose a client effect index."),
                ),
                ("kind", fact(json!("directDamage"), read_claim)),
                ("value", unknown("No build-scoped server hit measurement.")),
                ("unit", fact(json!("damage points"), read_claim)),
            ],
        ),
        record(
            "id695-displayed",
            Kind::DisplayedRange,
            Some(("rank-reader", "descriptions", "695")),
            &[
                ("effect", fact(json!(effect), read_claim)),
                ("minimum", fact(json!(low), read_claim)),
                ("maximum", fact(json!(high), read_claim)),
                (
                    "unit",
                    fact(json!("displayed Shadow damage points"), read_claim),
                ),
            ],
        ),
    ];
    generate(Dataset {
        schema: SCHEMA,
        pack_version: recipe.pack_version,
        build: recipe.build,
        observed_scope: Some(ObservedScope{playability:play.into(), ability_rank:rank_id.into()}),
        scope: None,
        sources,
        evidence,
        records,
        fixtures: vec![],
        dependencies: vec![],
        limitations: vec![
            "No verified talent trees, shared point budget, costs, prerequisites, tier rules, exclusions or allocation witnesses. Talent Calculator readiness is blocked.".into(),
            "The sheet and spell reader share class and level. The source does not link them to the same player, race, region or hotfix snapshot.".into(),
            "Numeric ranges describe a particular client display. Base stats, actual hits and a damage formula are outside the evidence.".into(),
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reading_layout_preserves_only_one_ordered_numeric_range() {
        assert_eq!(
            damage_range("Example 0 to 4 Shadow damage.").unwrap(),
            (0, 4)
        );
        for text in [
            "Example 4 to 0 Shadow damage.",
            "Example 1 to 3 Fire damage.",
            "Example 4 to 8 Shadow damage. Extra effect.",
            "Example 2 events 3 to 5 Shadow damage.",
        ] {
            assert!(damage_range(text).is_err());
        }
        assert!(upstream(br#"{"context":0.5,"context":2}"#).is_err());
        assert_eq!(upstream(br#"{"context":0.5}"#).unwrap()["context"], 0.5);
    }
}
