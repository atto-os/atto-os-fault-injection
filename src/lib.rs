//! attos-fault-injection: deterministic fault plans.
//!
//! A plan injects faults at a tick for a duration, optionally
//! recovering at a later tick. Overlapping windows on the same target
//! are rejected. A deterministic LCG PRNG seeds fault payloads so a
//! given seed always replays the same fault sequence.

/// Deterministic 32-bit LCG (Numerical Recipes constants).
pub struct Lcg {
    state: u32,
}

impl Lcg {
    pub fn new(seed: u32) -> Self {
        Self { state: seed }
    }

    pub fn next(&mut self) -> u32 {
        self.state = self.state.wrapping_mul(1664525).wrapping_add(1013904223);
        self.state
    }

    /// Bounded value in `0..bound` (bound must be > 0).
    pub fn bounded(&mut self, bound: u32) -> u32 {
        self.next() % bound
    }
}

/// One fault window on a target: active from `inject_at` for
/// `duration` ticks; `recover_at` (if set) marks an early recovery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fault {
    pub target: u32,
    pub inject_at: u64,
    pub duration: u64,
    pub recover_at: Option<u64>,
}

impl Fault {
    /// First inactive tick of the window.
    pub fn ends_at(&self) -> u64 {
        match self.recover_at {
            Some(r) => self.inject_at + r,
            None => self.inject_at + self.duration,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanError {
    /// Zero duration with no recover tick.
    EmptyWindow,
    /// Recover tick at or before inject_at.
    BadRecover,
    /// Another fault on the same target overlaps this window.
    Overlap,
}

/// A fault plan: an ordered list of validated windows.
pub struct FaultPlan {
    faults: Vec<Fault>,
}

impl FaultPlan {
    pub fn new() -> Self {
        Self { faults: Vec::new() }
    }

    /// Add a fault. Fails closed on empty windows, bad recover ticks,
    /// and overlapping windows on the same target.
    pub fn add(&mut self, fault: Fault) -> Result<(), PlanError> {
        if fault.duration == 0 && fault.recover_at.is_none() {
            return Err(PlanError::EmptyWindow);
        }
        // recover_at is an offset from inject_at; a zero offset would make
        // the window end at injection, which is empty.
        if fault.recover_at.is_some_and(|r| r == 0) {
            return Err(PlanError::BadRecover);
        }
        for existing in &self.faults {
            if existing.target != fault.target {
                continue;
            }
            // Half-open windows: [inject_at, ends_at). Overlap iff
            // a.inject < b.end && b.inject < a.end.
            if existing.inject_at < fault.ends_at() && fault.inject_at < existing.ends_at() {
                return Err(PlanError::Overlap);
            }
        }
        self.faults.push(fault);
        Ok(())
    }

    /// Faults sorted by (inject_at, target) — canonical replay order.
    pub fn ordered(&self) -> Vec<Fault> {
        let mut v = self.faults.clone();
        v.sort_unstable_by_key(|f| (f.inject_at, f.target));
        v
    }

    /// True when `target` is inside an active window at `tick`.
    pub fn active_at(&self, target: u32, tick: u64) -> bool {
        self.faults
            .iter()
            .any(|f| f.target == target && f.inject_at <= tick && tick < f.ends_at())
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lcg_is_seeded_deterministic() {
        let mut a = Lcg::new(42);
        let mut b = Lcg::new(42);
        for _ in 0..10 {
            assert_eq!(a.next(), b.next());
        }
        let mut c = Lcg::new(43);
        assert_ne!(a.next(), c.next());
        // Bounded stays in range.
        let mut d = Lcg::new(7);
        for _ in 0..20 {
            assert!(d.bounded(5) < 5);
        }
    }

    #[test]
    fn overlap_is_rejected_per_target() {
        let mut p = FaultPlan::new();
        p.add(Fault { target: 1, inject_at: 0, duration: 10, recover_at: None }).unwrap();
        // Overlapping same target.
        assert_eq!(
            p.add(Fault { target: 1, inject_at: 5, duration: 10, recover_at: None }),
            Err(PlanError::Overlap)
        );
        // Touching half-open windows do not overlap.
        p.add(Fault { target: 1, inject_at: 10, duration: 5, recover_at: None }).unwrap();
        // Different targets may overlap freely.
        p.add(Fault { target: 2, inject_at: 0, duration: 100, recover_at: None }).unwrap();
    }

    #[test]
    fn invalid_windows_fail_closed() {
        let mut p = FaultPlan::new();
        assert_eq!(
            p.add(Fault { target: 0, inject_at: 3, duration: 0, recover_at: None }),
            Err(PlanError::EmptyWindow)
        );
        assert_eq!(
            p.add(Fault { target: 0, inject_at: 3, duration: 5, recover_at: Some(0) }),
            Err(PlanError::BadRecover)
        );
    }

    #[test]
    fn plan_ordering_and_active_at() {
        let mut p = FaultPlan::new();
        p.add(Fault { target: 2, inject_at: 5, duration: 3, recover_at: None }).unwrap();
        p.add(Fault { target: 1, inject_at: 1, duration: 2, recover_at: None }).unwrap();
        let ordered = p.ordered();
        assert_eq!(ordered[0].target, 1);
        assert_eq!(ordered[1].target, 2);
        // Half-open: active at inject_at, inactive at ends_at.
        assert!(p.active_at(1, 1));
        assert!(!p.active_at(1, 3));
        // Early recover shortens the window.
        let mut q = FaultPlan::new();
        q.add(Fault { target: 0, inject_at: 0, duration: 50, recover_at: Some(4) }).unwrap();
        assert!(q.active_at(0, 3));
        assert!(!q.active_at(0, 4));
    }
}
