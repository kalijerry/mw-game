//! 小型敌舰蓝图：均远小于 4096 格上限，带水密干舱、双桨差速转向和可拼装舰炮。

use mw_enemy_ship::{Profile, Skill, Style};

/// 敌舰蓝图里的单个方块。坐标相对船体中心 `[0, 0, 0]`，船首朝 `-z`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct BlueprintCell {
    pub offset: [i32; 3],
    pub block: &'static str,
}

/// 一艘敌舰的静态蓝图与初始弹药、默认难度和打法。
#[derive(Clone, Debug)]
pub(super) struct EnemyBlueprint {
    pub id: &'static str,
    pub tier: u8,
    pub default_skill: Skill,
    pub default_style: Style,
    /// 核心相对 `[0, 0, 0]` 的偏移。
    pub core: [i32; 3],
    /// 水平包围半径（格），用于出海遭遇选址留空。
    pub half_x: i32,
    pub half_z: i32,
    /// 初始弹药：`[light_ap, light_he, heavy_ap, heavy_he]`。
    pub ammo: [u64; 4],
    pub cells: Vec<BlueprintCell>,
    /// 动力与两舷结构基准，用于计算 `Condition`。
    pub engines_init: usize,
    pub props_init: usize,
    pub port_init: usize,
    pub starboard_init: usize,
}

impl EnemyBlueprint {
    pub(super) fn default_profile(&self) -> Profile {
        Profile {
            skill: self.default_skill,
            style: self.default_style,
        }
    }
}

/// 全部内置敌舰蓝图标识。
pub const BLUEPRINT_IDS: [&str; 3] = ["patrol_sloop", "iron_gunboat", "broadside_cutter"];

/// 查一份敌舰蓝图；未知名返回 `None`。
pub(super) fn lookup(id: &str) -> Option<EnemyBlueprint> {
    match id {
        "patrol_sloop" => Some(patrol_sloop()),
        "iron_gunboat" => Some(iron_gunboat()),
        "broadside_cutter" => Some(broadside_cutter()),
        _ => None,
    }
}

/// 按距离档位选取蓝图标识。
pub(super) fn for_tier(tier: u8) -> &'static str {
    match tier {
        0 => "patrol_sloop",
        1 => "iron_gunboat",
        _ => "broadside_cutter",
    }
}

struct Builder {
    cells: Vec<BlueprintCell>,
}

struct BlueprintMeta {
    id: &'static str,
    tier: u8,
    skill: Skill,
    style: Style,
    core: [i32; 3],
    half: [i32; 2],
    ammo: [u64; 4],
}

impl Builder {
    fn new() -> Self {
        Self { cells: Vec::new() }
    }

    fn put(&mut self, offset: [i32; 3], block: &'static str) {
        if let Some(existing) = self.cells.iter_mut().find(|c| c.offset == offset) {
            existing.block = block;
        } else {
            self.cells.push(BlueprintCell { offset, block });
        }
    }

    fn hollow_hull(
        &mut self,
        half_x: i32,
        half_z: i32,
        min_y: i32,
        deck_y: i32,
        plate: &'static str,
    ) {
        // 底板与两层外舷构成水密干舱，内腔留空气提供浮力与进水空间。
        for x in -half_x..=half_x {
            for z in -half_z..=half_z {
                self.put([x, min_y, z], plate);
                self.put([x, deck_y, z], "base:planks");
            }
        }
        for y in (min_y + 1)..deck_y {
            for x in -half_x..=half_x {
                self.put([x, y, -half_z], plate);
                self.put([x, y, half_z], plate);
            }
            for z in (-half_z + 1)..half_z {
                self.put([-half_x, y, z], plate);
                self.put([half_x, y, z], plate);
            }
        }
    }

    fn turret(&mut self, ring: [i32; 3], heavy: bool, dir_z: i32, len: i32) {
        let [rx, ry, rz] = ring;
        let ring_block = if heavy {
            "base:gun_ring_heavy"
        } else {
            "base:gun_ring_light"
        };
        self.put([rx, ry - 1, rz], "base:gun_loader");
        self.put(ring, ring_block);
        // 炮罩格与座圈面相连，使上方炮管满足车队发射时的连通检查且不挡炮口。
        self.put([rx, ry + 1, rz], "base:planks");
        for k in 1..=len {
            self.put([rx, ry + 1, rz + dir_z * k], "base:gun_barrel");
        }
    }

    fn build(self, m: BlueprintMeta) -> EnemyBlueprint {
        let count_of = |name| self.cells.iter().filter(|c| c.block == name).count();
        let (engines_init, props_init) = (
            count_of("base:vehicle_engine"),
            count_of("base:vehicle_propeller"),
        );
        let port_init = self.cells.iter().filter(|c| c.offset[0] < 0).count();
        let starboard_init = self.cells.iter().filter(|c| c.offset[0] > 0).count();
        debug_assert!(self.cells.len() < mw_fleet::MOST);
        EnemyBlueprint {
            id: m.id,
            tier: m.tier,
            default_skill: m.skill,
            default_style: m.style,
            core: m.core,
            half_x: m.half[0],
            half_z: m.half[1],
            ammo: m.ammo,
            cells: self.cells,
            engines_init,
            props_init,
            port_init,
            starboard_init,
        }
    }
}

