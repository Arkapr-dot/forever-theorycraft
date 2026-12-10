//! Input binding for the desktop. Only the stat engine computes result values.
use super::{Error, Profile, Result, Store, check_head};
use forever_data::{Build, ValidatedPack, decode, load_validated};
use forever_engine::calculation::{self, Request};
use serde::Deserialize;
use uuid::Uuid;

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Basis {
    ObservedFinal,
    CalculatedComponents,
}
impl Basis {
    fn id(self) -> &'static str {
        match self {
            Self::ObservedFinal => "observedFinal",
            Self::CalculatedComponents => "calculatedComponents",
        }
    }
}

impl Error {
    pub(super) fn selection_changed() -> Self {
        Self::new(
            "selectionChanged",
            "The saved revision or active pack has changed. Reload the selected inputs.",
        )
    }
}

fn response(request: &Request, profile: &Profile, pack: &ValidatedPack) -> Result<String> {
    let result = calculation::calculate(request, &profile.revision_id, &profile.document, pack);
    serde_json::to_string(&result).map_err(|e| Error::new("calculation", e.to_string()))
}

impl Store {
    pub fn check_stat_selection(&self, id: Uuid, revision: Uuid, digest: &str) -> Result<()> {
        check_head(&self.connect()?, id, Some(revision)).map_err(|e| {
            if e.kind == "conflict" {
                Error::selection_changed()
            } else {
                e
            }
        })?;
        if self.active_digest()?.as_deref() != Some(digest) {
            return Err(Error::selection_changed());
        }
        Ok(())
    }

    pub fn calculate_character_stats(
        &self,
        id: Uuid,
        revision: Uuid,
        digest: &str,
        basis: Basis,
    ) -> Result<String> {
        // open() reads the immutable head and checks the stored document hash.
        let profile = self.open(id)?;
        if profile.revision_id != revision.to_string() {
            return Err(Error::selection_changed());
        }
        let pack = self.selected_pack(digest)?;
        let context = &profile.document.context;
        let observed_build = match (&context.game_build, &context.region, &context.locale) {
            (Some(version), Some(region), Some(locale))
                if [version, region, locale]
                    .iter()
                    .all(|s| !s.trim().is_empty()) =>
            {
                Some(Build {
                    product: "wowf".into(),
                    version: version.clone(),
                    region: region.clone(),
                    locale: locale.clone(),
                    hotfix: context.hotfix.clone(),
                })
            }
            _ => None,
        };
        let request = Request {
            schema_version: calculation::SCHEMA_VERSION,
            statistic: Some("characterStats".into()),
            basis: Some(basis.id().into()),
            cast: None,
            character_revision_id: profile.revision_id.clone(),
            pack_digest: pack.pack().manifest.digest.clone(),
            observed_build,
            components: profile.document.components.clone(),
        };
        let result = response(&request, &profile, &pack)?;
        self.check_stat_selection(id, revision, digest)?;
        Ok(result)
    }
}

fn demo_pack() -> Result<ValidatedPack> {
    load_validated(include_bytes!(
        "../../../examples/stat-composition/pack.json"
    ))
    .map_err(|message| Error::new("fixture", message))
}

pub fn demo_inspection() -> Result<forever_data::Inspection> {
    Ok(forever_data::inspect(demo_pack()?.pack()))
}

/// Deliberately has no Store or user-input arguments other than the basis.
pub fn calculate_demo(basis: Basis) -> Result<String> {
    let invalid = |e| Error::new("fixture", e);
    let profile: Profile = decode(include_bytes!(
        "../../../examples/stat-composition/profile.json"
    ))
    .map_err(invalid)?;
    let pack = demo_pack()?;
    let mut request: Request = decode(include_bytes!(
        "../../../examples/stat-composition/request.json"
    ))
    .map_err(invalid)?;
    if pack.pack().manifest.build.product != "synthetic"
        || request.observed_build.as_ref() != Some(&pack.pack().manifest.build)
    {
        return Err(Error::new(
            "fixture",
            "The demonstration requires a matching synthetic build.",
        ));
    }
    request.basis = Some(basis.id().into());
    response(&request, &profile, &pack)
}
