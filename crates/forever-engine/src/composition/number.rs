//! Reduced, checked rational arithmetic. The symmetric i128 range lets
//! cancellation and flooring work for signed equipment and debuff values.
use crate::calculation::Quantity;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Number {
    n: i128,
    d: i128,
}

fn gcd(mut a: i128, mut b: i128) -> i128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a.abs()
}

impl Number {
    pub const ZERO: Self = Self::integer(0);
    pub const ONE: Self = Self::integer(1);
    pub const HUNDRED: Self = Self::integer(100);
    const fn integer(n: i128) -> Self {
        Self { n, d: 1 }
    }

    pub fn ratio(n: i128, d: i128) -> Option<Self> {
        if n == i128::MIN || d <= 0 {
            return None;
        }
        let g = gcd(n, d);
        Some(Self { n: n / g, d: d / g })
    }
    pub fn decimal(raw: &str) -> Option<Self> {
        let unsigned = raw.strip_prefix(['+', '-']).unwrap_or(raw);
        let (whole, fraction) = match unsigned.split_once('.') {
            Some((whole, fraction)) if !fraction.is_empty() => {
                (whole, fraction.trim_end_matches('0'))
            }
            Some(_) => return None,
            None => (unsigned, ""),
        };
        if whole.is_empty()
            || !whole
                .bytes()
                .chain(fraction.bytes())
                .all(|b| b.is_ascii_digit())
        {
            return None;
        }
        let d = 10i128.checked_pow(fraction.len().try_into().ok()?)?;
        let n = whole
            .bytes()
            .chain(fraction.bytes())
            .try_fold(0i128, |n, b| {
                n.checked_mul(10)?.checked_add(i128::from(b - b'0'))
            })?;
        Self::ratio(if raw.starts_with('-') { -n } else { n }, d)
    }
    pub fn add(self, b: Self) -> Option<Self> {
        let g = gcd(self.d, b.d);
        let (x, y) = (b.d / g, self.d / g);
        Self::ratio(
            self.n.checked_mul(x)?.checked_add(b.n.checked_mul(y)?)?,
            self.d.checked_mul(x)?,
        )
    }
    pub fn sub(self, b: Self) -> Option<Self> {
        self.add(Self { n: -b.n, ..b })
    }
    pub fn mul(self, b: Self) -> Option<Self> {
        let (g, h) = (gcd(self.n, b.d), gcd(b.n, self.d));
        Self::ratio(
            (self.n / g).checked_mul(b.n / h)?,
            (self.d / h).checked_mul(b.d / g)?,
        )
    }
    pub fn div(self, b: Self) -> Option<Self> {
        self.mul(Self::ratio(b.d * b.n.signum(), b.n.abs())?)
    }
    pub fn percent(self) -> Option<Self> {
        self.mul(Self { n: 1, d: 100 })
    }
    pub fn floor(self) -> Self {
        Self::integer(self.n.div_euclid(self.d))
    }
    pub fn negative(self) -> bool {
        self.n < 0
    }
    pub fn points(self) -> Option<u32> {
        (self.d == 1).then(|| self.n.try_into().ok()).flatten()
    }
    pub fn quantity(self, unit: &'static str) -> Quantity {
        Quantity {
            numerator: self.n.to_string(),
            denominator: self.d.to_string(),
            unit,
        }
    }
}
