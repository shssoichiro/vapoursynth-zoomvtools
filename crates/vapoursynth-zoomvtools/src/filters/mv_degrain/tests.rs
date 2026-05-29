#![allow(clippy::unwrap_used, reason = "allow in test files")]

use vapoursynth::{
    format::{FormatID, PresetFormat},
    frame::FrameRef,
    prelude::Environment,
};

use super::Degrain;
use crate::util::plane_with_padding;

fn assert_frames_equal(src: &FrameRef<'_>, other: &FrameRef<'_>) {
    for plane in 0..3 {
        let src_plane = plane_with_padding::<u8>(src, plane).unwrap();
        let other_plane = plane_with_padding::<u8>(other, plane).unwrap();
        let width = src.width(plane);
        let height = src.height(plane);
        let stride = src.stride(plane);
        for row in 0..height {
            let start = row * stride;
            let end = start + width;
            let src_row = src_plane
                .get(start..end)
                .expect("source row must fit within padded plane");
            let other_row = other_plane
                .get(start..end)
                .expect("comparison row must fit within padded plane");
            assert_eq!(src_row, other_row, "plane {plane} row {row} differed");
        }
    }
}

fn degrain_env() -> Environment {
    let format = i32::from(FormatID::from(PresetFormat::YUV420P8));
    let script = format!(
        r#"
import vapoursynth as vs
core = vs.core

clip = core.std.BlankClip(width=64, height=64, format={format}, length=8, color=[23, 128, 128])
super_clip = core.zoomv.Super(clip)
mvbw = core.zoomv.Analyse(super_clip, isb=True, delta=1)
mvfw = core.zoomv.Analyse(super_clip, isb=False, delta=1)

clip.set_output(0)
super_clip.set_output(1)
mvbw.set_output(2)
mvfw.set_output(3)
"#,
    );

    Environment::from_script(&script).unwrap()
}

#[test]
fn degrain_wrapper_limit_zero_preserves_source_frame() {
    let format = i32::from(FormatID::from(PresetFormat::YUV420P8));
    let script = format!(
        r#"
import vapoursynth as vs
core = vs.core

clip = core.std.BlankClip(width=64, height=64, format={format}, length=8, color=[23, 128, 128])
super_clip = core.zoomv.Super(clip)
mvbw = core.zoomv.Analyse(super_clip, isb=True, delta=1)
mvfw = core.zoomv.Analyse(super_clip, isb=False, delta=1)
degrain = core.zoomv.Degrain1(clip, super_clip, mvbw, mvfw, limit=0, limitc=0)

clip.set_output(0)
degrain.set_output(1)
"#,
    );
    let env = Environment::from_script(&script).unwrap();
    let (src_node, _) = env.get_output(0).unwrap();
    let (degrain_node, _) = env.get_output(1).unwrap();

    let src = src_node.get_frame(3).unwrap();
    let degrain = degrain_node.get_frame(3).unwrap();

    assert_frames_equal(&src, &degrain);
}

#[test]
fn degrain_new_rejects_negative_thsad() {
    let format = i32::from(FormatID::from(PresetFormat::YUV420P8));
    let script = format!(
        r#"
import vapoursynth as vs
core = vs.core
clip = core.std.BlankClip(width=64, height=64, format={format}, length=4)
clip.set_output()
"#,
    );
    let env = Environment::from_script(&script).unwrap();
    let (node, _) = env.get_output(0).unwrap();

    let result = Degrain::<1>::new(
        node.clone(),
        node.clone(),
        [node.clone()],
        [node],
        Some(-1),
        None,
        None,
        None,
        None,
        None,
        None,
    );
    let err = match result {
        Ok(_) => panic!("expected constructor to fail for negative thsad"),
        Err(err) => err.to_string(),
    };

    assert_eq!(err, "Degrain: thsad must be non-negative.");
}

#[test]
fn degrain_new_rejects_negative_thsadc() {
    let format = i32::from(FormatID::from(PresetFormat::YUV420P8));
    let script = format!(
        r#"
import vapoursynth as vs
core = vs.core
clip = core.std.BlankClip(width=64, height=64, format={format}, length=4)
clip.set_output()
"#,
    );
    let env = Environment::from_script(&script).unwrap();
    let (node, _) = env.get_output(0).unwrap();

    let result = Degrain::<1>::new(
        node.clone(),
        node.clone(),
        [node.clone()],
        [node],
        None,
        Some(-1),
        None,
        None,
        None,
        None,
        None,
    );
    let err = match result {
        Ok(_) => panic!("expected constructor to fail for negative thsadc"),
        Err(err) => err.to_string(),
    };

    assert_eq!(err, "Degrain: thsadc must be non-negative.");
}

