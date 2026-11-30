//! Exact groupoid of clocks with positive rational tick rates.
//!
//! Objects are named clocks whose [`RationalWarp`] value is their tick rate
//! relative to a shared seconds line. There is one transfer morphism between
//! every ordered pair. Its warp is `target_rate / source_rate`, matching the
//! runtime composition
//! `target.ticks_for_seconds(source.seconds_for_ticks(tick))` for constant
//! tempo maps.

use panproto_gat::ModelValue;

use crate::instances::rational_warp::RationalWarp;
use crate::laws::GroupoidValueRoundTrip;
use crate::{Group, Groupoid};

/// A clock object with a stable identifier and exact relative tick rate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ClockObject {
    id: u32,
    rate: RationalWarp,
}

impl ClockObject {
    /// Construct a clock object.
    #[must_use]
    pub const fn new(id: u32, rate: RationalWarp) -> Self {
        Self { id, rate }
    }

    /// Stable object identifier.
    #[must_use]
    pub const fn id(self) -> u32 {
        self.id
    }

    /// Exact tick rate relative to the common seconds line.
    #[must_use]
    pub const fn rate(self) -> RationalWarp {
        self.rate
    }
}

/// The unique transfer between two rational clock objects.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ClockMorphism {
    source: ClockObject,
    target: ClockObject,
    transfer: RationalWarp,
}

impl ClockMorphism {
    fn between(source: ClockObject, target: ClockObject) -> Self {
        let transfer = target.rate.op(&source.rate.inverse());
        Self {
            source,
            target,
            transfer,
        }
    }

    /// Source clock.
    #[must_use]
    pub const fn source(self) -> ClockObject {
        self.source
    }

    /// Target clock.
    #[must_use]
    pub const fn target(self) -> ClockObject {
        self.target
    }

    /// Exact target-ticks-per-source-tick transfer.
    #[must_use]
    pub const fn transfer(self) -> RationalWarp {
        self.transfer
    }
}

/// The connected groupoid of positive rational clocks.
#[derive(Clone, Copy, Debug, Default)]
pub struct ClockGroupoid;

impl ClockGroupoid {
    /// Build the unique transfer morphism from `source` to `target`.
    #[must_use]
    pub fn transfer(source: ClockObject, target: ClockObject) -> ClockMorphism {
        ClockMorphism::between(source, target)
    }

    /// Enumerate the complete morphism carrier for a finite object carrier.
    #[must_use]
    pub fn morphism_carrier(objects: &[ClockObject]) -> Vec<ClockMorphism> {
        let mut morphisms = Vec::with_capacity(objects.len().saturating_mul(objects.len()));
        for source in objects {
            for target in objects {
                morphisms.push(Self::transfer(*source, *target));
            }
        }
        morphisms
    }
}

impl Groupoid for ClockGroupoid {
    type Obj = ClockObject;
    type Mor = ClockMorphism;

    fn src(&self, morphism: &Self::Mor) -> Self::Obj {
        morphism.source
    }

    fn tgt(&self, morphism: &Self::Mor) -> Self::Obj {
        morphism.target
    }

    fn id(&self, object: &Self::Obj) -> Self::Mor {
        Self::transfer(*object, *object)
    }

    fn compose(&self, first: &Self::Mor, second: &Self::Mor) -> Option<Self::Mor> {
        (first.target == second.source).then(|| {
            let composed = Self::transfer(first.source, second.target);
            debug_assert_eq!(composed.transfer, first.transfer.op(&second.transfer));
            composed
        })
    }

    fn inverse(&self, morphism: &Self::Mor) -> Self::Mor {
        let inverse = Self::transfer(morphism.target, morphism.source);
        debug_assert_eq!(inverse.transfer, morphism.transfer.inverse());
        inverse
    }
}

impl GroupoidValueRoundTrip for ClockGroupoid {
    fn obj_to_value(object: &Self::Obj) -> ModelValue {
        ModelValue::List(vec![
            ModelValue::Int(i64::from(object.id)),
            Group::to_value(&object.rate),
        ])
    }

    fn obj_from_value(value: &ModelValue) -> Result<Self::Obj, String> {
        let ModelValue::List(parts) = value else {
            return Err(format!("expected clock object list, got {value:?}"));
        };
        let [ModelValue::Int(id), rate] = parts.as_slice() else {
            return Err(format!("invalid clock object encoding {value:?}"));
        };
        let id = u32::try_from(*id).map_err(|_| format!("clock id {id} is outside u32"))?;
        let rate = RationalWarp::from_value(rate)?;
        Ok(ClockObject::new(id, rate))
    }

    fn mor_to_value(morphism: &Self::Mor) -> ModelValue {
        ModelValue::List(vec![
            Self::obj_to_value(&morphism.source),
            Self::obj_to_value(&morphism.target),
        ])
    }

    fn mor_from_value(value: &ModelValue) -> Result<Self::Mor, String> {
        let ModelValue::List(parts) = value else {
            return Err(format!("expected clock morphism list, got {value:?}"));
        };
        let [source, target] = parts.as_slice() else {
            return Err(format!("invalid clock morphism encoding {value:?}"));
        };
        Ok(Self::transfer(
            Self::obj_from_value(source)?,
            Self::obj_from_value(target)?,
        ))
    }
}

#[cfg(test)]
mod tests {
    use crate::laws::check_groupoid_model;

    use super::*;

    fn objects() -> [ClockObject; 4] {
        [
            ClockObject::new(0, RationalWarp::new(1, 1)),
            ClockObject::new(1, RationalWarp::new(3, 2)),
            ClockObject::new(2, RationalWarp::new(2, 1)),
            ClockObject::new(3, RationalWarp::new(4, 3)),
        ]
    }

    #[test]
    fn transfer_is_target_rate_over_source_rate() {
        let clocks = objects();
        let transfer = ClockGroupoid::transfer(clocks[1], clocks[2]);
        assert_eq!(transfer.transfer(), RationalWarp::new(4, 3));
    }

    #[test]
    fn composition_and_inverse_preserve_exact_transfer_warps() {
        let clocks = objects();
        let groupoid = ClockGroupoid;
        let ab = ClockGroupoid::transfer(clocks[0], clocks[1]);
        let bc = ClockGroupoid::transfer(clocks[1], clocks[2]);
        let ac = groupoid.compose(&ab, &bc).expect("matching middle clock");
        assert_eq!(ac, ClockGroupoid::transfer(clocks[0], clocks[2]));
        assert_eq!(ac.transfer(), ab.transfer().op(&bc.transfer()));
        assert_eq!(
            groupoid.inverse(&ab),
            ClockGroupoid::transfer(clocks[1], clocks[0])
        );
        assert_eq!(groupoid.inverse(&ab).transfer(), ab.transfer().inverse());
    }

    #[test]
    fn rational_clock_groupoid_certifies_all_laws() {
        let clocks = objects();
        let morphisms = ClockGroupoid::morphism_carrier(&clocks);
        let violations =
            check_groupoid_model::<ClockGroupoid>("rational-clock-groupoid", &clocks, &morphisms)
                .expect("clock groupoid model evaluates");
        assert!(violations.is_empty(), "{violations:#?}");
    }
}
