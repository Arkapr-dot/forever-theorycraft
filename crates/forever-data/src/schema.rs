use crate::Kind::{self, *};

#[derive(Clone, Copy)]
pub(crate) enum Form {
    Text,
    Count,
    Positive,
    Flag,
    Decimal,
    Ratio,
    Steps,
    Verification,
    Hash32,
    DirectKind,
    Ref(Kind),
    Refs(Kind),
}
use Form::*;
pub(crate) fn fields(kind: Kind) -> &'static [(&'static str, Form)] {
    match kind {
        BuildIndex => &[
            ("sequence", Count),
            ("buildConfig", Hash32),
            ("cdnConfig", Hash32),
        ],
        Race | Class => &[("name", Text)],
        Level => &[("level", Positive)],
        Playability => &[
            ("race", Ref(Race)),
            ("class", Ref(Class)),
            ("level", Ref(Level)),
            ("allowed", Flag),
        ],
        BaseStat => &[
            ("scope", Ref(Playability)),
            ("stat", Text),
            ("value", Decimal),
            ("unit", Text),
        ],
        // Build and hotfix applicability are inherited from the pack. Each
        // known claim must cite evidence scoped to that same full build.
        StatConversion => &[
            ("inputStat", Text),
            ("outputStat", Text),
            ("race", Text),
            ("class", Text),
            ("level", Positive),
            ("coefficient", Ratio),
            ("inputUnit", Text),
            ("outputUnit", Text),
            ("formulaVersion", Text),
            ("verification", Verification),
            ("limitations", Text),
        ],
        StatFormula => &[
            ("stat", Text),
            ("base", Ref(BaseStat)),
            ("steps", Steps),
            ("formulaVersion", Text),
            ("verification", Verification),
            ("limitations", Text),
        ],
        Ability => &[("class", Ref(Class)), ("name", Text)],
        AbilityRank => &[("ability", Ref(Ability)), ("rank", Positive)],
        Effect => &[
            ("rank", Ref(AbilityRank)),
            ("index", Count),
            ("kind", DirectKind),
            ("value", Decimal),
            ("unit", Text),
        ],
        DamageFormula => &[
            ("effect", Ref(Effect)),
            ("scope", Ref(Playability)),
            ("target", Text),
            ("school", Text),
            ("coefficient", Ratio),
            ("coefficientUnit", Text),
            ("resourceCost", Decimal),
            ("resourceUnit", Text),
            ("baseMinimum", Decimal),
            ("baseMaximum", Decimal),
            ("distribution", Text),
            ("castTime", Decimal),
            ("castTimeUnit", Text),
            ("formulaVersion", Text),
            ("rounding", Text),
            ("verification", Verification),
            ("limitations", Text),
        ],
        DisplayedRange => &[
            ("effect", Ref(Effect)),
            ("minimum", Count),
            ("maximum", Count),
            ("unit", Text),
        ],
        Tree => &[("class", Ref(Class)), ("name", Text), ("nodes", Refs(Node))],
        Tier => &[
            ("tree", Ref(Tree)),
            ("index", Count),
            ("pointsInTree", Count),
            ("counting", Text),
        ],
        Node => &[
            ("tree", Ref(Tree)),
            ("tier", Ref(Tier)),
            ("name", Text),
            ("maxRank", Positive),
            ("requiresRanks", Refs(TalentRank)),
            ("excludes", Refs(Node)),
        ],
        TalentRank => &[("node", Ref(Node)), ("rank", Positive), ("cost", Count)],
        Budget => &[
            ("class", Ref(Class)),
            ("level", Ref(Level)),
            ("trees", Refs(Tree)),
            ("points", Count),
            ("shared", Flag),
        ],
    }
}
// The range formula adds claims without changing the schema-1 fixed-spell packs.
pub(crate) fn optional(kind: Kind, field: &str) -> bool {
    kind == DamageFormula
        && matches!(
            field,
            "baseMinimum" | "baseMaximum" | "distribution" | "castTime" | "castTimeUnit"
        )
}

pub(crate) fn server_rule(kind: Kind, field: &str) -> bool {
    matches!(
        (kind, field),
        (Playability, "allowed")
            | (Budget, "shared" | "points" | "trees")
            | (Tier, "pointsInTree" | "counting")
            | (Node, "requiresRanks" | "excludes")
            | (TalentRank, "cost")
    )
}
