// 最高档远景水面：重建水底和水体，再交给水面通道画倒影与波纹。
struct SeaFloor { albedo: vec3<f32>, depth: f32, water: vec4<f32> }

fn sea_floor(hit: Ground, beyond: bool) -> SeaFloor {
    let pos = (hit.at.xz - u.field.xy) / u.field.z;
    let cell = vec2<i32>(floor(pos));
    if !beyond && all(cell == clamped(cell)) {
        let c = corners_of(cell);
        let level = max(max(c.water.x, c.water.y), max(c.water.z, c.water.w));
        let same = (c.water == vec4<f32>(level)) & (c.land < c.water);
        let f = fract(pos);
        let cover_of = vec4((1.0 - f.x) * (1.0 - f.y), f.x * (1.0 - f.y), (1.0 - f.x) * f.y, f.x * f.y);
        var w = select(vec4(0.0), cover_of, same);
        // 只在对角碰上的两片水没有共边，由离落点最近的一片着色。
        let opposite = all(same.xw) && !any(same.yz);
        let across = all(same.yz) && !any(same.xw);
        let far_corner = vec4(opposite && w.x < w.w, across && w.y < w.z,
                              across && w.y >= w.z, opposite && w.x >= w.w);
        w = select(w, vec4(0.0), far_corner);
        let cover = dot(w, vec4(1.0));
        if cover > 1e-5 {
            let depth = vec4(level) - c.land;
            // 岸坡的干点仅用于估算水深，水底颜色仍只取相连且同高的湿点。
            let dry = select(vec4(0.0), cover_of, (c.water == vec4(-512.0)) & (depth <= vec4(0.0)));
            let deep = dot(depth, w + dry) / (cover + dot(dry, vec4(1.0)));
            // 在透射只剩少量时淡出水底。深水仍混合水色，但可以省去水底贴图读取。
            let bed_share = 1.0 - smoothstep(24.0, 36.0, deep);
            var rgb = vec3(0.0);
            var water = vec4(0.0);
            for (var k = 0; k < 4; k++) {
                if w[k] <= 0.0 { continue; }
                let at = clamped(cell + vec2(k & 1, k >> 1u));
                if bed_share > 0.0 {
                    let bed = textureLoad(beds, at, 0).rgb;
                    rgb += bed * bed * w[k];
                }
                water += textureLoad(waters, at, 0) * w[k];
            }
            let inv_cover = 1.0 / cover;
            var albedo = vec3(0.0);
            if bed_share > 0.0 { albedo = pow(rgb * inv_cover, vec3(1.1)) * bed_share; }
            return SeaFloor(albedo, deep, water * inv_cover);
        }
    }
    let bed = textureLoad(beds, hit.cell, 0);
    return SeaFloor(pow(bed.rgb, vec3(2.2)), bed.a * 255.0, textureLoad(waters, hit.cell, 0));
}

// 透过海面看见的颜色，水面的反光和波纹由渲染器的水面通道补。a 是 -1 减去有几成像海。
fn under_sea(hit: Ground, beyond: bool) -> vec4<f32> {
    let lit = u.sky_up.rgb + u.main_light.rgb * max(u.sun.y, 0.0);
    // 外圈只有海面，没有水底贴图。
    if hit.cell.x < 0 { return vec4(deep_glow(1.0, vec3(1.0), lit), -2.0); }
    let floor_ = sea_floor(hit, beyond);
    let water = floor_.water;
    let tone = tone_of(water.rgb);
    // 水面比整格低一点，见 `Inbox::sea`。
    let deep = max(floor_.depth - 0.225, 0.0);
    // 四周水面占到这么多开始像海，与 seas.rs 的 `SHARE` 相同。
    let sea = smoothstep(0.55, 0.75, water.a);
    let bent = hit.flat_distance / max(hit.distance, 1e-4) * INTO_WATER;
    let path = deep * inverseSqrt(1.0 - bent * bent);
    let extinct = extinct_in(sea, tone) * 1.7;
    // 用同一条有效往返光程估算水底透射和水体散射。
    let through = exp(-extinct * path);
    let scatter = scatter_in(sea, tone) / extinct;
    return vec4<f32>(mix(scatter, floor_.albedo, through) * lit, -1.0 - sea);
}
