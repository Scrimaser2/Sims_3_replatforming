//! Single owner of Sim need state.
//!
//! Every need is a lazy [`Motive`]: satisfaction in `0..=1`, higher is better,
//! with an explicit per-kind profile (decay, urgency threshold, direction).
//! No other module owns need values; consumers read through [`Needs`].

use super::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Number of need kinds in the M1 set.
pub const NEED_KIND_COUNT: usize = 6;

/// Stable identity of one need kind.
///
/// The variant order is the canonical iteration order used by UI, validation
/// and diagnostics. Comfort is intentionally not part of the M1 set.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub enum NeedKind {
    Hunger,
    Social,
    Energy,
    Hygiene,
    Bladder,
    Fun,
}

impl NeedKind {
    /// Every kind in canonical order.
    pub const ALL: [Self; NEED_KIND_COUNT] = [
        Self::Hunger,
        Self::Social,
        Self::Energy,
        Self::Hygiene,
        Self::Bladder,
        Self::Fun,
    ];

    /// Dense index in [`Self::ALL`].
    pub const fn index(self) -> usize {
        match self {
            Self::Hunger => 0,
            Self::Social => 1,
            Self::Energy => 2,
            Self::Hygiene => 3,
            Self::Bladder => 4,
            Self::Fun => 5,
        }
    }

    /// Canonical JSON field name inside [`Needs`].
    pub const fn field_name(self) -> &'static str {
        match self {
            Self::Hunger => "hunger",
            Self::Social => "social",
            Self::Energy => "energy",
            Self::Hygiene => "hygiene",
            Self::Bladder => "bladder",
            Self::Fun => "fun",
        }
    }

    /// Explicit decay, threshold and direction for this kind.
    ///
    /// Rates and thresholds are provisional until TASK-145 calibrates them;
    /// Hunger and Social keep the values that predate the needs owner.
    pub const fn profile(self) -> NeedProfile {
        match self {
            Self::Hunger => NeedProfile {
                decay_per_tick: -0.00001,
                urgency_threshold: 0.40,
                direction: NeedDirection::HigherIsBetter,
            },
            Self::Social => NeedProfile {
                decay_per_tick: -0.00005,
                urgency_threshold: 0.60,
                direction: NeedDirection::HigherIsBetter,
            },
            Self::Energy => NeedProfile {
                decay_per_tick: -0.00002,
                urgency_threshold: 0.40,
                direction: NeedDirection::HigherIsBetter,
            },
            Self::Hygiene => NeedProfile {
                decay_per_tick: -0.00002,
                urgency_threshold: 0.40,
                direction: NeedDirection::HigherIsBetter,
            },
            Self::Bladder => NeedProfile {
                decay_per_tick: -0.00004,
                urgency_threshold: 0.40,
                direction: NeedDirection::HigherIsBetter,
            },
            Self::Fun => NeedProfile {
                decay_per_tick: -0.00003,
                urgency_threshold: 0.40,
                direction: NeedDirection::HigherIsBetter,
            },
        }
    }
}

/// Which way satisfaction moves a need.
///
/// Stored explicitly instead of being inferred from a threshold comparison,
/// so a future inverted need cannot silently inherit "low is bad" semantics.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NeedDirection {
    HigherIsBetter,
    LowerIsBetter,
}

impl NeedDirection {
    /// Whether `value` crosses the urgency threshold in this direction.
    pub const fn is_urgent(self, value: f32, threshold: f32) -> bool {
        match self {
            Self::HigherIsBetter => value < threshold,
            Self::LowerIsBetter => value > threshold,
        }
    }

    /// Whether `value` still satisfies `threshold` in this direction.
    pub const fn is_satisfied(self, value: f32, threshold: f32) -> bool {
        !self.is_urgent(value, threshold)
    }
}

/// Static per-kind parameters owned by the needs module.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NeedProfile {
    pub decay_per_tick: f32,
    pub urgency_threshold: f32,
    pub direction: NeedDirection,
}

/// The complete M1 need set of one Sim.
///
/// Named fields make a missing kind unrepresentable; generic code uses
/// [`Self::get`]/[`Self::get_mut`] with [`NeedKind`]. All six fields are
/// required by serde on purpose: an unknown or missing need is a contract
/// error, never a silent default.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Needs {
    pub hunger: Motive,
    pub social: Motive,
    pub energy: Motive,
    pub hygiene: Motive,
    pub bladder: Motive,
    pub fun: Motive,
}

impl Needs {
    /// Fully satisfied needs with each kind's profile decay, anchored at `time`.
    pub fn full_at(time: GameTime) -> Self {
        let full = |kind: NeedKind| Motive::new(1.0, kind.profile().decay_per_tick, time);
        Self {
            hunger: full(NeedKind::Hunger),
            social: full(NeedKind::Social),
            energy: full(NeedKind::Energy),
            hygiene: full(NeedKind::Hygiene),
            bladder: full(NeedKind::Bladder),
            fun: full(NeedKind::Fun),
        }
    }

    pub const fn get(&self, kind: NeedKind) -> &Motive {
        match kind {
            NeedKind::Hunger => &self.hunger,
            NeedKind::Social => &self.social,
            NeedKind::Energy => &self.energy,
            NeedKind::Hygiene => &self.hygiene,
            NeedKind::Bladder => &self.bladder,
            NeedKind::Fun => &self.fun,
        }
    }

