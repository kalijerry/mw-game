// 干船舱：主世界的水面在船舱所在的地方仍有网格，落在干格子里的像素不画。
// 每格一位，按船自己的坐标查，船怎么歪、怎么走，边缘都贴着船壳。数据由 voxel/dry_hulls.rs 写。
struct DryHull {
    into: mat4x4<f32>, // 世界到这艘船的格子坐标，最小一角在原点
    size: vec4<u32>,   // xyz 三个方向各几格，w 从第几个字开始
}
struct DryHulls {
    count: vec4<u32>,  // x 有几艘
    all: array<DryHull, 4>,
    bits: array<vec4<u32>, 1003>,
}
@group(0) @binding(5) var<uniform> dry_hulls: DryHulls;

fn in_dry_hull(world: vec3<f32>) -> bool {
    for (var k = 0u; k < dry_hulls.count.x; k++) {
        let size = dry_hulls.all[k].size;
        let p = (dry_hulls.all[k].into * vec4(world, 1.)).xyz;
        if any(p < vec3(0.)) || any(p >= vec3<f32>(size.xyz)) { continue; }
        let c = vec3<u32>(p);
        let bit = c.x + size.x * (c.y + size.y * c.z);
        let word = size.w + (bit >> 5u);
        if ((dry_hulls.bits[word >> 2u][word & 3u] >> (bit & 31u)) & 1u) != 0u { return true; }
    }
    return false;
}
