use crate::StatGroup::{self, *};

#[derive(Clone, Copy, serde::Serialize)]
pub struct Stat {
    pub id: &'static str,
    pub label: &'static str,
    pub group: StatGroup,
    pub unit: &'static str,
}

// Only unambiguous sheet labels have mappings. Target hit chance and health
// regeneration can be read when explicitly supplied but have no model here.
macro_rules! catalog {
    ($(($id:literal, $label:literal, $group:ident, $unit:literal)),+ $(,)?) => {
        pub const STATS: &[Stat] = &[$(Stat { id:$id, label:$label, group:$group, unit:$unit }),+];
    }
}
catalog![
    ("strength", "Strength", Attributes, "points"),
    ("agility", "Agility", Attributes, "points"),
    ("stamina", "Stamina", Attributes, "points"),
    ("intellect", "Intellect", Attributes, "points"),
    ("spirit", "Spirit", Attributes, "points"),
    ("maximumHealth", "Maximum health", Resources, "points"),
    ("maximumMana", "Maximum mana", Resources, "points"),
    (
        "healthRegen",
        "Health regeneration",
        Resources,
        "healthPerSecond"
    ),
    ("manaRegen", "Mana regeneration", Resources, "manaPerSecond"),
    (
        "manaRegenWhileCasting",
        "Mana regeneration while casting",
        Resources,
        "manaPerSecond"
    ),
    (
        "spiritManaRegen",
        "Spirit mana regeneration",
        Resources,
        "manaPerSecond"
    ),
    (
        "independentManaRegen",
        "Independent mana regeneration",
        Resources,
        "manaPerSecond"
    ),
    (
        "spellCritChance",
        "Spell critical strike",
        Offense,
        "basisPoints"
    ),
    (
        "intellectSpellCritContribution",
        "Intellect spell crit contribution",
        Offense,
        "basisPoints"
    ),
    ("spellHitChance", "Spell hit chance", Offense, "basisPoints"),
    ("spellHitBonus", "Spell hit bonus", Offense, "basisPoints"),
    ("spellPower", "Spell power", Offense, "points"),
    ("arcaneSpellPower", "Arcane spell power", Offense, "points"),
    ("fireSpellPower", "Fire spell power", Offense, "points"),
    ("frostSpellPower", "Frost spell power", Offense, "points"),
    ("holySpellPower", "Holy spell power", Offense, "points"),
    ("natureSpellPower", "Nature spell power", Offense, "points"),
    ("shadowSpellPower", "Shadow spell power", Offense, "points"),
    ("armor", "Armor", Defense, "points"),
    ("dodge", "Dodge", Defense, "basisPoints"),
    ("arcaneResistance", "Arcane resistance", Defense, "points"),
    ("fireResistance", "Fire resistance", Defense, "points"),
    ("frostResistance", "Frost resistance", Defense, "points"),
    ("natureResistance", "Nature resistance", Defense, "points"),
    ("shadowResistance", "Shadow resistance", Defense, "points"),
];
pub(super) fn find(id: &str) -> Option<Stat> {
    STATS.iter().copied().find(|stat| stat.id == id)
}
