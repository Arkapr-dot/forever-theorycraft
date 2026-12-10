use super::{
    COST_UNIT, Claims, DAMAGE_UNIT, DamageTrace, Gap, Metric, Number, Record, ScalingTrace,
    TIME_UNIT, add_damage, round,
};

type Amount<'a> = Result<Number, Gap<'a>>;

fn metric<'a>(result: Amount<'a>, unit: &'static str) -> Metric<'a> {
    match result {
        Ok(number) => Metric::Available(number.quantity(unit)),
        Err(gap) => Metric::Unavailable { gap },
    }
}

fn efficiency<'a>(expected: &Amount<'a>, denominator: &Amount<'a>, zero: Gap<'a>) -> Amount<'a> {
    let denominator = denominator.clone()?;
    if denominator == Number::ZERO {
        return Err(zero);
    }
    expected
        .clone()?
        .div(denominator)
        .ok_or(Gap::ArithmeticRange)
}

pub(super) fn calculate<'a>(
    claims: &Claims<'a>,
    rule: &'a Record,
    effect: &'a Record,
    rounding: &Result<&str, Gap<'a>>,
    scaling: &Result<(ScalingTrace<'a>, Number), Gap<'a>>,
    cost: Amount<'a>,
) -> DamageTrace<'a> {
    let base = |field| {
        claims.unit(effect, "unit", DAMAGE_UNIT)?;
        claims.decimal(rule, field)
    };
    let mut low = base("baseMinimum");
    let mut high = base("baseMaximum");
    if let (Ok(lo), Ok(hi)) = (&low, &high) {
        let order_gap = match hi.sub(*lo) {
            Some(width) if width.negative() => Some(Gap::ReversedDamageRange),
            None => Some(Gap::ArithmeticRange),
            _ => None,
        };
        if let Some(gap) = order_gap {
            low = Err(gap.clone());
            high = Err(gap);
        }
    }

    let endpoint = |base: &Amount<'a>| {
        let base = base.clone()?;
        let model = rounding.clone()?;
        let (_, bonus) = scaling.as_ref().map_err(Clone::clone)?;
        Ok(round(add_damage(base, *bonus)?, model))
    };
    let minimum = endpoint(&low);
    let maximum = endpoint(&high);
    let distribution = claims.text(rule, "distribution");
    let expected = (|| {
        let min = minimum.clone()?;
        let max = maximum.clone()?;
        let model = distribution.clone()?;
        if model != "uniformInteger" {
            return Err(Gap::UnsupportedDistribution(model));
        }
        let lo = low.clone()?;
        let hi = high.clone()?;
        if lo != lo.floor() || hi != hi.floor() {
            return Err(Gap::NonintegerUniformBounds);
        }
        // Integer base rolls stay one apart under an exact shift or a per-outcome floor.
        max.sub(min)
            .and_then(|width| width.mul(Number::ratio(1, 2).expect("one half")))
            .and_then(|half_width| min.add(half_width))
            .ok_or(Gap::ArithmeticRange)
    })();

    let time = claims
        .unit(rule, "castTimeUnit", TIME_UNIT)
        .and_then(|()| claims.decimal(rule, "castTime"));
    let dpm = efficiency(&expected, &cost, Gap::ZeroManaCost);
    let dpct = efficiency(&expected, &time, Gap::InstantCast);
    DamageTrace::Range {
        distribution: distribution.ok(),
        metrics: [
            ("baseMinimum", metric(low, DAMAGE_UNIT)),
            ("baseMaximum", metric(high, DAMAGE_UNIT)),
            ("minimumDamage", metric(minimum, DAMAGE_UNIT)),
            ("maximumDamage", metric(maximum, DAMAGE_UNIT)),
            ("expectedDamage", metric(expected, DAMAGE_UNIT)),
            ("castTime", metric(time, TIME_UNIT)),
            ("resourceCost", metric(cost, COST_UNIT)),
            ("damagePerMana", metric(dpm, "damagePerMana")),
            ("damagePerCastTime", metric(dpct, "damagePerCastSecond")),
        ]
        .into(),
    }
}
