//! 光影验收景观：在 [`Vista`] 的地形上摆房屋、灯和家具，存成可直接载入的存档。
//!
//! 坐标用景观的本地坐标：`u` 向右，`v` 向前，原点是机位。

use anyhow::Result;
use mw_network::authority::Scene;
use mw_world::Coord;
use mw_worldgen::{vista::VISTA_SEA, Vista};
use std::ops::RangeInclusive;
use std::path::Path;

mod house;

type Span = RangeInclusive<i64>;

struct Site<'a, 's> {
    vista: Vista,
    scene: &'a mut Scene<'s>,
}

impl Site<'_, '_> {
    fn put(&mut self, u: i64, y: i64, v: i64, name: &str) -> Result<()> {
        let (x, z) = self.vista.to_world(u, v);
        self.scene.put([x as Coord, y as Coord, z as Coord], name)
    }

    fn fill(&mut self, us: Span, ys: Span, vs: Span, name: &str) -> Result<()> {
        for v in vs {
            for u in us.clone() {
                for y in ys.clone() {
                    self.put(u, y, v, name)?;
                }
            }
        }
        Ok(())
    }

    fn lamp_room(&mut self) -> Result<()> {
        let floor = self.vista.ground(0, 0);
        self.fill(-7..=6, floor..=floor, -6..=10, "planks")?;
        self.fill(-7..=6, floor + 1..=floor + 1, 7..=10, "air")?;
        // 墙用浅色木板，暗处也看得出木纹；顶棚用深色原木，不抢门外的光。
        self.fill(-7..=6, floor + 1..=floor + 4, -6..=6, "planks")?;
        self.fill(-6..=5, floor + 1..=floor + 4, -5..=4, "air")?;
        self.fill(-7..=6, floor + 5..=floor + 5, -6..=6, "log")?;
        // 门洞两格厚，右上角缺一块，不是规整的方框。
        self.fill(-2..=1, floor + 1..=floor + 4, 5..=6, "air")?;
        self.put(1, floor + 4, 5, "planks")?;
        self.fill(-7..=6, floor + 1..=floor + 1, 10..=10, "fence_wood")?;
        self.put(-1, floor + 1, 3, "stool")?;
        // 灯挂在屋外一格的柱子上，又放得低，只斜着扫到门洞和地板，屋顶和屋里都暗。
        self.fill(-3..=-3, floor + 1..=floor + 4, 8..=8, "log")?;
        self.put(-2, floor + 2, 8, "torch_south")
    }

    fn lantern_pond(&mut self) -> Result<()> {
        let shore = VISTA_SEA + 2;
        // 一条贴着水面的窄土台，灯在靠镜头的一边；前面整片水空着，映得出灯和花。
        self.fill(-8..=3, shore - 1..=shore - 1, 13..=14, "grass")?;
        self.put(-1, shore, 13, "deco_lamp")?;
        for (u, v, name) in [
            (-7, 13, "flower_red"),
            (-5, 14, "flower_red"),
            (-4, 13, "flower_red"),
            (-2, 13, "bloom_white"),
            (0, 14, "flower_red"),
            (1, 13, "flower_red"),
            (3, 14, "flower_red"),
        ] {
            self.put(u, shore, v, name)?;
        }
        Ok(())
    }

