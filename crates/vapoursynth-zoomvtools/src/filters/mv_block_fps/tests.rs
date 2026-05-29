#![allow(clippy::unwrap_used, reason = "allow in test files")]

use anyhow::Result;
use vapoursynth::{
    format::{FormatID, PresetFormat},
    frame::FrameRef,
    prelude::Environment,
};

use super::BlockFPS;
use crate::util::{FrameWindow, plane_with_padding};

fn blank_env() -> Result<Environment> {
    let format = i32::from(FormatID::from(PresetFormat::YUV420P8));
    let script = format!(
        r#"
import vapoursynth as vs
core = vs.core
clip = core.std.BlankClip(width=320, height=240, format={format}, length=10)
clip.set_output()
"#,
    );

    Ok(Environment::from_script(&script)?)
}

fn assert_frames_equal(src: &FrameRef<'_>, other: &FrameRef<'_>) {
    for plane in 0..3 {
        let src_plane = plane_with_padding::<u8>(src, plane).unwrap();
        let other_plane = plane_with_padding::<u8>(other, plane).unwrap();
        assert_eq!(src_plane, other_plane, "plane {plane} differed");
    }
}

#[test]
fn block_fps_new_rejects_mode_out_of_range() {
    let env = blank_env().unwrap();
    let (node, _) = env.get_output(0).unwrap();

    let result = BlockFPS::new(
        node.clone(),
        node.clone(),
        node.clone(),
        node,
        None,
        None,
        Some(9),
        None,
        None,
        None,
        None,
    );
    let err = match result {
        Ok(_) => panic!("expected constructor to fail for out-of-range mode"),
        Err(err) => err.to_string(),
    };

    assert_eq!(err, "BlockFPS: mode must be between 0 and 8 (inclusive).");
}

#[test]
fn block_fps_new_rejects_non_positive_ml() {
    let env = blank_env().unwrap();
    let (node, _) = env.get_output(0).unwrap();

    let result = BlockFPS::new(
        node.clone(),
        node.clone(),
        node.clone(),
        node,
        None,
        None,
        None,
        Some(0.0),
        None,
        None,
        None,
    );
    let err = match result {
        Ok(_) => panic!("expected constructor to fail for non-positive ml"),
        Err(err) => err.to_string(),
    };

    assert_eq!(err, "BlockFPS: ml must be greater than 0.");
}

#[test]
fn block_fps_new_requires_super_props() {
    let env = blank_env().unwrap();
    let (node, _) = env.get_output(0).unwrap();

    let result = BlockFPS::new(
        node.clone(),
        node.clone(),
        node.clone(),
        node,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    );
    let err = match result {
        Ok(_) => panic!("expected constructor to fail without super props"),
        Err(err) => err.to_string(),
    };

    assert_eq!(
        err,
        "BlockFPS: required properties not found in first frame of super clip. Maybe clip didn't come from mv.Super? Was the first frame trimmed away?"
    );
}

#[test]
fn block_fps_new_requires_vector_metadata_after_super_props() {
    let format = i32::from(FormatID::from(PresetFormat::YUV420P8));
    let script = format!(
        r#"
import vapoursynth as vs
core = vs.core
clip = core.std.BlankClip(width=320, height=240, format={format}, length=10)
super_clip = core.std.SetFrameProps(
    clip,
    Super_height=240,
    Super_hpad=16,
    Super_vpad=16,
    Super_pel=1,
    Super_modeyuv=7,
    Super_levels=1,
)
clip.set_output(0)
super_clip.set_output(1)
"#,
    );
    let env = Environment::from_script(&script).unwrap();
    let (clip, _) = env.get_output(0).unwrap();
    let (super_clip, _) = env.get_output(1).unwrap();

    let result = BlockFPS::new(
        clip.clone(),
        super_clip,
        clip.clone(),
        clip,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    );
    let err = match result {
        Ok(_) => panic!("expected constructor to fail without vector metadata"),
        Err(err) => err.to_string(),
    };

    assert_eq!(err, "The requested key wasn't found in the map");
}

#[test]
fn block_fps_render_path_copies_exact_left_frame() {
    let path = super::select_render_path(
        FrameWindow {
            nleft: 3,
            nright: 4,
            time256: 0,
        },
        10,
        true,
        true,
    );

    assert_eq!(path, super::RenderPath::Copy { frame: 3 });
}

#[test]
fn block_fps_render_path_blends_when_vectors_are_unusable() {
    let path = super::select_render_path(
        FrameWindow {
            nleft: 8,
            nright: 9,
            time256: 128,
        },
        10,
        true,
        false,
    );

    assert_eq!(
        path,
        super::RenderPath::FallbackBlend {
            current: 8,
            reference: 9,
            time256: 128,
        }
    );
}

#[test]
fn block_fps_exact_copy_paths_skip_vector_lookup() {
    assert!(!super::requires_vector_lookup(
        FrameWindow {
            nleft: 3,
            nright: 4,
            time256: 0,
        },
        10,
        true,
    ));
    assert!(!super::requires_vector_lookup(
        FrameWindow {
            nleft: 3,
            nright: 4,
            time256: 256,
        },
        10,
        true,
    ));
    assert!(super::requires_vector_lookup(
        FrameWindow {
            nleft: 3,
            nright: 4,
            time256: 128,
        },
        10,
        true,
    ));
}

#[test]
fn block_fps_exact_copy_does_not_require_runtime_vector_props() {
    let format = i32::from(FormatID::from(PresetFormat::YUV420P8));
    let script = format!(
        r#"
import vapoursynth as vs
core = vs.core

clip = core.std.BlankClip(width=64, height=64, format={format}, length=10, fpsnum=24, fpsden=1, color=[23, 120, 200])
super_clip = core.zoomv.Super(clip)
mvbw = core.zoomv.Analyse(super_clip, isb=True, delta=1)
mvfw = core.zoomv.Analyse(super_clip, isb=False, delta=1)
mvbw = core.std.Trim(mvbw, first=0, last=0)
mvfw = core.std.Trim(mvfw, first=0, last=0)
blockfps = core.zoomv.BlockFPS(clip, super_clip, mvbw, mvfw, num=48, den=1, blend=0)

clip.set_output(0)
blockfps.set_output(1)
"#,
    );
    let env = Environment::from_script(&script).unwrap();
    let (src_node, _) = env.get_output(0).unwrap();
    let (blockfps_node, _) = env.get_output(1).unwrap();

    let src = src_node.get_frame(0).unwrap();
    let exact_copy = blockfps_node.get_frame(0).unwrap();

    assert_frames_equal(&src, &exact_copy);
}
