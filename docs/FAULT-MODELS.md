# Fault Models (attos-fault-injection)

## Fault windows

A `Fault` is a half-open window `[inject_at, ends_at)` on a target:

- without recovery: `ends_at = inject_at + duration`;
- with `recover_at` (an offset from `inject_at`):
  `ends_at = inject_at + recover_at`.

Zero-length windows fail closed: `duration == 0` with no recovery is
`EmptyWindow`, and `recover_at == Some(0)` is `BadRecover`.

## Overlap validation

`FaultPlan::add` rejects overlap **per target** using the
half-open rule: windows `a` and `b` overlap iff
`a.inject_at < b.ends_at && b.inject_at < a.ends_at`. Touching
windows (`b.inject_at == a.ends_at`) are adjacent, not overlapping.
Different targets never conflict.

## Deterministic PRNG

`Lcg` is the classic 32-bit LCG (multiplier 1664525, increment
1013904223). Same seed, same sequence; `bounded(b)` maps into `0..b`.
No floats, no platform entropy: a given seed always replays the same
fault payloads, which is what makes fault runs comparable.

## Ordering and queries

`ordered()` returns faults by `(inject_at, target)` — the canonical
replay order. `active_at(target, tick)` is true iff the tick lies in
an active window (inclusive at injection, exclusive at the end).

## Conventions

- Fail closed on degenerate windows; reject rather than silently clamp.
- Model checks are not implementation proofs: plans describe when
  faults fire, not whether the system survives them.
