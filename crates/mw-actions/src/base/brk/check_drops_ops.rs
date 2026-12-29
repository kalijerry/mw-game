//! 从 `brk` 拆出：`check_drops`。

use super::*;

/// 掉落落地：所有允许产出的生存挖掘产物（含剪刀完整回收、普通清理纤维与额外概率掉落、双份半砖）
/// 均在方块中心生成（400 ms 游戏时间拾取延迟，按堆叠上限拆分，账记 `BlockDrop`）；创造与无掉落不生成。
pub(crate) fn check_drops(
    views: &BaseViews<'_>,
    player: u64,
    pos: [Coord; 3],
    face: u8,
    dig: Option<&DigTuning>,
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    check_mode(face)?;
    let none = Part {
        domain: DROPS,
        reads: Vec::new(),
        writes: Vec::new(),
        ledger: Ledger::default(),
    };
    let home_pos = home(views.terrain, pos);
    let spec = spec_at(views, home_pos)?;
    let mut allowed = planned_drops(views, player, &spec, home_pos, face, dig);
    let pocket = dig.and_then(|d| d.pocketed(views, player, &spec, face));
    allowed.retain(|(k, _)| Some(k) != pocket.as_ref());
    let stored = match spills(views, player, &spec) {
        true => contents(views, home_pos),
        false => BTreeMap::new(),
    };
    if allowed.is_empty() && stored.is_empty() {
        return Ok(none);
    }
    let mut chunks = Vec::new();
    // 后一项：柜里搬出来的，账上由容器一侧对冲，不能记成凭空掉落。
    let all = allowed.into_iter().map(|(k, n)| (k, n, false));
    for (key, mut left, moved) in all.chain(stored.into_iter().map(|(k, n)| (k, n, true))) {
        let max = views
            .drops
            .max_stack(&key.item)
            .ok_or(Reject::Invalid("物品未登记"))?;
        if max == 0 {
            return Err(Reject::Invalid("物品堆叠上限无效"));
        }
        while left > 0 {
            let n = left.min(max);
            left -= n;
            chunks.push((key.clone(), n, moved));
        }
    }
    let total = chunks.len();
    if total as u64 > u64::from(views.drops.room()) {
        return Err(Reject::Invalid("地面掉落已满"));
    }
    let center = pos.map(|v| v as f64 + 0.5);
    let (mut reads, mut writes, mut ledger) = (Vec::new(), Vec::new(), Ledger::default());
    for (idx, (key, count, moved)) in chunks.into_iter().enumerate() {
        let vel = break_vel(pos, idx, total);
        let intent = DropsIntent::Spawn {
            pos: center,
            vel,
            key,
            count,
            delay_ms: 400,
        };
        let checked = DropsDomain::check(views.drops, &intent)?;
        if plans.drops.is_none() {
            plans.drops = Some(checked.plan.clone());
        } else {
            plans.extra_drops.push(checked.plan.clone());
        }
        if reads.is_empty() {
            reads = checked.reads;
            writes = checked.writes;
        }
        // 方块里凭空来的东西记成方块掉落，而不是通用的生成。
        for (key, place, delta) in checked.ledger.0 {
            if moved && place == Place::Mint(Reason::Spawn) {
                continue;
            }
            let place = if place == Place::Mint(Reason::Spawn) {
                Place::Mint(Reason::BlockDrop)
            } else {
                place
            };
            ledger.push(key, place, delta);
        }
    }
    Ok(Part {
        domain: DROPS,
        reads,
        writes,
        ledger,
    })
}

/// 基于 64 位方块坐标的确定性哈希角度（输出 `[0, TAU)`）。
fn cell_angle(pos: [Coord; 3]) -> f32 {
    let mut h = (pos[0] as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (pos[1] as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ (pos[2] as u64).wrapping_mul(0x94D0_49BB_1331_11EB);
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^= h >> 31;
    ((h >> 40) as f32 / (1u32 << 24) as f32) * std::f32::consts::TAU
}

/// 挖掘掉落初速：单堆带确定性微水平散射，多堆保持黄金角并微调竖直高度差异。
fn break_vel(pos: [Coord; 3], idx: usize, total: usize) -> [f32; 3] {
    let base = cell_angle(pos);
    if total == 1 {
        return [base.cos() * 0.85, 2.5, base.sin() * 0.85];
    }
    let angle = base + (idx as f32) * 2.399_963;
    let r = 0.6 + ((idx % 3) as f32) * 0.12;
    let vy = 2.1 + ((idx % 3) as f32) * 0.25;
    [angle.cos() * r, vy, angle.sin() * r]
}
