//! 把人摆到测帧的机位上。

use crate::tool_world::ToolWorld;
use glam::Vec3;
use std::path::Path;

/// 机位依次取：`MW_BENCH_AT`（飞着）、`source` 存档里旧单机停下的地方、出生点。
/// 从存档开时朝向也沿用存档里记的。
pub(super) fn stand(world: &mut ToolWorld, source: Option<&Path>) -> Result<(), String> {
    // 本地服务从出生点进，存档里记的单机位置它不认，这里自己挪过去。
    let saved = source.and_then(saved_stand);
    let at = super::list("MW_BENCH_AT").filter(|v| v.len() == 3);
    let at = at.map(|v| Vec3::new(v[0], v[1], v[2]));
    let fly = at.is_some();
    match at.or(saved.map(|(feet, _)| feet)) {
        Some(at) => {
            world.command("/gamemode creative")?;
            world.travel(at)?;
            let player = world.game.player_mut();
            player.body.can_fly = fly;
            player.body.flying = fly;
            player.teleport(at);
        }
        // 机位和以前的结果对齐：旧单机开局停在出生点上方一格。
        None => {
            let player = world.game.player_mut();
            let at = player.body.pos.as_vec3() + Vec3::Y;
            player.teleport(at);
        }
    }
    if let Some((_, [yaw, pitch])) = saved {
        let look = &mut world.game.player_mut().look;
        (look.yaw, look.pitch) = (yaw, pitch);
    }
    Ok(())
}

/// 存档里单机玩家最后的脚下位置和朝向（偏航、俯仰）。
fn saved_stand(dir: &Path) -> Option<(Vec3, [f32; 2])> {
    let meta = mw_save::read_world_meta(dir).ok()?;
    let record = meta.records.get("player.motion")?;
    let field = |key: &str| {
        let value = record
            .split_whitespace()
            .find_map(|t| t.strip_prefix(key))?;
        let numbers: Option<Vec<f32>> = value.split(',').map(|n| n.parse().ok()).collect();
        numbers
    };
    let [x, y, z] = field("pos=")?.try_into().ok()?;
    let look = field("look=")?.try_into().ok()?;
    Some((Vec3::new(x, y, z), look))
}
