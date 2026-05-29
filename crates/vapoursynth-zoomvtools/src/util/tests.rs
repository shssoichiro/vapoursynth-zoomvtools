#![allow(clippy::unwrap_used, reason = "allow in test files")]

use vapoursynth::format::PresetFormat;

use crate::tests::create_test_env;

#[test]
fn frame_view_from_vs_converts_u16_stride_to_pixels() {
    let env = create_test_env(18, 10, PresetFormat::YUV420P16, 1).unwrap();
    let (node, _) = env.get_output(0).unwrap();
    let frame = node.get_frame(0).unwrap();

    let view = super::frame_view_from_vs::<u16>(&frame, 3).unwrap();

    assert_eq!(view.plane_count(), 3);
    assert_eq!(
        view.pitch_for_plane(0).unwrap().get(),
        frame.stride(0) / size_of::<u16>()
    );
    assert_eq!(
        view.pitch_for_plane(1).unwrap().get(),
        frame.stride(1) / size_of::<u16>()
    );
    assert_eq!(
        view.pitch_for_plane(2).unwrap().get(),
        frame.stride(2) / size_of::<u16>()
    );
}
