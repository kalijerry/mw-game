// 远景逐方块窗口和方块材质数组。坐标均与 u.eye、u.field 同一浮动原点。
@group(0) @binding(13) var surface_tiles: texture_2d_array<f32>;
@group(0) @binding(14) var trilinear: sampler;
@group(0) @binding(15) var columns: texture_2d<u32>;

fn local_block(cell: vec2<i32>, block: vec2<f32>) -> vec2<f32> {
    return (u.field.xy - u.surface.xy) + vec2<f32>(cell) * u.field.z + block;
}

// 254 是已确认建筑的顶面标记，不能让自然地表盖掉其高度或材质。
fn built_here(cell: vec2<i32>) -> bool {
    return u32(round(textureLoad(colors, cell, 0).a * 255.0)) == 254u;
}

fn precise_column(cell: vec2<i32>, block: vec2<f32>) -> vec4<u32> {
    let q = local_block(cell, block);
    if (any(q < vec2(0.0)) || any(q >= vec2(u.surface.z))) { return vec4(0u); }
    return textureLoad(columns, vec2<i32>(q), 0);
}

// 窗口和高度场都沿四格边界对齐，更粗层的原点可能相差半格，至多跨四个包围盒。
fn surface_bound(top: f32, p: vec2<f32>, width: f32) -> f32 {
    if (u.surface.z <= 0.0 || top >= u.surface.w) { return top; }
    let stride = width * u.field.z;
    let corner = u.field.xy - u.surface.xy + floor(p / width) * stride;
    if (any(corner >= vec2(u.surface.z)) || any(corner + stride <= vec2(0.0))) { return top; }
    if (stride >= u.surface.z) { return max(top, u.surface.w); }
    let mip = i32(firstLeadingBit(u32(stride)));
    let start = vec2<i32>(max(corner, vec2(0.0)) / stride);
    let end = vec2<i32>((min(corner + stride, vec2(u.surface.z)) - 1.0) / stride);
    var high = textureLoad(columns, start, mip).r;
    if (end.x != start.x) { high = max(high, textureLoad(columns, vec2(end.x, start.y), mip).r); }
    if (end.y != start.y) {
        high = max(high, textureLoad(columns, vec2(start.x, end.y), mip).r);
        if (end.x != start.x) { high = max(high, textureLoad(columns, end, mip).r); }
    }
    return max(top, f32(high) - 32768.0);
}

// 近景规则：水平面沿 +X、+Z，侧面面向观察者时 U 向右，V 向下。
// 每个方块重复一次，浮点原点只按整格平移，不影响相位。
fn textured_color(cell: vec2<i32>, block: vec2<f32>, height: f32,
    face: vec3<f32>, at: vec3<f32>, footprint: f32) -> vec3<f32> {
    let base = ground_color(cell, block, height);
    if (built_here(cell)) { return textureLoad(colors, cell, 0).rgb; }
    if (u.controls.y <= 0.0 || u.surface.z <= 0.0 || footprint >= 1.5) { return base; }
    let tile = precise_column(cell, block).r;
    let layer = select(tile >> 24u, (tile >> 16u) & 255u, face.y != 0.0);
    if (layer == 0u || layer >= textureNumLayers(surface_tiles)) { return base; }
    let side = vec2(at.x * face.z - at.z * face.x, -at.y);
    let uv = select(side, at.xz, face.y != 0.0);
    let ray = at - u.eye.xyz;
    let facing = abs(dot(face, ray)) * inverseSqrt(max(dot(ray, ray), 1e-8));
    let size = f32(textureDimensions(surface_tiles, 0).x);
    let width = max(1.0, footprint * size / max(facing, 0.2));
    let mip = clamp(log2(width), 0.0, f32(textureNumLevels(surface_tiles) - 1u));
    let material = textureSampleLevel(surface_tiles, trilinear, fract(uv), i32(layer), mip);
    let q = local_block(cell, block);
    let edge = min(q, vec2(u.surface.z) - q);
    let weight = smoothstep(0.0, 24.0, min(edge.x, edge.y)) * (1.0 - smoothstep(0.65, 1.5, footprint));
    let linear = mix(pow(base, vec3(2.2)), material.rgb, weight * material.a);
    return pow(max(linear, vec3(0.0)), vec3(1.0 / 2.2));
}

// 洞内保留顶板、地板。斜向向下和向上都只认先穿入的岩壁。
fn rock_hit(top: f32, hole: u32, y0: f32, y1: f32, climb: f32, t: f32) -> Cross {
    let ceiling = top - f32((hole >> 21u) & 31u);
    let bottom = ceiling - f32(hole >> 26u);
    let roof = crossing(vec2(ceiling, top), y0, y1, climb, t);
    let floor_hit = crossing(vec2(-1e5, bottom), y0, y1, climb, t);
    if (floor_hit.t >= 0.0 && (roof.t < 0.0 || floor_hit.t < roof.t)) { return floor_hit; }
    return roof;
}

// 从侧面进入树冠空隙时按行进方向跳到下一层有叶片的格，不把层间空隙涂实。
fn leaf_hit(col: vec4<u32>, ground_top: f32, y0: f32, y1: f32, climb: f32, t: f32) -> Cross {
    let high = f32(col.g >> 16u) - 32768.0;
    let low = max(ground_top, f32(col.g & 65535u) - 32768.0);
    var hit = crossing(vec2(low, high), y0, y1, climb, t);
    if (!hit.from_side || y0 <= high - 16.0) { return hit; }
    let depth = u32(clamp(floor(high - y0), 0.0, 15.0));
    let mask = col.b >> 16u;
    if ((mask & (1u << depth)) != 0u) { return hit; }
    if (climb > 0.0) {
        let above = mask & ((1u << depth) - 1u);
        if (above == 0u) { return Cross(-1.0, false); }
        let base = high - 1.0 - f32(firstLeadingBit(above));
        return crossing(vec2(max(low, base), base + 1.0), y0, y1, climb, t);
    }
    let below = mask >> depth;
    var next = high - 16.0;
    if (below != 0u) { next = high - f32(depth + firstTrailingBit(below)); }
    return crossing(vec2(low, next), y0, y1, climb, t);
}

fn canopy_shadow(cell: vec2<i32>, local: vec2<f32>, col: vec4<u32>, footprint: f32) -> f32 {
    let day = smoothstep(0.08, 0.30, u.sun.y);
    let overhead = select(0.0, 0.15, col.g != 0u);
    var shade = overhead;
    if (day > 0.0) {
        let probe = local + u.sun.xz * (3.2 / max(u.sun.y, 0.68));
        if (precise_column(cell, probe).g != 0u) { shade = max(shade, 0.27 * day); }
    }
    return 1.0 - shade * (1.0 - smoothstep(0.75, 2.0, footprint));
}
