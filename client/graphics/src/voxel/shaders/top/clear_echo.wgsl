// 冰和玻璃在画面里找倒影。平的冰面映得清楚，步子太粗会漏掉柱子顶这样短的一截，要比水面走得细。
// 大半的反射线一路上什么都碰不到，先看一整段路上最近的东西有多远，碰不到就整段跳过。
// 结果和一步步走完全一样，只是少读深度。
//
// `marks` 的第 0 级记冰背面和水面，往下各级的红是那一片画面里最近的东西有多远，见 voxel/clear/nearest.rs。

// 与 nearest.rs 的 FIRST 相同：最细的一级一个像素盖住 8 个。
const NEAREST_FIRST = 3;
// 线正好压在两格交界上时，换一级去乘，舍入会落到另一格。这段路两头多看这么多个像素，两格都算上。
const NEAREST_SLACK = 0.02;

// 从 `t` 走到 `to` 的一整段，前面都没有东西挡着。
fn echo_clear(l: EchoLine, t: f32, to: f32) -> bool {
    let a = l.foot + l.way * t;
    let b = l.foot + l.way * to;
    let slack = NEAREST_SLACK / l.size;
    let near = min(a, b) - slack;
    let far = max(a, b) + slack;
    let span = (far - near) * l.size;
    let level = max(i32(ceil(log2(max(max(span.x, span.y), 1.)))), NEAREST_FIRST);
    if level >= i32(textureNumLevels(marks)) { return false; }
    // 这一级的一个像素不比这段路短，两头各在一个像素里，中间最多就这四个。
    // 大小自己算：相邻像素要的级不同时，有的驱动问出来的大小会串。
    let size = max(vec2<i32>(l.size) >> vec2(u32(level)), vec2(1));
    let last = size - 1;
    let low = clamp(vec2<i32>(near * vec2<f32>(size)), vec2(0), last);
    let high = clamp(vec2<i32>(far * vec2<f32>(size)), vec2(0), last);
    var nearest = min(textureLoad(marks, low, level).x, textureLoad(marks, high, level).x);
    nearest = min(nearest, min(textureLoad(marks, vec2(low.x, high.y), level).x, textureLoad(marks, vec2(high.x, low.y), level).x));
    // 远近沿途只增或只减，最远的一定在某一头。
    return max(echo_ahead(l, t), echo_ahead(l, to)) < nearest;
}

// `steps` 要写常数。
fn clear_echo(start: vec3<f32>, dir: vec3<f32>, steps: i32) -> Echo {
    let none = Echo(vec3(0.), 0., 0., vec3(0.));
    if steps == 0 { return none; }
    let line = echo_line(start, dir, 0.);
    if line.lost { return none; }
    var walk = EchoWalk(0., line.near, false);
    var k = 1;
    while k <= steps + 1 {
        let t = echo_along(line, k, 1., steps);
        // 先试 32 步，不行再试 8 步，都不行才一步步走。
        var skipped = false;
        for (var many = 32; many >= 8; many /= 4) {
            if (k - 1) % many != 0 || k + many - 1 > steps { continue; }
            let to = echo_along(line, k + many - 1, 1., steps);
            if echo_clear(line, t, to) {
                walk = EchoWalk(to, echo_ahead(line, to), false);
                k += many;
                skipped = true;
                break;
            }
        }
        if skipped { continue; }
        let hit = echo_step(line, &walk, t);
        if hit.z >= 0. { return found(hit.xy, hit.z); }
        k++;
    }
    return none;
}