    pub fn get_mut(&mut self, kind: NeedKind) -> &mut Motive {
        match kind {
            NeedKind::Hunger => &mut self.hunger,
            NeedKind::Social => &mut self.social,
            NeedKind::Energy => &mut self.energy,
            NeedKind::Hygiene => &mut self.hygiene,
            NeedKind::Bladder => &mut self.bladder,
            NeedKind::Fun => &mut self.fun,
        }
    }

    /// Effective satisfaction of one need without materializing it.
    pub fn value(&self, kind: NeedKind, time: GameTime) -> f32 {
        self.get(kind).value_at(time)
    }

    /// Effective satisfaction of every kind in [`NeedKind::ALL`] order.
    pub fn values_at(&self, time: GameTime) -> [f32; NEED_KIND_COUNT] {
        NeedKind::ALL.map(|kind| self.value(kind, time))
    }

    /// Threshold evaluation through the kind's explicit direction.
    pub fn is_urgent(&self, kind: NeedKind, time: GameTime) -> bool {
        let profile = kind.profile();
        profile
            .direction
            .is_urgent(self.value(kind, time), profile.urgency_threshold)
    }

    /// Whether the effective value still satisfies a caller-supplied
    /// threshold using the kind's explicit direction.
    pub fn meets_threshold(&self, kind: NeedKind, time: GameTime, threshold: f32) -> bool {
        kind.profile()
            .direction
            .is_satisfied(self.value(kind, time), threshold)
    }

    /// Materializes one lazy motive at `time`.
    pub fn sync(&mut self, kind: NeedKind, time: GameTime) {
        self.get_mut(kind).sync_to(time);
    }

    /// Materializes every lazy motive at `time`.
    pub fn sync_all(&mut self, time: GameTime) {
        for kind in NeedKind::ALL {
            self.sync(kind, time);
        }
    }

    /// Materializes then raises one need by `amount`, clamped to `0..=1`.
    pub fn restore(&mut self, kind: NeedKind, time: GameTime, amount: f32) {
        self.get_mut(kind).restore(time, amount);
    }
}

impl Default for Needs {
    fn default() -> Self {
        Self::full_at(GameTime::new(Tick(0)))
    }
}

/// Validates persisted needs against the invariants `Motive` maintains.
pub fn validate_needs(needs: &Needs, tick: Tick) -> Result<(), &'static str> {
    for kind in NeedKind::ALL {
        let motive = needs.get(kind);
        if !motive.value.is_finite()
            || !(0.0..=1.0).contains(&motive.value)
            || !motive.rate_per_tick.is_finite()
            || motive.updated_at.tick > tick
        {
            return Err("need state is outside its valid range");
        }
    }
    Ok(())
}

/// Bounded materialization of lazy motives for the `Motives` phase.
///
/// Active Sims are synced every tick; a Sim without an activity record counts
/// as Active, matching `advance_action_queues`. NearBackground and Background
/// Sims are synced only when the activity scheduler marks them due, and
/// Historical Sims are skipped. The scan is bounded by the population cap and
/// the motive work by the active/due set; no unbounded history is visited.
pub fn advance_needs_system(
    world: &mut WorldState,
    context: &mut SimulationContext,
    _trace: &mut SimulationTrace,
) {
    let time = world.time;
    let due = context
        .due_activities
        .range(..=time.tick)
        .flat_map(|(_, sim_ids)| sim_ids.iter().copied())
        .chain(
            context
                .background_events
                .range(..=time.tick)
                .flat_map(|(_, sim_ids)| sim_ids.iter().copied()),
        )
        .collect::<BTreeSet<_>>();
    for sim in &mut world.sims {
        let level = context
            .activities
            .get(&sim.id)
            .map_or(ActivityLevel::Active, |state| state.level);
        let sync = match level {
            ActivityLevel::Active => true,
            ActivityLevel::NearBackground | ActivityLevel::Background => due.contains(&sim.id),
            ActivityLevel::Historical => false,
        };
        if sync {
            sim.needs.sync_all(time);
        }
    }
}

/// One decaying satisfaction value in `0..=1`.
///
/// Decay is lazy: `value_at` applies `rate_per_tick * elapsed` without
/// mutating the motive, while `sync_to` materializes it. Callers materialize
/// only at canonical points (the `Motives` phase and action processing) and
/// read through `value_at` everywhere else.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct Motive {
    pub value: f32,
    pub rate_per_tick: f32,
    pub updated_at: GameTime,
}

impl Motive {
    pub const fn new(value: f32, rate_per_tick: f32, updated_at: GameTime) -> Self {
        Self {
            value,
            rate_per_tick,
            updated_at,
        }
    }

    pub fn value_at(&self, time: GameTime) -> f32 {
        let elapsed = time.tick.0.saturating_sub(self.updated_at.tick.0) as f32;
        (self.value + self.rate_per_tick * elapsed).clamp(0.0, 1.0)
    }

    pub fn sync_to(&mut self, time: GameTime) {
        self.value = self.value_at(time);
        self.updated_at = time;
    }

    pub fn restore(&mut self, time: GameTime, amount: f32) {
        self.sync_to(time);
        self.value = (self.value + amount).clamp(0.0, 1.0);
    }
}

impl Default for Motive {
    fn default() -> Self {
        Self::new(1.0, 0.0, GameTime::new(Tick(0)))
    }
}
