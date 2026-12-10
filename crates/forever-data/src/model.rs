use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

pub const SCHEMA: u16 = 1;
pub const MAX_BYTES: usize = 4 * 1024 * 1024;
pub type Result<T> = std::result::Result<T, String>;

#[derive(Debug, Clone, Serialize, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Build {
    pub product: String,
    pub version: String,
    pub region: String,
    pub locale: String,
    /// None means no hotfix identity was observed. It never means "no hotfix".
    pub hotfix: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Source {
    pub id: String,
    pub location: String,
    pub revision: String,
    pub family: String,
    pub parents: Vec<String>,
    pub rights: Rights,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Rights {
    pub usage: Usage,
    pub basis: String,
    pub attribution: String,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Usage {
    ReferenceOnly,
    LocalOnly,
    Distributable,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Evidence {
    pub id: String,
    pub source: String,
    pub build: Option<Build>,
    pub locator: String,
    pub method: String,
    pub method_version: String,
    pub verified_on: String,
    pub conditions: String,
    pub limitations: Vec<String>,
    pub related: Vec<String>,
    pub conflicts: Vec<String>,
    pub tests: Vec<String>,
    pub origin: Origin,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(
    tag = "class",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Origin {
    OfficiallyDocumented {
        section: String,
    },
    ClientDerived {
        table: String,
        layout: String,
        row: String,
        field: String,
        unit: String,
        reader: String,
        content_sha256: String,
    },
    LiveGameVerified {
        observed_on: String,
        capture: String,
        outcome: String,
    },
    ExternalImplementation {
        path: String,
    },
    Estimated {
        assumption: String,
        bounds: String,
        expires: String,
    },
    ConflictingEvidence {
        discriminating_check: String,
    },
    Unknown {
        missing: String,
    },
}
impl Origin {
    pub fn label(&self) -> &'static str {
        match self {
            Self::OfficiallyDocumented { .. } => "officiallyDocumented",
            Self::ClientDerived { .. } => "clientDerived",
            Self::LiveGameVerified { .. } => "liveGameVerified",
            Self::ExternalImplementation { .. } => "externalImplementation",
            Self::Estimated { .. } => "estimated",
            Self::ConflictingEvidence { .. } => "conflictingEvidence",
            Self::Unknown { .. } => "unknown",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Alternative {
    pub value: Value,
    pub evidence: Vec<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "state", rename_all = "camelCase", deny_unknown_fields)]
pub enum Claim {
    Known {
        value: Value,
        evidence: Vec<String>,
    },
    Unknown {
        reason: String,
        evidence: Vec<String>,
    },
    Conflicting {
        reason: String,
        alternatives: Vec<Alternative>,
    },
}
impl Claim {
    pub fn value(&self) -> Option<&Value> {
        if let Self::Known { value, .. } = self {
            Some(value)
        } else {
            None
        }
    }
    pub fn evidence(&self) -> Vec<&str> {
        match self {
            Self::Known { evidence, .. } | Self::Unknown { evidence, .. } => {
                evidence.iter().map(String::as_str).collect()
            }
            Self::Conflicting { alternatives, .. } => alternatives
                .iter()
                .flat_map(|a| a.evidence.iter().map(String::as_str))
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    BuildIndex,
    Race,
    Class,
    Level,
    Playability,
    BaseStat,
    StatConversion,
    StatFormula,
    Ability,
    AbilityRank,
    Effect,
    DisplayedRange,
    DamageFormula,
    Tree,
    Tier,
    Node,
    TalentRank,
    Budget,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(deny_unknown_fields)]
pub struct ExternalKey {
    pub source: String,
    pub table: String,
    pub key: String,
}
impl ExternalKey {
    pub fn alias(&self) -> String {
        format!("@{}/{}/{}", self.source, self.table, self.key)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Record {
    pub id: String,
    pub kind: Kind,
    pub external: Vec<ExternalKey>,
    pub fields: BTreeMap<String, Claim>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ObservedScope {
    pub playability: String,
    pub ability_rank: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Scope {
    pub playability: String,
    pub ability_rank: String,
    pub budget: String,
    pub trees: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Case {
    LegalHybrid,
    OverBudget,
    OverRank,
    MissingPrerequisite,
    LockedTier,
    FixedTotalRespec,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Fixture {
    pub id: String,
    pub case: Case,
    pub allocation: BTreeMap<String, u32>,
    pub baseline: Option<BTreeMap<String, u32>>,
    pub evidence: Vec<String>,
    pub rules: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dependency {
    pub input: String,
    pub consumer: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Dataset {
    pub schema: u16,
    pub pack_version: String,
    pub build: Build,
    pub scope: Option<Scope>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_scope: Option<ObservedScope>,
    pub sources: Vec<Source>,
    pub evidence: Vec<Evidence>,
    pub records: Vec<Record>,
    pub dependencies: Vec<Dependency>,
    pub fixtures: Vec<Fixture>,
    pub limitations: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Manifest {
    pub schema: u16,
    pub digest: String,
    pub build: Build,
    pub pack_version: String,
    pub records: usize,
    pub sources: usize,
    pub evidence: usize,
    pub fixtures: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_scope: Option<ObservedScope>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub talent_scope: Option<Scope>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pack {
    pub manifest: Manifest,
    pub data: Dataset,
}

/// A canonical pack whose manifest and dataset have been checked together.
#[derive(Debug, Clone)]
pub struct ValidatedPack(pub(crate) Pack);

impl ValidatedPack {
    pub fn pack(&self) -> &Pack {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gap {
    pub field: String,
    pub status: String,
    pub reason: String,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Inspection {
    pub manifest: Manifest,
    pub scope: Option<Scope>,
    pub observed_scope: Option<ObservedScope>,
    pub records: Vec<Record>,
    pub sources: Vec<Source>,
    pub evidence: Vec<Evidence>,
    pub coverage: BTreeMap<Kind, usize>,
    pub gaps: Vec<Gap>,
    pub talent_ready: bool,
    pub limitations: Vec<String>,
}
