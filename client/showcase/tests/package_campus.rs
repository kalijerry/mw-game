//! 封装厂区整厂运行核对：塑封测试车间的成品柜收到二代芯片，先进封装车间的成品柜同时收到三、四代芯片。

use mw_showcase::{campus, world};
use mw_world::{coord, Coord};
use mw_worldgen::{FLAT_PRESET, FLAT_SURFACE};

/// 两座成品柜和里面该有的芯片。
const WANT: [([i32; 3], &str); 3] = [
    ([-36, 1, -35], "ic_g2"),
    ([38, 1, -116], "ic_g3"),
    ([38, 1, -116], "ic_g4"),
];
/// 最多再走这么多次一千拍（每次 50 秒）。
const ROUNDS: usize = 10;

fn at([x, y, z]: [i32; 3]) -> [Coord; 3] {
    [coord(x), coord(FLAT_SURFACE as i32 + y), coord(z)]
}

#[test]
fn package_campus_outputs_mold_and_advanced_chips() {
    let dir = std::env::temp_dir().join(format!("mw-package-campus-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let counts = world::create(&dir, FLAT_PRESET, |scene| {
        campus::stage(scene, "package")?;
        let mut counts = [0; 3];
        for _ in 0..ROUNDS {
            for (n, (cell, key)) in counts.iter_mut().zip(WANT) {
                *n = scene.count(at(cell), key)?;
            }
            if counts.iter().all(|&n| n > 0) {
                break;
            }
            scene.beats(1000)?;
        }
        Ok(counts)
    });
    let counts = counts.unwrap();
    assert!(
        counts.iter().all(|&n| n > 0),
        "ic_g2、ic_g3、ic_g4：{counts:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
