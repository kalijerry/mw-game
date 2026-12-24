//! 在本地服务上开工：定流向、放料、走到出成品。

use super::{Flow, GLANCE_MS, ROCKET_MS, WARM_MS};
use anyhow::{ensure, Result};
use mw_network::authority::Scene;
use mw_play::RocketAct;
use mw_world::{BlockPos, Coord};

/// 服务端一拍的游戏毫秒数。
const BEAT_MS: u64 = 50;
/// 看一眼隔这么多拍。
const GLANCE: usize = (GLANCE_MS / BEAT_MS) as usize;
/// 读运输工具位置时不限距离。
const EVERYWHERE: i32 = i32::MAX;

fn arr(p: BlockPos) -> [Coord; 3] {
    [p.x, p.y, p.z]
}

impl Flow<'_> {
    /// 开工并推进到出成品。返回做出多少件，只是造型的厂区返回 `None`。
    pub(crate) fn stage(&self, scene: &mut Scene<'_>) -> Result<Option<u32>> {
        let Some(product) = self.pad.or(self.product) else {
            return Ok(None);
        };
        scene.beats(GLANCE)?;
        for &(from, to) in &self.arrows {
            scene.arrow(arr(from), arr(to))?;
        }
        for &(at, key, n) in &self.goods {
            scene.stock(arr(at), key, n)?;
        }
        for &(at, key, ml) in &self.fluids {
            scene.pour(arr(at), key, ml)?;
        }
        for &(at, route) in &self.routes {
            let set = scene.factory()?.set_dock_route(at, route);
            ensure!(set, "{at:?} 不是调度台");
        }
        let made = if self.pad.is_some() {
            first_count(scene)?
        } else if !self.routes.is_empty() {
            first_return(scene)?
        } else {
            first_goods(scene, product)?
        };
        ensure!(made > 0, "厂区开工后没有产出成品");
        Ok(Some(made))
    }
}

/// 推进到成品柜里有货，返回件数。
fn first_goods(scene: &mut Scene<'_>, product: BlockPos) -> Result<u32> {
    for _ in 0..WARM_MS / GLANCE_MS {
        scene.beats(GLANCE)?;
        let made = scene.total(arr(product))?;
        if made > 0 {
            return Ok(made);
        }
    }
    Ok(0)
}

/// 推进到台上的火箭加满、开始倒计时，返回火箭的枚数。
fn first_count(scene: &mut Scene<'_>) -> Result<u32> {
    for _ in 0..ROCKET_MS / GLANCE_MS {
        scene.beats(GLANCE)?;
        let marks = scene.factory()?.rocket_marks([0; 3], EVERYWHERE);
        if marks.iter().any(|r| r.act == RocketAct::Count) {
            return Ok(1);
        }
    }
    Ok(0)
}

/// 推进到货船从对岸装着货开回来、走了一半，返回船上的箱数。
fn first_return(scene: &mut Scene<'_>) -> Result<u32> {
    let mut home = None;
    for _ in 0..WARM_MS / GLANCE_MS {
        scene.beats(GLANCE)?;
        let ships = scene.factory()?.ship_marks([0; 3], EVERYWHERE);
        let Some(ship) = ships.first() else {
            continue;
        };
        let away = *home.get_or_insert(ship.from) != ship.from;
        if away && ship.sailing && ship.left_ms < ship.total_ms / 2 {
            return Ok(ship.boxes);
        }
    }
    Ok(0)
}
