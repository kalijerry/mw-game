// 最高档第二步：按几何贴图给每个像素打一次光，写线性亮度。
@group(1) @binding(0) var albedo_map: texture_2d<f32>;
@group(1) @binding(1) var shape_map: texture_2d<f32>;
@group(1) @binding(2) var light_map: texture_2d<f32>;
@group(1) @binding(3) var material_map: texture_2d<f32>;
@group(1) @binding(4) var depth_map: texture_depth_2d;

// 从相机出发、不带世界坐标的镜头参数：离世界原点很远时也不丢精度。
struct Lens {
    corner: vec4<f32>, // 画面左上角方向，沿视线前进一格时的位移
    right: vec4<f32>,  // 横穿整幅画面的位移
    down: vec4<f32>,
    planes: vec4<f32>, // xy 近远裁剪面，z 倒影中真实视点高出多少（平时为 0），w 有间接光输入时为 1
}
@group(0) @binding(1) var<uniform> lens: Lens;

// 像素看到的点，相对相机。
fn from_eye(uv: vec2<f32>, depth: f32) -> vec3<f32> {
    return eye_ray(uv) * ahead_of(depth);
}

fn eye_ray(uv: vec2<f32>) -> vec3<f32> {
    return lens.corner.xyz + lens.right.xyz * uv.x + lens.down.xyz * uv.y;
}

// 深度换算成沿视线方向的格数。
fn ahead_of(depth: f32) -> f32 {
    return lens.planes.x * lens.planes.y / (lens.planes.y - depth * (lens.planes.y - lens.planes.x));
}
