//! 多种子流向、溢流面与侵蚀回归。用给定水位的淹没连通域独立检验出水口。
use mw_world::{Coord, Registry};
use mw_worldgen::{
    landscape::{self, Definition},
    massif::FlowNode,
    Palette, WorldGen,
};

const SIDE: usize = 97;

fn nodes(seed: i64, def: &Definition) -> Vec<FlowNode> {
    let palette = Palette::register(&mut Registry::new()).unwrap();
    let world = WorldGen::mountains(seed, palette, def).unwrap();
    world.height.mountains().unwrap().atlas().drainage(0, 0)
}

fn edge(i: usize) -> bool {
    [i % SIDE, i / SIDE]
        .iter()
        .any(|&u| u == 0 || u == SIDE - 1)
}

fn inundation(grid: &[FlowNode], level: Coord, seed: i64) {
    // 从海边所有可淹没的格出发。这里仅读取床高，不依赖 next、spill 或汇流顺序。
    let mut reached = vec![false; grid.len()];
    let mut stack = Vec::new();
    for (i, n) in grid.iter().enumerate() {
        if edge(i) && n.bed <= level {
            reached[i] = true;
            stack.push(i);
        }
    }
    while let Some(i) = stack.pop() {
        let (x, z) = (i % SIDE, i / SIDE);
        for row in z.saturating_sub(1)..=(z + 1).min(SIDE - 1) {
            for col in x.saturating_sub(1)..=(x + 1).min(SIDE - 1) {
                let j = row * SIDE + col;
                if !reached[j] && grid[j].bed <= level {
                    reached[j] = true;
                    stack.push(j);
                }
            }
        }
    }
    for (i, wet) in reached.iter().enumerate() {
        assert_eq!(
            *wet,
            grid[i].spill <= level,
            "种子 {seed} 节点 {i} 水位 {level} 溢流错误"
        );
    }
}

#[test]
fn all_tributaries_descend_into_a_lake_or_sea() {
    let def = landscape::builtin();
    let mut intact = def.clone();
    for r in &mut intact.recipes {
        r.erosion = 0;
    }
    let sea = def.sea;
    let mut outlets = 0;
    let mut lakes = 0;
    let mut gentle = 0;
    for seed in [42, 0, 1, -12345, 7, 2718, 349, i64::MIN, i64::MAX] {
        let grid = nodes(seed, &def);
        let before = nodes(seed, &intact);
        assert_eq!(grid.len(), SIDE * SIDE);
        let mut cuts = 0;
        let mut upstream = vec![0; grid.len()];
        let mut checks = vec![sea, sea + 1, sea + 40, sea + 180, sea + 420];
        for (i, n) in grid.iter().enumerate() {
            assert!(
                n.bed <= before[i].bed,
                "种子 {seed} 节点 {i} 侵蚀抬高了地面"
            );
            cuts += usize::from(n.bed < before[i].bed);
            assert!(n.spill >= n.bed.max(sea));
            assert_eq!(n.head.div_euclid(16384), i128::from(n.spill));
            if n.spill == sea {
                continue;
            }
            let d = grid[n.next];
            assert!(
                (i % SIDE).abs_diff(n.next % SIDE) <= 1 && (i / SIDE).abs_diff(n.next / SIDE) <= 1
            );
            assert!(
                n.head > d.head && n.spill >= d.spill,
                "种子 {seed} 节点 {i} 水流爬坡或被强制抹平"
            );
            assert!(d.rain > n.rain, "种子 {seed} 节点 {i} 汇流量丢失");
            if n.bed < n.spill {
                checks.extend([n.spill - 1, n.spill]);
            }
            if n.rain < 1000 {
                continue;
            }
            upstream[n.next] += 1;
            if n.spill == d.spill && n.bed == n.spill {
                gentle += 1;
            }
            // 水头递减确保无环，逐条追到实际出口，不能在干地提前停止。
            let mut at = i;
            let mut steps = 0;
            loop {
                let p = grid[at];
                if p.spill == sea {
                    outlets += 1;
                    break;
                }
                if p.bed < p.spill {
                    lakes += 1;
                    break;
                }
                assert!(p.rain >= 1000 && steps < grid.len());
                at = p.next;
                steps += 1;
            }
        }
        assert!(
            cuts > 50 && upstream.iter().any(|&count| count >= 2),
            "种子 {seed} 没有形成汇流或侵蚀"
        );
        checks.sort_unstable();
        checks.dedup();
        for level in checks {
            inundation(&grid, level, seed);
        }
    }
    assert!(
        outlets > 100 && lakes > 100 && gentle > 20,
        "应同时覆盖宽缓河段、入湖与入海"
    );
}
