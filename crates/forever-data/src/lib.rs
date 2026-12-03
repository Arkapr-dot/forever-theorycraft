//! Build-scoped facts, provenance, canonical packs and field-level semantic comparison.
pub mod composition;
mod coverage;
mod diff;
mod model;
pub mod observations;
mod schema;
mod validate;
pub mod versions;
mod wire;
mod witness;
pub use coverage::inspect;
pub use diff::{Diff, RecordChanges, compare};
pub use model::*;
pub use wire::{bytes, decode, sha256};

pub fn generate(mut data: Dataset) -> Result<Pack> {
    validate::normalize(&mut data)?;
    let manifest = Manifest {
        schema: SCHEMA,
        digest: sha256(&bytes(&data)?),
        build: data.build.clone(),
        pack_version: data.pack_version.clone(),
        records: data.records.len(),
        sources: data.sources.len(),
        evidence: data.evidence.len(),
        fixtures: data.fixtures.len(),
        observed_scope: data.observed_scope.clone(),
        talent_scope: data.scope.clone(),
    };
    let pack = Pack { manifest, data };
    validate::require(bytes(&pack)?.len() <= MAX_BYTES, "pack exceeds size limit")?;
    Ok(pack)
}
pub fn ingest(input: &[u8]) -> Result<Pack> {
    generate(decode(input)?)
}
pub fn load(input: &[u8]) -> Result<Pack> {
    Ok(load_validated(input)?.0)
}

pub fn load_validated(input: &[u8]) -> Result<ValidatedPack> {
    decode::<Pack>(input)?.try_into()
}

impl TryFrom<Pack> for ValidatedPack {
    type Error = String;

    fn try_from(claimed: Pack) -> Result<Self> {
        let checked = generate(claimed.data)?;
        validate::require(
            checked.manifest == claimed.manifest,
            "manifest identity, counts or SHA-256 mismatch",
        )?;
        Ok(Self(checked))
    }
}
pub fn compatibility(build: &Build, observed: Option<&str>) -> &'static str {
    match observed.map(str::trim).filter(|s| !s.is_empty()) {
        None => "unknown",
        Some(v) if build.product == "wowf" && v == build.version => "buildMatches",
        Some(_) => "buildDiffers",
    }
}
