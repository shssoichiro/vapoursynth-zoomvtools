#![allow(clippy::unwrap_used, reason = "allow in test files")]

use crate::params::Subpel;

use super::{flow_inter, flow_inter_extra, flow_inter_simple};

#[test]
fn flow_inter_zero_vectors_blends_current_and_future_samples() {
    let mut dst = vec![0u8; 1];
    let pref_b = vec![20u8];
    let pref_f = vec![10u8];
    let vx_b = vec![0i16];
    let vy_b = vec![0i16];
    let vx_f = vec![0i16];
    let vy_f = vec![0i16];
    let mask_b = vec![0u8];
    let mask_f = vec![0u8];

    flow_inter(
        &mut dst,
        1,
        &pref_b,
        1,
        0,
        &pref_f,
        1,
        0,
        &vx_b,
        &vx_f,
        &vy_b,
        &vy_f,
        &mask_b,
        &mask_f,
        1,
        1,
        1,
        128,
        Subpel::Full,
    );

    assert_eq!(dst, vec![15]);
}

#[test]
fn flow_inter_simple_midpoint_matches_flat_average() {
    let mut dst = vec![0u8; 1];
    let pref_b = vec![20u8];
    let pref_f = vec![10u8];
    let zero_v = vec![0i16];
    let zero_mask = vec![0u8];

    flow_inter_simple(
        &mut dst,
        1,
        &pref_b,
        1,
        0,
        &pref_f,
        1,
        0,
        &zero_v,
        &zero_v,
        &zero_v,
        &zero_v,
        &zero_mask,
        &zero_mask,
        1,
        1,
        1,
        128,
        Subpel::Full,
    );

    assert_eq!(dst, vec![15]);
}

#[test]
fn flow_inter_extra_zero_vectors_matches_regular_midpoint_for_flat_inputs() {
    let mut dst = vec![0u8; 1];
    let pref_b = vec![20u8];
    let pref_f = vec![10u8];
    let zero_v = vec![0i16];
    let zero_mask = vec![0u8];

    flow_inter_extra(
        &mut dst,
        1,
        &pref_b,
        1,
        0,
        &pref_f,
        1,
        0,
        &zero_v,
        &zero_v,
        &zero_v,
        &zero_v,
        &zero_mask,
        &zero_mask,
        1,
        1,
        1,
        128,
        Subpel::Full,
        &zero_v,
        &zero_v,
        &zero_v,
        &zero_v,
    );

    assert_eq!(dst, vec![15]);
}