#[test]
fn degrain_new_rejects_negative_limit() {
    let format = i32::from(FormatID::from(PresetFormat::YUV420P8));
    let script = format!(
        r#"
import vapoursynth as vs
core = vs.core
clip = core.std.BlankClip(width=64, height=64, format={format}, length=4)
clip.set_output()
"#,
    );
    let env = Environment::from_script(&script).unwrap();
    let (node, _) = env.get_output(0).unwrap();

    let result = Degrain::<1>::new(
        node.clone(),
        node.clone(),
        [node.clone()],
        [node],
        None,
        None,
        None,
        Some(-1),
        None,
        None,
        None,
    );
    let err = match result {
        Ok(_) => panic!("expected constructor to fail for negative limit"),
        Err(err) => err.to_string(),
    };

    assert_eq!(err, "Degrain: limit must be non-negative.");
}

#[test]
fn degrain_new_rejects_negative_limitc() {
    let format = i32::from(FormatID::from(PresetFormat::YUV420P8));
    let script = format!(
        r#"
import vapoursynth as vs
core = vs.core
clip = core.std.BlankClip(width=64, height=64, format={format}, length=4)
clip.set_output()
"#,
    );
    let env = Environment::from_script(&script).unwrap();
    let (node, _) = env.get_output(0).unwrap();

    let result = Degrain::<1>::new(
        node.clone(),
        node.clone(),
        [node.clone()],
        [node],
        None,
        None,
        None,
        None,
        Some(-1),
        None,
        None,
    );
    let err = match result {
        Ok(_) => panic!("expected constructor to fail for negative limitc"),
        Err(err) => err.to_string(),
    };

    assert_eq!(err, "Degrain: limitc must be non-negative.");
}

#[test]
fn degrain_new_rejects_limit_above_u16_max() {
    let env = degrain_env();
    let (clip, _) = env.get_output(0).unwrap();
    let (super_clip, _) = env.get_output(1).unwrap();
    let (mvbw, _) = env.get_output(2).unwrap();
    let (mvfw, _) = env.get_output(3).unwrap();

    let result = Degrain::<1>::new(
        clip,
        super_clip,
        [mvbw],
        [mvfw],
        None,
        None,
        None,
        Some(i64::from(u16::MAX) + 1),
        None,
        None,
        None,
    );
    let err = match result {
        Ok(_) => panic!("expected constructor to fail for oversized limit"),
        Err(err) => err.to_string(),
    };

    assert_eq!(err, "Degrain: limit must be at most 65535.");
}

#[test]
fn degrain_new_rejects_limitc_above_u16_max() {
    let env = degrain_env();
    let (clip, _) = env.get_output(0).unwrap();
    let (super_clip, _) = env.get_output(1).unwrap();
    let (mvbw, _) = env.get_output(2).unwrap();
    let (mvfw, _) = env.get_output(3).unwrap();

    let result = Degrain::<1>::new(
        clip,
        super_clip,
        [mvbw],
        [mvfw],
        None,
        None,
        None,
        None,
        Some(i64::from(u16::MAX) + 1),
        None,
        None,
    );
    let err = match result {
        Ok(_) => panic!("expected constructor to fail for oversized limitc"),
        Err(err) => err.to_string(),
    };

    assert_eq!(err, "Degrain: limitc must be at most 65535.");
}

#[test]
fn degrain_new_rejects_unsupported_format_before_default_limit_math() {
    let script = r#"
import vapoursynth as vs
core = vs.core

clip = core.std.BlankClip(width=64, height=64, format=vs.RGBS, length=8)
reference = core.std.BlankClip(width=64, height=64, format=vs.YUV420P8, length=8)
super_clip = core.zoomv.Super(reference)
mvbw = core.zoomv.Analyse(super_clip, isb=True, delta=1)
mvfw = core.zoomv.Analyse(super_clip, isb=False, delta=1)

clip.set_output(0)
super_clip.set_output(1)
mvbw.set_output(2)
mvfw.set_output(3)
"#;
    let env = Environment::from_script(script).unwrap();
    let (clip, _) = env.get_output(0).unwrap();
    let (super_clip, _) = env.get_output(1).unwrap();
    let (mvbw, _) = env.get_output(2).unwrap();
    let (mvfw, _) = env.get_output(3).unwrap();

    let result = std::panic::catch_unwind(|| {
        Degrain::<1>::new(
            clip,
            super_clip,
            [mvbw],
            [mvfw],
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        )
    });

    let err = match result {
        Ok(Ok(_)) => panic!("expected constructor to reject unsupported format"),
        Ok(Err(err)) => err.to_string(),
        Err(_) => panic!("expected constructor to return an error instead of panicking"),
    };

    assert_eq!(err, "Degrain: input clip must be 8-16 bits");
}
