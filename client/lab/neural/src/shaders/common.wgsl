// 各步共用：帧参数、取值与打包。颜色约定同离线训练：按曝光映射到 0..1 的显示空间，记作“显示值”。

struct Pose {
    // 抖动 x、y，历史槽位，这一帧是否在走动。
    a: vec4f,
    // 重投影矩阵的末行。
    z: vec4f,
    // 近、远裁剪面。
    p: vec4f,
}

struct Frame {
    // 输入宽高、输出网格宽高（输入的两倍）。
    size: vec4u,
    // 本帧槽位、上一帧槽位、历史帧数（含本帧）、走动或静止以来的帧数。
    info: vec4u,
    // 清空静止累积、走动、没有上一帧、只做预热不出画面。
    flags: vec4u,
    // 结果贴图的宽高。
    target_size: vec4u,
    pose: array<Pose, 12>,
}

@group(0) @binding(0) var<uniform> frame: Frame;

fn safe_pow(x: f32, e: f32) -> f32 {
    return pow(max(x, 1e-12), e);
}

fn power(v: vec3f, e: f32) -> vec3f {
    return pow(max(v, vec3f(1e-12)), vec3f(e));
}

fn sq(x: f32) -> f32 {
    return x * x;
}

fn leaky(x: f32, slope: f32) -> f32 {
    return select(x * slope, x, x > 0.0);
}
