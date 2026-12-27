//! 经本地服务器搭样板厂区：同一份造型与供料数据，走服务端的布景接口。

use super::{parse, Plan, ALL, SIZE};
use anyhow::{anyhow, ensure, Context, Result};
use mw_network::authority::Scene;
use mw_world::{BlockPos, Coord};

/// 搭好一座样板厂区，带生产的顺便开工、走到出成品。返回产出多少件，只是造型的返回 `None`。
pub fn stage(scene: &mut Scene<'_>, slug: &str) -> Result<Option<u32>> {
    stage_at(scene, slug, [0, 0])
}

/// 同 [`stage`]，整座厂区沿 `x`、`z` 挪 `by` 格；两个数都要是区块边长的整数倍。
pub fn stage_at(scene: &mut Scene<'_>, slug: &str, by: [i32; 2]) -> Result<Option<u32>> {
    let found = ALL.iter().find(|c| c.0 == slug);
    let (_, text) = found.with_context(|| format!("没有厂区 {slug}"))?;
    let mut plan = parse(text).map_err(|e| anyhow!(e))?;
    plan.shift(by)?;
    lay(scene, &plan)?;
    plan.flow.stage(scene)
}

/// 先整片载入再摆：大厂房里整块是空气的区块不载入，结构检查会认为有缺口。
fn lay(scene: &mut Scene<'_>, plan: &Plan<'_>) -> Result<()> {
    let cells = plan.chunks.values().flatten();
    let all = cells
        .clone()
        .map(|c| c.0)
        .chain(plan.late.iter().map(|c| c.0));
    let axis = |f: fn(BlockPos) -> Coord| {
        let each = all.clone().map(f);
        (each.clone().min().unwrap_or(0), each.max().unwrap_or(0))
    };
    let (x, y, z) = (axis(|p| p.x), axis(|p| p.y), axis(|p| p.z));
    // 整车从图纸原点往外铺，多载一圈。
    let edge = SIZE;
    scene.load(
        [x.0 - edge, y.0, z.0 - edge],
        [x.1 + edge, y.1 + edge, z.1 + edge],
    )?;
    for &(at, name) in cells {
        scene.put([at.x, at.y, at.z], name)?;
    }
    for &(at, what) in &plan.late {
        match mw_vehicle_plan::plan(what) {
            Some(vehicle) => crate::park_served(scene, at, &vehicle)?,
            None => scene.put([at.x, at.y, at.z], what.trim_start_matches("base:"))?,
        }
    }
    ensure!(!plan.chunks.is_empty(), "厂区数据是空的");
    Ok(())
}

/// 只把蓝图里的方块摆进场景，不预先载入整片包围盒里的空气区块。
pub(crate) fn put_blocks(scene: &mut Scene<'_>, plan: &Plan<'_>) -> Result<usize> {
    let mut count = 0;
    for &(at, name) in plan.chunks.values().flatten() {
        scene.put([at.x, at.y, at.z], name)?;
        count += 1;
    }
    Ok(count)
}
