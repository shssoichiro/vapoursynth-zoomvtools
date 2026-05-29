#![allow(clippy::unwrap_used, reason = "allow in test files")]

use vapoursynth::{
    format::{FormatID, PresetFormat},
    frame::FrameRef,
    prelude::Environment,
};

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
            assert_eq!(
                &src_plane[start..end],
                &other_plane[start..end],
                "plane {plane} row {row} differed"
            );
        }
    }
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
