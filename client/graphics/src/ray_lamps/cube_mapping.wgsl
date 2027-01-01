// 从灯看向像素与从灯发射缓存射线，使用相同的立方体面顺序。
struct CubeDirection {
    face: u32,
    uv: vec2<f32>,
}

fn lamp_cube_address(d: vec3<f32>) -> CubeDirection {
    let a = abs(d);
    if a.x >= max(a.y, a.z) {
        return CubeDirection(select(1u, 0u, d.x >= 0.), d.yz / a.x);
    }
    if a.y >= a.z {
        return CubeDirection(select(3u, 2u, d.y >= 0.), d.xz / a.y);
    }
    return CubeDirection(select(5u, 4u, d.z >= 0.), d.xy / a.z);
}

fn lamp_cube_vector(face: u32, uv: vec2<f32>) -> vec3<f32> {
    let forward = select(-1., 1., (face & 1u) == 0u);
    switch face / 2u {
        case 0u: { return normalize(vec3(forward, uv.x, uv.y)); }
        case 1u: { return normalize(vec3(uv.x, forward, uv.y)); }
        default: { return normalize(vec3(uv.x, uv.y, forward)); }
    }
}

struct LampDirections {
    lamps: array<vec4<f32>, 4>,
    ids: vec4<u32>,
}
