//! Manual character sheets and independent, evidence-scoped stat calculations.
use serde::{Deserialize, Serialize};

pub mod calculation;
pub mod composition;
pub mod damage;
pub mod spell_crit;
pub mod stat_inputs;

pub const CHARACTER_SCHEMA: u16 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Character {
    pub schema_version: u16,
    pub name: String,
    pub race: Option<String>,
    pub class_name: Option<String>,
    pub level: Option<u32>,
    pub context: ObservationContext,
    pub observations: Vec<Observation>,
    /// Optional manual effect inventories captured with this immutable revision.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub components: std::collections::BTreeMap<String, composition::Inventory>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ObservationContext {
    pub game_build: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hotfix: Option<String>,
    pub observed_on: Option<String>,
    pub buff_state: BuffState,
    pub active_buffs: Option<String>,
    pub form: Option<String>,
    pub notes: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BuffState {
    Unknown,
    Unbuffed,
    Buffed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Observation {
    pub label: String,
    pub group: StatGroup,
    pub unit: String,
    /// Original displayed decimal, including trailing zeros. None means unknown.
    pub value: Option<String>,
    pub basis: ObservationBasis,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StatGroup {
    Attributes,
    Offense,
    Defense,
    Resources,
    Other,
}

/// A sheet observation already includes the effects present in its context.
/// Component inventories are carried separately by the calculation request.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ObservationBasis {
    ObservedFinal,
}

fn valid_decimal(value: &str) -> bool {
    let unsigned = value.strip_prefix(['-', '+']).unwrap_or(value);
    let mut parts = unsigned.split('.');
    let whole = parts.next().unwrap_or_default();
    let fraction = parts.next();
    parts.next().is_none()
        && !whole.is_empty()
        && whole.bytes().all(|b| b.is_ascii_digit())
        && fraction.is_none_or(|f| !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit()))
}

impl Character {
    fn validate_context(&self) -> Result<(), String> {
        if self.schema_version != CHARACTER_SCHEMA {
            return Err("This character format requires a compatible application version.".into());
        }
        if self.name.trim().is_empty() {
            return Err("Enter a character name.".into());
        }
        if self.level == Some(0) {
            return Err("Enter a positive whole level or leave it unknown.".into());
        }
        if self.context.buff_state == BuffState::Unbuffed && self.context.active_buffs.is_some() {
            return Err("Change the buff state or clear the active buffs.".into());
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<(), String> {
        self.validate_context()?;
        let mut labels = std::collections::HashSet::new();
        for row in &self.observations {
            let label = row.label.trim();
            if label.is_empty() || row.unit.trim().is_empty() {
                return Err("Each observation needs a stat name and unit.".into());
            }
            if !labels.insert(label.to_lowercase()) {
                return Err(format!(
                    "The stat {label} occurs more than once in this sheet."
                ));
            }
            if row.value.as_deref().is_some_and(|v| !valid_decimal(v)) {
                return Err(format!(
                    "Enter a decimal value for {label}, or leave it unknown."
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn exact_observations_round_trip_without_assuming_game_rules() {
        let wire = json!({
            "schemaVersion": 1, "name": "Field notes", "race": null, "className": "Hybrid",
            "level": 147, "context": { "gameBuild": null, "observedOn": null,
                "buffState": "unknown", "activeBuffs": null, "form": null, "notes": null },
            "observations": [
                {"label":"Chance","group":"offense","unit":"%","value":"0.00","basis":"observedFinal"},
                {"label":"Reserve","group":"resources","unit":"points","value":null,"basis":"observedFinal"}]
        });
        let mut character: Character = serde_json::from_value(wire.clone()).unwrap();
        assert!(character.validate().is_ok());
        assert_eq!(serde_json::to_value(&character).unwrap(), wire);
        character.observations[0].value = Some("NaN".into());
        assert!(character.validate().is_err());
        character.observations[0].value = Some("-0.125".into());
        character.observations[1].label = " chance ".into();
        assert!(character.validate().is_err());
        let mut future = wire;
        future["observations"][0]["basis"] = json!("computed");
        assert!(serde_json::from_value::<Character>(future).is_err());
    }
}
