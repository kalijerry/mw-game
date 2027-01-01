// 与 grid/lod 同一布局。完整绑定的槽位数给出两层窗口大小，无需额外的绑定或同步。
// 2048 是原有槽位数。其余是近景数加上 16³、32³ 或 64³ 个远景槽。
fn grid_span(n: u32) -> vec3<i32> {
    switch n {
        case 4160u: { return vec3(4); }
        case 4352u: { return vec3(8, 4, 8); }
        case 33280u: { return vec3(8); }
        case 266240u: { return vec3(16); }
        default: { return vec3(16, 8, 16); }
    }
}

fn grid_volume(n: u32) -> i32 {
    let s = grid_span(n);
    return s.x * s.y * s.z;
}

fn grid_fine_slot(chunk: vec3<i32>, n: u32) -> i32 {
    let span = grid_span(n);
    let w = chunk & (span - vec3(1));
    return w.x + (w.z + w.y * span.z) * span.x;
}

// 优先取已写入的细槽。区块刚进入近景时用远景遮挡填补空档。
fn grid_slot(chunk: vec3<i32>) -> i32 {
    let n = arrayLength(&grid_slots);
    let fine = grid_fine_slot(chunk, n);
    if n <= 2048u { return fine; }
    let entry = grid_slots[fine];
    if all(entry.chunk == chunk) && entry.mask.w != 0u { return fine; }
    let width = select(select(16, 32, n > 8192u), 64, n > 65536u);
    let w = chunk & vec3(width - 1);
    return grid_volume(n) + w.x + (w.z + w.y * width) * width;
}

// 负 filled 的绝对值为材质对的首字。先查 2³ 子砖，空的不用取材质。
fn grid_coarse(v: vec3<i32>, entry: GridSlot) -> u32 {
    let light = entry.mask.w & 0xff0000u;
    if entry.filled == 0 { return light; }
    let b = vec3<u32>(v & vec3(15)) >> vec3(2u);
    let bit = b.x + b.z * 4u + b.y * 16u;
    let sub = u32((v.x >> 1) & 1) | u32(v.z & 2) | u32((v.y & 2) << 1);
    let base = u32(-entry.filled);
    let mask = grid_cells[base + 32u + bit / 4u];
    if (mask & (1u << (sub + (bit & 3u) * 8u))) == 0u { return light; }
    let pair = grid_cells[base + bit / 2u];
    return light | ((pair >> ((bit & 1u) * 16u)) & 0xffffu);
}
