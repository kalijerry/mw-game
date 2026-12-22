//! 运动信息的着色器和主着色器对得上。
/// 摆动的算式在主着色器和运动通道各有一份，差一点运动信息就错。
#[test]
fn plants_and_water_move_as_in_the_main_shader() {
    let body = |source: &str| -> Vec<String> {
        source
            .lines()
            .map(|l| l.trim().to_owned())
            .filter(|l| l.contains("n(t *") || l.contains("s(t *"))
            .collect()
    };
    let motion = body(include_str!("motion.wgsl"));
    assert_eq!(motion.len(), 3);
    assert_eq!(motion, body(include_str!("voxel/shaders/surface.wgsl")));
}

/// 着色器里 `const 名字 = 数值;` 的数值。
fn constant(source: &str, name: &str) -> f64 {
    let start = format!("const {name} = ");
    let line = source.lines().find_map(|l| l.strip_prefix(&start));
    line.unwrap().trim_end_matches(';').parse().unwrap()
}

/// 渲染原点每次挪 4096 格的倍数。摆动在 4096 格里转整圈、雨的盒子排整数个，图案才不会跳。
#[test]
fn patterns_repeat_every_time_the_origin_moves() {
    let whole = |n: f64| (n - n.round()).abs() < 1e-3;
    let main = include_str!("voxel/shaders/surface.wgsl");
    for name in ["SWAY_X", "SWAY_Z"] {
        let turn = constant(main, name);
        assert!(whole(turn * 4096. / std::f64::consts::TAU), "{name}");
        for other in [
            include_str!("motion.wgsl"),
            include_str!("voxel/voxel.wgsl"),
        ] {
            assert_eq!(constant(other, name), turn, "{name}");
        }
    }
    let rain = include_str!("voxel/shaders/rain.wgsl");
    let sides = rain
        .lines()
        .find_map(|l| l.strip_prefix("const BOX = vec3("));
    let sides: Vec<f64> = sides
        .unwrap()
        .trim_end_matches(");")
        .split(", ")
        .map(|n| n.parse().unwrap())
        .collect();
    assert!(
        whole(4096. / sides[0]) && whole(4096. / sides[2]),
        "{sides:?}"
    );
}
