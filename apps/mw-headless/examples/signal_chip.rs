//! 芯片推进的耗时：一直在动的芯片，按每 50 毫秒 20 小步算。
//! 运行：`cargo run --release -p mw-headless --example signal_chip`

use mw_signal::{Chip, Design, Dir, Op, Part};
use std::sync::Arc;
use std::time::Instant;

fn main() {
    // 每组一个自振电路，反相器的输出绕回背面，环上另挂一个跟着翻转的元件。
    let mut parts = Vec::new();
    for row in 0..16 {
        for col in 0..16 {
            let at = |x: i32, z: i32| [col * 5 + x, 0, row * 4 + z];
            let gate = |op, dir| Part::Gate { op, dir, delay: 1 };
            parts.push((at(1, 0), gate(Op::Not, Dir::East)));
            parts.push((at(1, 2), gate(Op::Pass, Dir::South)));
            for (x, z) in [(0, 0), (0, 1), (1, 1), (2, 1), (2, 0)] {
                parts.push((at(x, z), Part::Wire { color: 0 }));
            }
        }
    }
    let design = Arc::new(Design::compile(&parts).unwrap());
    println!("{} 格，{} 个元件", parts.len(), design.gates());
    for copies in [1, 100, 1000] {
        let mut chips = vec![Chip::new(design.clone()); copies];
        let mut spent = Vec::new();
        for _ in 0..100 {
            let t = Instant::now();
            let ran: u32 = chips.iter_mut().map(|c| c.run(20)).sum();
            spent.push(t.elapsed());
            assert_eq!(ran, 20 * copies as u32, "芯片应当一直在动");
        }
        spent.sort_unstable();
        println!("{copies} 片：中位 {:?}，最慢 {:?}", spent[50], spent[99]);
    }
}
