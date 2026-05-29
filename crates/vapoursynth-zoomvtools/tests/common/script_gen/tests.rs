use super::*;

#[test]
fn prefixed_kwargs_omits_empty_prefix() {
    assert_eq!(prefixed_kwargs(String::new()), "");
    assert_eq!(prefixed_kwargs("thscd1=1".to_owned()), ", thscd1=1");
}

#[test]
fn bidirectional_flow_fps_script_sets_source_output() {
    let clip = TestClipConfig {
        width: 320,
        height: 240,
        format: "vs.YUV420P8",
        length: 10,
        content_type: ClipContentType::MovingBox {
            speed_x: 2,
            speed_y: 1,
        },
    };

    let script = generate_flow_fps_comparison_script(
        &clip,
        &FilterParams::default(),
        &FilterParams::default(),
        &FilterParams {
            num: Some(48),
            den: Some(1),
            ..Default::default()
        },
    );

    assert!(script.contains("clip = core.std.AssumeFPS(clip, fpsnum=24, fpsden=1)"));
    assert!(script.contains("c_out = core.mv.FlowFPS"));
    assert!(script.contains("r_out = core.zoomv.FlowFPS"));
    assert!(script.contains("clip.set_output(2)"));
    assert!(script.contains("num=48, den=1"));
}
