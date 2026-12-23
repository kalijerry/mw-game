//! 并行熔炉蓝图（尺寸暂定）：宽 7、高 6、深 9 的空心机壳，里面空着，控制器在正面底下正中。
//!
//! 三档控制器共用同一外形，档位只决定一批能吞多少。成形后整个外壳算一台，电缆和进出料口接哪一格都行。

/// 三档控制器方块名。
pub const BULK_FURNACES: [&str; 3] = [
    "base:bulk_furnace_t1",
    "base:bulk_furnace_t2",
    "base:bulk_furnace_t3",
];
/// 机壳方块名。
pub const BULK_FURNACE_CASING: &str = "base:bulk_furnace_casing";

/// 外壳宽、高、深各几格。控制器在正面底下正中。
pub const BULK_FURNACE_SIZE: [i32; 3] = [7, 6, 9];

/// 机壳相对控制器的位置（朝北基准），共 237 格。
pub fn bulk_furnace_casings() -> Vec<[i32; 3]> {
    let [w, h, d] = BULK_FURNACE_SIZE;
    let side = w / 2;
    let mut out = Vec::new();
    for x in -side..=side {
        for y in 0..h {
            for z in 0..d {
                let skin = x.abs() == side || y == 0 || y == h - 1 || z == 0 || z == d - 1;
                if skin && [x, y, z] != [0, 0, 0] {
                    out.push([x, y, z]);
                }
            }
        }
    }
    out
}

/// 蓝图 JSON。
pub fn bulk_furnace_blueprint_json() -> String {
    let controllers: Vec<String> = BULK_FURNACES.iter().map(|k| format!("\"{k}\"")).collect();
    let controllers = controllers.join(",");
    let mut cells = vec![format!(r#"{{"at":[0,0,0],"blocks":[{controllers}]}}"#)];
    for [x, y, z] in bulk_furnace_casings() {
        cells.push(format!(
            r#"{{"at":[{x},{y},{z}],"blocks":["{BULK_FURNACE_CASING}"]}}"#
        ));
    }
    format!(
        r#"{{"id":"base:bulk_furnace","controllers":[{controllers}],"cells":[{}]}}"#,
        cells.join(",")
    )
}
