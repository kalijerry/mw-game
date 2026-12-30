// 尾部位图与格数据共用同一个绑定，仅在设备分配了完整位图时编入。
const GRID_BRICK_START = GRID_SPAN.x * GRID_SPAN.y * GRID_SPAN.z * 4096;

fn grid_brick_occupied(mask: u32, local: vec3<i32>) -> bool {
    let b = (vec3<u32>(local) >> vec3<u32>(1u)) & vec3(1u);
    return (mask & (1u << (b.x + b.z * 2u + b.y * 4u))) != 0u;
}
