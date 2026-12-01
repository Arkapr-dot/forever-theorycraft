//! Reads the public Blizzard version index as inert UTF-8. Only selected build identifiers leave staging.
use crate::{validate::require, *};
use serde::Deserialize;
use serde_json::json;
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Recipe {
    pub source_sha256: String,
    pub verified_on: String,
    pub build: Build,
    pub pack_version: String,
}
pub fn ingest_versions(recipe: Recipe, raw: &[u8]) -> Result<Pack> {
    require(
        raw.len() <= MAX_BYTES && sha256(raw) == recipe.source_sha256,
        "version-index bytes do not match the reviewed SHA-256",
    )?;
    require(
        recipe.build.product == "wowf"
            && recipe.build.locale == "und"
            && recipe.build.hotfix.is_none(),
        "version index supplies only locale-neutral wowf build identity and no hotfix state",
    )?;
    let text = std::str::from_utf8(raw).map_err(|_| "version index must be UTF-8")?;
    let mut lines = text.lines();
    require(
        lines.next()
            == Some(
                "Region!STRING:0|BuildConfig!HEX:16|CDNConfig!HEX:16|KeyRing!HEX:16|BuildId!DEC:4|VersionsName!String:0|ProductConfig!HEX:16",
            ),
        "unknown version-index layout",
    )?;
    let sequence = lines
        .next()
        .and_then(|l| l.strip_prefix("## seqn = "))
        .and_then(|n| n.parse::<u32>().ok())
        .ok_or("missing sequence")?;
    let mut seen = std::collections::BTreeSet::new();
    let mut selected = None;
    for line in lines {
        let row: Vec<_> = line.split('|').collect();
        require(
            row.len() == 7 && !row[0].is_empty() && seen.insert(row[0]),
            "malformed row or duplicate region",
        )?;
        if row[0] == recipe.build.region {
            require(
                row[5] == recipe.build.version && row[5].split('.').next_back() == Some(row[4]),
                "selected build ID/version mismatch",
            )?;
            selected = Some((row[1], row[2]));
        }
    }
    let (build_config, cdn_config) = selected.ok_or("selected region absent")?;
    let source = "blizzard-versions";
    let evidence = "advertised-build";
    let region = recipe.build.region.clone();
    let record = Record {
        id: "build-index".into(),
        kind: Kind::BuildIndex,
        external: vec![ExternalKey {
            source: source.into(),
            table: "versions".into(),
            key: region.clone(),
        }],
        fields: [
            ("sequence", json!(sequence)),
            ("buildConfig", json!(build_config)),
            ("cdnConfig", json!(cdn_config)),
        ]
        .into_iter()
        .map(|(key, value)| {
            (
                key.into(),
                Claim::Known {
                    value,
                    evidence: vec![evidence.into()],
                },
            )
        })
        .collect(),
    };
    let index_source = Source {
        id: source.into(),
        location: "https://us.version.battle.net/v2/products/wowf/versions".into(),
        revision: recipe.source_sha256,
        family: "blizzard-product-index".into(),
        parents: vec![],
        rights: Rights {
            usage: Usage::Distributable,
            basis: concat!(
                "Original bibliographic record of public product and configuration identifiers. ",
                "Source bytes, database rows, artwork and game text are excluded."
            )
            .into(),
            attribution: "Blizzard Entertainment, public Battle.net wowf product index.".into(),
        },
    };
    let advertisement = Evidence {
        id: evidence.into(),
        source: source.into(),
        build: Some(recipe.build.clone()),
        locator: format!("versions region={region}, sequence={sequence}"),
        method: "Matched the product endpoint, region, four-part version and numeric build ID against pinned bytes.".into(),
        method_version: "battle-net-versions-1".into(),
        verified_on: recipe.verified_on,
        conditions: "Public regional version index. Locale-independent advertisement.".into(),
        limitations: vec!["The version index supplies no character rows or server hotfix identity.".into()],
        related: vec![],
        conflicts: vec![],
        tests: vec!["versions_input_contract".into()],
        origin: Origin::OfficiallyDocumented { section: "Regional product version advertisement".into() },
    };
    generate(Dataset {
        schema: SCHEMA,
        pack_version: recipe.pack_version,
        build: recipe.build,
        scope: None,
        observed_scope: None,
        sources: vec![index_source],
        evidence: vec![advertisement],
        records: vec![record],
        dependencies: vec![],
        fixtures: vec![],
        limitations: vec!["Build identity only. Race/class/level, ability ranks and talent legality have no reviewed records in this pack.".into()],
    })
}
