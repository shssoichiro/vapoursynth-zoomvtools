#![allow(clippy::unwrap_used, reason = "allow in test files")]

use vapoursynth::format::{ColorFamily, PresetFormat};

use crate::tests::create_test_env;

#[test]
fn mask_gray_input_adapts_output_shape_to_yuv444() {
    let env = create_test_env(64, 48, PresetFormat::Gray8, 1).unwrap();
    let (node, _) = env.get_output(0).unwrap();
    let core = env.get_core().unwrap();

    let (info, source_plane_count) = super::adapt_output_info(core, node.info()).unwrap();

    assert_eq!(source_plane_count, 1);
    assert_eq!(info.format.color_family(), ColorFamily::YUV);
    assert_eq!(info.format.plane_count(), 3);
    assert_eq!(info.resolution, node.info().resolution);
}
