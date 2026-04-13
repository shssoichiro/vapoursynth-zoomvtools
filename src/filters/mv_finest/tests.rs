#![allow(clippy::unwrap_used, reason = "allow in test files")]

use anyhow::Result;
use std::num::{NonZeroU8, NonZeroUsize};
use vapoursynth::{
    format::{FormatID, PresetFormat},
    prelude::{Environment, Property},
};

use super::Finest;
use crate::mv_plane::MVPlane;
use crate::params::{MVPlaneSet, Subpel};

fn make_test_plane(pel: Subpel, width: usize, height: usize) -> MVPlane {
    MVPlane::new(
        NonZeroUsize::new(width).unwrap(),
        NonZeroUsize::new(height).unwrap(),
        pel,
        0,
        0,
        NonZeroU8::new(8).unwrap(),
        0,
        NonZeroUsize::new(width).unwrap(),
    )
    .unwrap()
}

fn create_test_env_with_super_props() -> Result<Environment> {
    let format = i32::from(FormatID::from(PresetFormat::YUV420P8));
    let script = format!(
        r#"
import vapoursynth as vs
core = vs.core
clip = core.std.BlankClip(width=672, height=2750, format={format}, length=10)
clip = core.std.SetFrameProps(
    clip,
    Super_height=480,
    Super_hpad=16,
    Super_vpad=16,
    Super_pel=2,
    Super_modeyuv=7,
    Super_levels=8
)
clip.set_output()
"#
    );

    Ok(Environment::from_script(&script)?)
}

#[test]
fn finest_new_success() {
    let env = create_test_env_with_super_props().unwrap();
    let (node, _) = env.get_output(0).unwrap();

    let finest = Finest::new(node.clone()).unwrap();
    assert_eq!(finest.width.get(), 640);
    assert_eq!(finest.height.get(), 480);
    assert_eq!(finest.super_hpad, 16);
    assert_eq!(finest.super_vpad, 16);
    assert_eq!(finest.super_pel, Subpel::Half);
    assert_eq!(finest.super_mode_yuv, MVPlaneSet::from_bits(7).unwrap());
    assert_eq!(finest.super_levels, 8);
    assert_eq!(finest.x_ratio_uv.get(), 2);
    assert_eq!(finest.y_ratio_uv.get(), 2);
    assert_eq!(finest.super_clip.info().format, node.info().format);

    let resolution = match finest.info.resolution {
        Property::Constant(resolution) => resolution,
        Property::Variable => panic!("expected constant resolution"),
    };
    assert_eq!(resolution.width, 1344);
    assert_eq!(resolution.height, 1024);
}

#[test]
fn finest_new_missing_super_props_fails() {
    let format = i32::from(FormatID::from(PresetFormat::YUV420P8));
    let script = format!(
        r#"
import vapoursynth as vs
core = vs.core
clip = core.std.BlankClip(width=672, height=2750, format={format}, length=10)
clip.set_output()
"#
    );
    let env = Environment::from_script(&script).unwrap();
    let (node, _) = env.get_output(0).unwrap();

    let err = match Finest::new(node.clone()) {
        Ok(_) => panic!("expected constructor to fail without super props"),
        Err(err) => err.to_string(),
    };
    assert_eq!(
        err,
        "Finest: required properties not found in first frame of super clip. Maybe clip didn't come from mv.Super? Was the first frame trimmed away?"
    );
}

#[test]
fn merge_4_planes_to_big_interleaves_subpel_windows() {
    let plane = make_test_plane(Subpel::Half, 2, 2);
    let src = vec![
        0u8, 1, 2, 3, // (0, 0)
        10, 11, 12, 13, // (1, 0)
        20, 21, 22, 23, // (0, 1)
        30, 31, 32, 33, // (1, 1)
    ];
    let mut dst = vec![255u8; 16];

    super::merge_4_planes_to_big(&mut dst, NonZeroUsize::new(4).unwrap(), &src, &plane);

    assert_eq!(
        dst,
        vec![0, 10, 1, 11, 20, 30, 21, 31, 2, 12, 3, 13, 22, 32, 23, 33,]
    );
}

#[test]
fn merge_16_planes_to_big_interleaves_subpel_windows() {
    let plane = make_test_plane(Subpel::Quarter, 1, 1);
    let src = (0u8..16).collect::<Vec<_>>();
    let mut dst = vec![255u8; 16];

    super::merge_16_planes_to_big(&mut dst, NonZeroUsize::new(4).unwrap(), &src, &plane);

    assert_eq!(dst, (0u8..16).collect::<Vec<_>>());
}
