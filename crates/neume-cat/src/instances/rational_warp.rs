//! Positive rational time scales under composition.

use panproto_gat::ModelValue;

use crate::Group;

/// Canonical exact affine time-warp slope.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RationalWarp {
    numerator: i64,
    denominator: i64,
}

impl RationalWarp {
    /// Construct and reduce a positive rational slope.
    #[must_use]
    pub fn new(numerator: i64, denominator: i64) -> Self {
        assert!(numerator > 0 && denominator > 0);
        let divisor = gcd(numerator, denominator);
        Self {
            numerator: numerator / divisor,
            denominator: denominator / divisor,
        }
    }

    /// Reduced numerator.
    #[must_use]
    pub const fn numerator(self) -> i64 {
        self.numerator
    }

    /// Reduced denominator.
    #[must_use]
    pub const fn denominator(self) -> i64 {
        self.denominator
    }
}

impl Group for RationalWarp {
    fn identity() -> Self {
        Self::new(1, 1)
    }

    fn op(&self, other: &Self) -> Self {
        Self::new(
            self.numerator * other.numerator,
            self.denominator * other.denominator,
        )
    }

    fn inverse(&self) -> Self {
        Self::new(self.denominator, self.numerator)
    }

    fn to_value(&self) -> ModelValue {
        ModelValue::Str(format!("{}/{}", self.numerator, self.denominator))
    }

    fn from_value(value: &ModelValue) -> Result<Self, String> {
        let ModelValue::Str(encoded) = value else {
            return Err(format!("expected rational warp string, got {value:?}"));
        };
        let (numerator, denominator) = encoded
            .split_once('/')
            .ok_or_else(|| format!("invalid rational warp `{encoded}`"))?;
        let numerator = numerator
            .parse()
            .map_err(|_| "invalid numerator".to_owned())?;
        let denominator = denominator
            .parse()
            .map_err(|_| "invalid denominator".to_owned())?;
        if numerator <= 0 || denominator <= 0 {
            return Err("rational warp components must be positive".to_owned());
        }
        Ok(Self::new(numerator, denominator))
    }
}

const fn gcd(mut left: i64, mut right: i64) -> i64 {
    while right != 0 {
        let remainder = left % right;
        left = right;
        right = remainder;
    }
    left
}

#[cfg(test)]
mod tests {
    use crate::laws::check_group_model;

    use super::*;

    #[test]
    fn rational_warps_certify_the_group_laws() {
        let carrier = [
            RationalWarp::identity(),
            RationalWarp::new(2, 1),
            RationalWarp::new(1, 2),
            RationalWarp::new(3, 2),
            RationalWarp::new(2, 3),
        ];
        assert!(
            check_group_model("rational-warps", &carrier)
                .unwrap()
                .is_empty()
        );
    }
}
