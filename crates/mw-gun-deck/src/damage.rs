//! 没装甲的船中弹时打掉哪些格。装甲船走装甲规则，不用这里。

use mw_gunnery::{Hull, ShellImpact, ShellKind};

/// 每格等效厚度消耗的侵彻能力。
const PER_CELL: f32 = 0.45;

/// 高爆弹的爆炸半径里只有这一比例能拆掉没装甲的方块。
const BLAST_REACH: f32 = 0.7;

/// 这一发打掉的船体局部格，只列实心格，按打中顺序或距离排序。
#[must_use]
pub fn broken_cells(hull: &dyn Hull, cell: [i32; 3], impact: &ShellImpact) -> Vec<[i32; 3]> {
    match impact.kind {
        ShellKind::Ap => pierce(hull, cell, impact),
        ShellKind::He | ShellKind::Shock => burst(hull, cell, impact.blast_radius * BLAST_REACH),
    }
}

/// 穿甲弹沿弹道向里打，一格一格耗掉侵彻能力。
fn pierce(hull: &dyn Hull, first: [i32; 3], impact: &ShellImpact) -> Vec<[i32; 3]> {
    let most = (impact.penetration / PER_CELL).floor() as usize;
    let mut out = Vec::new();
    let mut at = impact.ray_origin;
    // 每次走四分之一格，走过的格子不重复记。
    for _ in 0..64 {
        let here = at.map(|v| v.floor() as i32);
        if out.len() >= most {
            break;
        }
        if hull.solid(here) && !out.contains(&here) {
            out.push(here);
        }
        at = [0, 1, 2].map(|a| at[a] + impact.ray_dir[a] * 0.25);
    }
    if out.is_empty() && most > 0 && hull.solid(first) {
        out.push(first);
    }
    out
}

fn burst(hull: &dyn Hull, mid: [i32; 3], radius: f32) -> Vec<[i32; 3]> {
    let reach = radius.ceil() as i32;
    let mut out = Vec::new();
    for x in -reach..=reach {
        for y in -reach..=reach {
            for z in -reach..=reach {
                let far = (x * x + y * y + z * z) as f32;
                let cell = [mid[0] + x, mid[1] + y, mid[2] + z];
                if far <= radius * radius && hull.solid(cell) {
                    out.push((x * x + y * y + z * z, cell));
                }
            }
        }
    }
    out.sort_unstable();
    out.into_iter().map(|(_, c)| c).collect()
}
