//! 试玩大地图：把各类场景摆进同一个超平坦世界，出生点是传送大厅。
//!
//! 每个场景仍用它自己的搭建函数，只把原点挪到它那一区；核电站的坐标本来就单独一块，原地不动。
//! 哪一格是传送台、踩上去去哪，见 [`crate::Tour`]。

mod layout;
mod tour;

pub use tour::{Sign, Step, Tour, Trip};

use crate::{hosted, Scene, Trial};
use anyhow::{Context, Result};
use layout::{stations, Station, PADS_PER_ROW};
use mw_network::authority::{AuthorityService, Scene as World};

/// 大地图场景的标识，也是存档目录名。
pub const MAP_ID: &str = "grand";

/// 传送台离地的脚高。
const FOOT: f64 = 0.05;
/// 每一类在大厅里的台面颜色，按类别顺序轮着用；不少于类别数，两类才不撞色。
const COLORS: [&str; 7] = [
    "cloth_red",
    "cloth_orange",
    "cloth_yellow",
    "cloth_green",
    "cloth_blue",
    "cloth_purple",
    "cloth_black",
];

/// 大厅里第 `index` 个传送台（水平格子坐标）：出生点北面，一类另起一行。
fn pads() -> impl Iterator<Item = (Station, [i32; 2], &'static str)> {
    let (mut group, mut column, mut row) = (0usize, 0, 0);
    stations().map(move |s| {
        if s.group != group {
            group = s.group;
            (column, row) = (0, row + 1);
        } else if column == PADS_PER_ROW {
            (column, row) = (0, row + 1);
        }
        let at = [(column - PADS_PER_ROW / 2) * 3, -4 - row * 4];
        column += 1;
        (s, at, COLORS[group % COLORS.len()])
    })
}

/// 进场时只铺大厅；各区等玩家第一次过去时再搭（见 [`raise`]）。
/// 一次全搭要十分钟以上，而且所有工厂从头一起转。
pub(crate) fn build(world: &mut World<'_>) -> Result<()> {
    // 大厅铺一层地面，高草不挡传送台。
    let (wide, far) = (
        PADS_PER_ROW / 2 * 3 + 3,
        pads().map(|(_, at, _)| at[1]).min(),
    );
    for x in -wide..=wide {
        for z in far.unwrap_or(0) - 3..=3 {
            world.put(hosted::at(x, 0, z), "concrete")?;
            world.put(hosted::at(x, 1, z), "air")?;
        }
    }
    for (_, [x, z], color) in pads() {
        world.put(hosted::at(x, 0, z), color)?;
    }
    Ok(())
}

/// 在开着的大地图里搭出场景 `id` 那一区。会占住模拟线程直到搭完，界面线程上别直接调。
pub fn raise(service: &AuthorityService, id: &str) -> Result<()> {
    let station = stations().find(|s| s.trial.id == id);
    let station = station.with_context(|| format!("大地图里没有场景 {id}"))?;
    service.stage(move |world| station.build(world))
}

impl Station {
    fn build(&self, world: &mut World<'_>) -> Result<()> {
        let id = self.trial.id;
        hosted::with_origin(self.offset, || {
            match self.trial.scene {
                Scene::Hosted(h) => (h.build)(world)?,
                Scene::Hall(hall, _) => hosted::hall(hall)
                    .map_err(anyhow::Error::msg)?
                    .stage_at(world, self.offset)?,
                Scene::Vista(_) => anyhow::bail!("景观场景进不了大地图：{id}"),
            }
            // 到场的落脚处垫一块台面，悬空进场的也看得见回去的地方；厂房里的地板不能换。
            if let (Scene::Hosted(_), Some([x, y, z])) = (self.trial.scene, self.arrival()) {
                let [x, y, z] = [x, y, z].map(|v| v.floor() as i32);
                let under = [x, y - 1, z].map(mw_world::coord);
                world.put(under, "cloth_white")?;
            }
            anyhow::Ok(())
        })
        .map_err(|e| e.context(format!("大地图场景 {id}")))
    }

    /// 到场时脚的位置。
    fn arrival(&self) -> Option<[f64; 3]> {
        let [x, y, z] = self.trial.feet()?.map(f64::from);
        let [dx, dz] = self.offset.map(f64::from);
        Some([x + dx, y, z + dz])
    }

    fn trial(&self) -> &'static Trial {
        self.trial
    }
}
