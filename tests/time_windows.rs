//! Integration: fault windows against attos-time's `TickClock`.
//!
//! A `Fault` is active on the half-open tick window
//! `[inject_at, ends_at)`. Driving the window with a `TickClock`
//! must show activation exactly at `inject_at`, deactivation
//! exactly at `ends_at`, and `advance_to` must reject moving the
//! clock backwards into a past window.

use attos_fault_injection::{Fault, FaultPlan};
use attos_time::{Tick, TickClock};

fn plan() -> FaultPlan {
    let mut p = FaultPlan::new();
    p.add(Fault {
        target: 1,
        inject_at: 10,
        duration: 5,
        recover_at: None,
    })
    .unwrap();
    p.add(Fault {
        target: 2,
        inject_at: 0,
        duration: 100,
        recover_at: Some(3),
    })
    .unwrap();
    p
}

#[test]
fn window_opens_and_closes_on_the_tick_clock() {
    let p = plan();
    let mut clock = TickClock::new();
    assert!(!p.active_at(1, clock.now().get()));
    clock.advance_to(Tick::new(9)).unwrap();
    assert!(!p.active_at(1, clock.now().get()));
    clock.advance_to(Tick::new(10)).unwrap();
    assert!(p.active_at(1, clock.now().get()));
    clock.advance_to(Tick::new(14)).unwrap();
    assert!(p.active_at(1, clock.now().get()));
    clock.advance_to(Tick::new(15)).unwrap();
    assert!(!p.active_at(1, clock.now().get()));
}

#[test]
fn early_recovery_ends_window_at_inject_plus_recover() {
    let p = plan();
    let mut clock = TickClock::new();
    assert!(p.active_at(2, clock.now().get()));
    clock.advance_to(Tick::new(2)).unwrap();
    assert!(p.active_at(2, clock.now().get()));
    clock.advance_to(Tick::new(3)).unwrap();
    assert!(!p.active_at(2, clock.now().get()));
}

#[test]
fn clock_cannot_move_backwards_into_a_past_window() {
    let mut clock = TickClock::new();
    clock.advance_to(Tick::new(15)).unwrap();
    assert!(clock.advance_to(Tick::new(10)).is_err());
    assert_eq!(clock.now(), Tick::new(15));
}

#[test]
fn ordered_plan_is_canonical_regardless_of_clock() {
    let p = plan();
    assert_eq!(
        p.ordered()
            .iter()
            .map(|f| (f.inject_at, f.target))
            .collect::<Vec<_>>(),
        vec![(0, 2), (10, 1)]
    );
}
