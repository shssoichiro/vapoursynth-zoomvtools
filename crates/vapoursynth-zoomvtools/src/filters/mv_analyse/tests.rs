#![allow(clippy::unwrap_used, reason = "allow in test files")]

use vapoursynth::{
    format::{FormatID, PresetFormat},
    prelude::Environment,
};
use zoomvtools::{MVAnalysisData, PROP_MVANALYSISDATA};

#[test]
fn analyse_wrapper_emits_vector_metadata_props() {
    let format = i32::from(FormatID::from(PresetFormat::YUV420P8));
    let script = format!(
        r#"
import vapoursynth as vs
core = vs.core
clip = core.std.BlankClip(width=64, height=48, format={format}, length=4)
super_clip = core.zoomv.Super(clip)
vectors = core.zoomv.Analyse(super_clip, isb=True, delta=2)
vectors.set_output()
"#,
    );
    let env = Environment::from_script(&script).unwrap();
    let (node, _) = env.get_output(0).unwrap();
    let frame = node.get_frame(0).unwrap();
    let analysis = MVAnalysisData::from_bytes(
        frame.props().get_data(PROP_MVANALYSISDATA).unwrap(),
        "Analyse",
        "vectors",
    )
    .unwrap();

    assert!(analysis.is_backward);
    assert_eq!(analysis.delta_frame, 2);
    assert_eq!(analysis.width.get(), 64);
    assert_eq!(analysis.height.get(), 48);
}
