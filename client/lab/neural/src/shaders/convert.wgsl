// 引擎给的贴图打包进历史槽位，同时记下这一帧的曝光。

@group(0) @binding(1) var color_in: texture_2d<f32>;
@group(0) @binding(2) var depth_in: texture_depth_2d;
@group(0) @binding(3) var motion_in: texture_2d<f32>;
@group(0) @binding(4) var reactive_in: texture_2d<f32>;
@group(0) @binding(5) var exposure_in: texture_2d<f32>;
@group(0) @binding(6) var<storage, read_write> history: array<vec4u>;
@group(0) @binding(7) var<storage, read_write> exposure: array<f32>;

@compute @workgroup_size(1)
fn expose() {
    exposure[frame.info.x] = max(textureLoad(exposure_in, vec2i(0), 0).x, 1e-6);
}

@compute @workgroup_size(8, 8)
fn convert(@builtin(global_invocation_id) id: vec3u) {
    let w = frame.size.x;
    let h = frame.size.y;
    if (id.x >= w || id.y >= h) {
        return;
    }
    let at = vec2i(id.xy);
    let light = max(textureLoad(exposure_in, vec2i(0), 0).x, 1e-6);
    let linear = max(textureLoad(color_in, at, 0).rgb, vec3f(0.0)) * light;
    let rgb = power(linear / (1.0 + linear), 1.0 / 2.2);
    let pose = frame.pose[0];
    let near = pose.p.x;
    let far = pose.p.y;
    let d = textureLoad(depth_in, at, 0);
    var depth = near * far / (near + (1.0 - d) * (far - near));
    if (d >= 1.0) {
        depth = 2.0 * far;
    }
    let motion = textureLoad(motion_in, at, 0).xy * vec2f(f32(w), f32(h));
    let reactive = textureLoad(reactive_in, at, 0).x;
    history[frame.info.x * w * h + id.y * w + id.x] = vec4u(
        pack2x16float(rgb.rg),
        pack2x16float(vec2f(rgb.b, reactive)),
        bitcast<u32>(depth),
        pack2x16float(motion),
    );
}
