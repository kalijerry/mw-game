//! 同一艘船可以同时有普通方块和钢板。装甲解算器独占钢板的损伤。

use mw_gunnery::{trace_impact, Hull, ShellImpact, ShellKind};

/// 每格等效厚度消耗的侵彻能力。
const PER_CELL: f32 = 0.45;

/// 高爆弹的爆炸半径里只有这一比例能拆掉没装甲的方块。
const BLAST_REACH: f32 = 0.7;

/// 一次命中的两条结算路径，坐标都在船体局部空间。
#[derive(Debug, Default)]
pub struct HullDamage {
    /// 第一块受击钢板及交给装甲的载荷。
    pub plate: Option<([i32; 3], ShellImpact)>,
    /// 可直接打掉的普通格，保留弹道顺序或到爆心的距离顺序。
    pub debris: Vec<[i32; 3]>,
}

/// 沿用无装甲船的伤害范围，在装甲处截住穿甲弹。高爆弹只把正中的钢板
/// 交给装甲解算一次，邻格钢板是否受损由解算器决定。
#[must_use]
pub fn hull_damage(
    hull: &dyn Hull,
    first: [i32; 3],
    impact: ShellImpact,
    is_plate: impl Fn([i32; 3]) -> bool,
) -> HullDamage {
    if impact.kind == ShellKind::Ap {
        return pierce(hull, first, impact, is_plate);
    }
    let plate = is_plate(first).then_some((first, impact));
    let mut debris = burst(hull, first, impact.blast_radius * BLAST_REACH);
    debris.retain(|&p| !is_plate(p));
    HullDamage { plate, debris }
}

/// 这一发打掉的船体局部格，只列实心格，按打中顺序或距离排序。
#[must_use]
pub fn broken_cells(hull: &dyn Hull, cell: [i32; 3], impact: &ShellImpact) -> Vec<[i32; 3]> {
    hull_damage(hull, cell, *impact, |_| false).debris
}

/// 穿甲弹沿弹道向里打，一格一格耗掉侵彻能力。
fn pierce(
    hull: &dyn Hull,
    first: [i32; 3],
    impact: ShellImpact,
    is_plate: impl Fn([i32; 3]) -> bool,
) -> HullDamage {
    let mut out = HullDamage::default();
    trace_impact(first, &impact, |here| {
        if !hull.solid(here) {
            return false;
        }
        // 穿过木板后即使余量不足再打碎一整格，也可能在钢板上留下凹痕。
        let penetration = impact.penetration - out.debris.len() as f32 * PER_CELL;
        if is_plate(here) {
            out.plate = Some((
                here,
                ShellImpact {
                    penetration,
                    ..impact
                },
            ));
            return true;
        }
        if penetration < PER_CELL {
            return true;
        }
        out.debris.push(here);
        penetration <= PER_CELL
    });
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
