//! Wrapping-arithmetic and overflow edge-case tests.
//!
//! Every operation that can overflow in C gets a dedicated test so the
//! Rust port can replicate the exact saturation / wrap behaviour.
//!
//! Coverage:
//!   * `FixedMul` boundary inputs (i32::MAX, i32::MIN, ±FRACUNIT)
//!   * `FixedDiv` divide-by-zero saturation and `i32::MIN / 1` truncation

#![allow(non_snake_case)]

use std::ffi::c_int;

use crate::doom::m_fixed::{FixedDiv, FixedMul, FRACUNIT};

// ---------------------------------------------------------------------------
// Fixed-point multiplication wrapping
// ---------------------------------------------------------------------------

/// `FixedMul(i32::MAX, i32::MAX)` must equal `((MAX*MAX as i64) >> 16)` truncated
/// to i32 — verifies the 64-bit intermediate path used by the port.
#[test]
fn fixedmul_max_max() {
    // (i32::MAX * i32::MAX) >> 16
    assert_eq!(
        FixedMul(i32::MAX, i32::MAX),
        ((i32::MAX as i64 * i32::MAX as i64) >> 16) as c_int
    );
}

/// `FixedMul(i32::MAX, i32::MIN)` matches the 64-bit-shift reference value.
#[test]
fn fixedmul_max_min() {
    assert_eq!(
        FixedMul(i32::MAX, i32::MIN),
        ((i32::MAX as i64 * i32::MIN as i64) >> 16) as c_int
    );
}

/// `FixedMul(i32::MIN, i32::MAX)` matches the 64-bit-shift reference value.
#[test]
fn fixedmul_min_max() {
    assert_eq!(
        FixedMul(i32::MIN, i32::MAX),
        ((i32::MIN as i64 * i32::MAX as i64) >> 16) as c_int
    );
}

/// `FixedMul(i32::MIN, i32::MIN)` matches the 64-bit-shift reference value.
#[test]
fn fixedmul_min_min() {
    assert_eq!(
        FixedMul(i32::MIN, i32::MIN),
        ((i32::MIN as i64 * i32::MIN as i64) >> 16) as c_int
    );
}

/// `-1.0 × 1.0 = -1.0` in 16.16 fixed point (-FRACUNIT).
#[test]
fn fixedmul_neg_one_one() {
    // -1.0 * 1.0 = -1.0  →  -65536 in 16.16
    assert_eq!(FixedMul(-FRACUNIT, FRACUNIT), -FRACUNIT);
}

/// `-1.0 × -1.0 = 1.0` in 16.16 fixed point (+FRACUNIT).
#[test]
fn fixedmul_neg_one_neg_one() {
    // -1.0 * -1.0 = 1.0  →  65536 in 16.16
    assert_eq!(FixedMul(-FRACUNIT, -FRACUNIT), FRACUNIT);
}

// ---------------------------------------------------------------------------
// Fixed-point division saturation
// ---------------------------------------------------------------------------

/// Positive dividend / 0 saturates to `i32::MAX` (matches C R_FixedDiv guard).
#[test]
fn fixeddiv_by_zero_positive_saturates_max() {
    assert_eq!(FixedDiv(1, 0), i32::MAX);
    assert_eq!(FixedDiv(FRACUNIT, 0), i32::MAX);
}

/// Negative dividend / 0 saturates to `i32::MIN`.
#[test]
fn fixeddiv_by_zero_negative_saturates_min() {
    assert_eq!(FixedDiv(-1, 0), i32::MIN);
    assert_eq!(FixedDiv(-FRACUNIT, 0), i32::MIN);
}

/// `i32::MAX / -1` overflows and wraps to `i32::MIN` (defined Rust wrap, matches
/// C two's-complement behaviour).
#[test]
fn fixeddiv_max_by_neg_one() {
    assert_eq!(FixedDiv(i32::MAX, -1), i32::MIN);
}

/// `FixedDiv(i32::MIN, 1)` returns 0 due to the abs-shift guard not triggering
/// and the high half of the 64-bit dividend truncating away.
#[test]
fn fixeddiv_min_by_one() {
    // i32::MIN.wrapping_abs() >> 14 is negative (arithmetic shift), so the
    // saturation guard does not fire.  The division path computes
    // ((i32::MIN as i64) << 16) / 1 = -140737488355328, which truncates to
    // 0 when cast back to i32 — matching the C behaviour for abs(INT_MIN).
    assert_eq!(FixedDiv(i32::MIN, 1), 0);
}