    fn golden_village(&mut self) -> Result<()> {
        let ground = self.vista.ground(0, 0);
        // 土黄色的砂岩墙，哑光：低太阳直照也不会反光烧白。
        self.house(-15..=-6, 5..=14, (ground, 5), "sandstone")?;
        // 朝着镜头的墙上开一扇三格宽的空窗，对着的后墙也开口：镜头斜着看，一格宽的窗只看得到窗框。
        let sill = ground + 2..=ground + 3;
        self.fill(-6..=-6, sill.clone(), 11..=11, "sandstone")?;
        self.fill(-7..=-7, sill.clone(), 7..=11, "air")?;
        self.fill(-6..=-6, sill.clone(), 7..=9, "air")?;
        self.fill(-14..=-8, sill, 13..=14, "air")?;
        let far = self.vista.ground(9, 26);
        self.house(6..=12, 23..=29, (far, 3), "sandstone")?;
        for (u, name) in [
            (-3, "flower_red"),
            (-2, "flower_yellow"),
            (-1, "flower_orange"),
            (0, "flower_red"),
        ] {
            // 花槽：四周木板围着一格土。
            self.fill(u..=u, ground + 1..=ground + 1, 6..=6, "grass")?;
            self.put(u, ground + 1, 5, "fence_wood")?;
            self.put(u, ground + 2, 6, name)?;
        }
        // 镜头身后放一支火把，淡淡照着花坛朝镜头的一面，不抢天空。
        self.put(-1, ground + 1, -1, "torch_floor")?;
        Ok(())
    }

    fn rain_valley(&mut self) -> Result<()> {
        for (u, v) in [
            (1, 2),
            (2, 2),
            (2, 3),
            (-1, 3),
            (-2, 4),
            (3, 4),
            (-1, 5),
            (0, 6),
        ] {
            let y = self.vista.ground(u, v);
            self.put(u, y + 1, v, "flower_violet")?;
        }
        Ok(())
    }

    fn dawn_meadow(&mut self) -> Result<()> {
        // 正对太阳的亮带空着，床摆在两边。床尾朝着镜头，枕头那头迎着太阳，被面上有一道掠过的亮光。
        for (u, v) in [(-1, 3), (4, 2)] {
            for (v, name) in [(v, "bed:east"), (v + 1, "bed_head:east")] {
                let y = self.vista.ground(u, v) + 1;
                self.put(u, y, v, name)?;
            }
        }
        Ok(())
    }

    fn misty_river(&mut self) -> Result<()> {
        for (us, vs, high) in [
            (16..=23, 20..=28, 5),
            (29..=35, 20..=27, 4),
            (-11..=-7, 20..=24, 3),
        ] {
            let floor = self.vista.ground((us.start() + us.end()) / 2, *vs.start());
            self.house(us, vs, (floor, high), "marble")?;
        }
        Ok(())
    }

    fn furnish(&mut self) -> Result<()> {
        match self.vista {
            Vista::LampRoom => self.lamp_room(),
            Vista::LanternPond => self.lantern_pond(),
            Vista::GoldenVillage => self.golden_village(),
            Vista::RainValley => self.rain_valley(),
            Vista::DawnMeadow => self.dawn_meadow(),
            Vista::MistyRiver => self.misty_river(),
            Vista::RedHeadland | Vista::MoonCove => Ok(()),
        }
    }
}

/// 在 `dir` 里生成一处景观的存档。机位、时刻和天气由打开的一方按 [`Vista::view`] 拨。
pub fn build(vista: Vista, dir: &Path) -> Result<(), String> {
    let work = move |scene: &mut Scene<'_>| Site { vista, scene }.furnish();
    crate::world::create(dir, &vista.preset(), work).map_err(|e| format!("{e:#}"))
}

/// 在 `out` 下为每处选中的景观各建一个存档目录；`which` 是标识或 `all`，`campus-` 开头的交给 [`crate::campus`]。
pub fn build_named(which: &str, out: &Path) -> Result<(), String> {
    if let Some(site) = which.strip_prefix("campus-") {
        return crate::campus::build_named(site, out);
    }
    let list: Vec<Vista> = Vista::ALL
        .into_iter()
        .filter(|v| which == "all" || v.slug() == which)
        .collect();
    if list.is_empty() {
        let names = Vista::ALL.map(Vista::slug).join("、");
        return Err(format!("没有景观 {which}，可选：all、{names}"));
    }
    for v in list {
        let dir = out.join(v.slug());
        if dir.exists() {
            return Err(format!("{} 已存在，请换个目录", dir.display()));
        }
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        build(v, &dir)?;
        println!("ok 景观 {}", dir.display());
    }
    Ok(())
}

#[cfg(test)]
mod tests;
