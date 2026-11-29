//! playback-tech slice: why Settings offers no Segment Length (`docs/litefin-settings.md`, Segment
//! Length). The controller's two reserve levels are written for 2 s segments. Scaled to Litefin's
//! other lengths (the emergency floor one segment, the refill target one and a quarter), the two
//! production readers stop agreeing: the refill filter's target `B*(R)`
//! (`plant::buffer_target_at_ms`, capped at what the queues can hold) falls under the floor that
//! `candidate_risk` flags, so a reserve the refill filter calls healthy is already a buffer risk.
use super::*;

/// Litefin's lengths (`PlayerTab.js`, `webosSegmentLength`), seconds.
const LITEFIN_LENGTHS: [i64; 10] = [1, 2, 3, 4, 5, 6, 8, 10, 12, 15];

/// A downshift transaction's measured median (`docs/measurements/j3b-deadline.md`), as
/// `tests::the_affordability_guard_is_subsumed_by_the_starvation_arm` reads it.
const E_TX_DOWN_MS: i64 = 1_424;

/// The two reserve levels scaled to `segment_ms`.
fn scaled(segment_ms: i64) -> AbrPolicy {
    AbrPolicy { emergency_buffer_ms: segment_ms, buffer_target_ms: segment_ms * 5 / 4, ..AbrPolicy::measured() }
}

/// Where `policy`'s budgets disagree: a floor under what a downshift takes, or the first rung whose
/// refill target sits under the emergency floor.
fn disagreement(policy: &AbrPolicy) -> Option<String> {
    let floor = policy.emergency_buffer_ms;
    if floor < E_TX_DOWN_MS {
        return Some(format!("its floor {floor}ms is under a downshift's {E_TX_DOWN_MS}ms"));
    }
    LADDER.iter().find_map(|rung| {
        let wire = HlsActuatorCatalog::measured().candidate(*rung).expected_wire_kbps;
        let audio = policy.assumed_audio_kbps;
        let target = plant::buffer_target_at_ms(wire.saturating_sub(audio), audio, policy);
        (target < floor).then(|| format!("at {}kbps its refill target {target}ms is under its floor {floor}ms", rung.kbps()))
    })
}

/// The measured 2 s policy keeps its refill target over its floor at every rung; every other
/// length Litefin offers breaks that at some rung (from 3 s at the top rungs, whose queues hold
/// under 6 s) or puts the floor under a downshift (1 s).
#[test]
fn only_the_two_second_segment_keeps_the_refill_target_over_the_emergency_floor() {
    assert_eq!(format!("{:?}", scaled(2_000)), format!("{:?}", AbrPolicy::measured()));
    for s in LITEFIN_LENGTHS {
        let verdict = disagreement(&scaled(s * 1_000));
        assert_eq!(verdict.is_none(), s == 2, "{s} s: {verdict:?}");
    }
}