/// 近海巡逻艇：5×4×13，铆接铁板，单座前向轻炮，突击型新手。
fn patrol_sloop() -> EnemyBlueprint {
    let mut b = Builder::new();
    b.hollow_hull(2, 6, -2, 1, "base:iron_hull_riveted:z");
    b.put([0, 2, 2], "base:vehicle_core:south");
    b.put([0, 1, 3], "base:vehicle_engine");
    b.put([0, 1, 4], "base:vehicle_engine");
    b.put([-1, -1, 7], "base:vehicle_propeller");
    b.put([1, -1, 7], "base:vehicle_propeller");
    b.turret([0, 2, -2], false, -1, 3);
    b.build(BlueprintMeta {
        id: "patrol_sloop",
        tier: 0,
        skill: Skill::Recruit,
        style: Style::Charger,
        core: [0, 2, 2],
        half: [2, 7],
        ammo: [24, 24, 0, 0],
    })
}

/// 铁甲炮艇：7×4×19，焊接铁板，前后各一座轻炮，战列型熟练。
fn iron_gunboat() -> EnemyBlueprint {
    let mut b = Builder::new();
    b.hollow_hull(3, 9, -2, 1, "base:iron_hull_welded:z");
    b.put([0, 2, 0], "base:vehicle_core:south");
    for z in [2, 3, 4] {
        b.put([0, 1, z], "base:vehicle_engine");
    }
    for x in [-2, -1, 1, 2] {
        b.put([x, -1, 10], "base:vehicle_propeller");
    }
    b.turret([0, 2, -4], false, -1, 4);
    b.turret([0, 2, 5], false, 1, 4);
    b.build(BlueprintMeta {
        id: "iron_gunboat",
        tier: 1,
        skill: Skill::Regular,
        style: Style::Line,
        core: [0, 2, 0],
        half: [3, 10],
        ammo: [36, 36, 0, 0],
    })
}

/// 铁甲快舰：9×4×25，焊接钢板，前后各一座重炮，游击型老手。
fn broadside_cutter() -> EnemyBlueprint {
    let mut b = Builder::new();
    b.hollow_hull(4, 12, -2, 1, "base:steel_hull_welded:z");
    b.put([0, 2, 0], "base:vehicle_core:south");
    for (x, z) in [(-1, 2), (1, 2), (-1, 3), (1, 3)] {
        b.put([x, 1, z], "base:vehicle_engine");
    }
    for x in [-2, -1, 1, 2] {
        b.put([x, -1, 13], "base:vehicle_propeller");
    }
    b.turret([0, 2, -5], true, -1, 5);
    b.turret([0, 2, 6], true, 1, 5);
    b.build(BlueprintMeta {
        id: "broadside_cutter",
        tier: 2,
        skill: Skill::Veteran,
        style: Style::Skirmisher,
        core: [0, 2, 0],
        half: [4, 13],
        ammo: [0, 0, 24, 24],
    })
}

/// 旋转方块朝向：让蓝图 `-z` 船首指向 `heading_code`（0 北 / 1 东 / 2 南 / 3 西）。
pub(super) fn orient_block(name: &str, heading_code: u8) -> String {
    if name == "base:vehicle_core:south" {
        const FACES: [&str; 4] = ["", ":east", ":south", ":west"];
        // 核心正面朝放它的人，船首在反方向。
        let face = FACES[usize::from((heading_code + 2) % 4)];
        return format!("base:vehicle_core{face}");
    }
    if heading_code % 2 == 1 {
        if let Some(stem) = name.strip_suffix(":z") {
            return format!("{stem}:x");
        }
        if let Some(stem) = name.strip_suffix(":x") {
            return format!("{stem}:z");
        }
    }
    name.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blueprints_fit_limit_and_orient_all_headings() {
        for id in BLUEPRINT_IDS {
            let bp = lookup(id).expect("blueprint exists");
            assert!(bp.cells.len() < mw_fleet::MOST, "{id} exceeds limit");
            assert!(bp.engines_init > 0 && bp.props_init >= 2);
            assert!(bp.port_init > 0 && bp.starboard_init > 0);
        }
        assert_eq!(
            orient_block("base:vehicle_core:south", 0),
            "base:vehicle_core:south"
        );
        assert_eq!(
            orient_block("base:vehicle_core:south", 1),
            "base:vehicle_core:west"
        );
        assert_eq!(
            orient_block("base:vehicle_core:south", 2),
            "base:vehicle_core"
        );
        assert_eq!(
            orient_block("base:vehicle_core:south", 3),
            "base:vehicle_core:east"
        );
        assert_eq!(
            orient_block("base:iron_hull_welded:z", 0),
            "base:iron_hull_welded:z"
        );
        assert_eq!(
            orient_block("base:iron_hull_welded:z", 1),
            "base:iron_hull_welded:x"
        );
    }
}
