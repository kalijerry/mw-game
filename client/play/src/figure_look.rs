//! 玩家形象要的贴图槽、光照和手持物。造型与动作在 `mw_scene::voxel::figure`。

use crate::game::VoxelGame;
use glam::DVec3;
use mw_scene::voxel::drops::DropShape;
use mw_scene::voxel::figure::{FigureBook, FigureDraw, Person, Pose, Style, TILE_NAMES};
use mw_scene::voxel::held;
use mw_world::BlockPos;

impl VoxelGame {
    /// 当前材质包的角色目录，选择状态由桌面端各自保存。
    pub fn figure_book(&self) -> &FigureBook {
        &self.models.figures
    }

    /// 本机玩家此刻的样子。`acting`：正在挖或打。联机时的其他玩家另由宿主拼。
    pub fn own_person(&self, acting: bool) -> Person {
        let player = self.player();
        let body = &player.body;
        // 站姿含上下环时的平滑转身。
        let stance = self.stance();
        Person {
            turn: stance.turn,
            pace: Some(stance.pace),
            grounded: Some(body.on_ground),
            swimming: body.in_liquid && !body.on_ground,
            flying: body.flying,
            crouching: body.crouching,
            prone: body.prone,
            climbing: !body.on_ground && !body.flying && self.climbing_at(stance.feet),
            eating: self.hunger_view().eating > 0.,
            draw: self.bow_draw(),
            seated: self.riding().is_some(),
            pitch: stance.pitch,
            acting,
            held: self.holding().map(|key| self.held_shape_of(key)),
            off: self.off_holding().map(|key| self.held_shape_of(key)),
            armor: std::array::from_fn(|i| {
                self.worn_armor[i]
                    .as_deref()
                    .and_then(|key| self.armor_tile_of(key))
            }),
            wing_tile: self.wing_tile_from_armor(self.worn_armor[1].as_deref()),
            gliding: body.gliding,
            ..Person::standing(0, stance.feet, stance.yaw)
        }
    }

    /// 站在 `feet` 的人是不是挂在梯子上：贴着能爬的东西，脚下又没踩着地。
    pub fn climbing_at(&self, feet: DVec3) -> bool {
        let view = mw_player::WorldView::new(self.dim.streamer.world(), self.registry());
        let cfg = &self.player().cfg;
        let body = mw_player::Aabb::from_feet(feet, cfg.radius, cfg.height);
        let below = mw_player::cell_at(feet - DVec3::Y * 0.1);
        let ground = mw_player::VoxelView::solid_height(&view, below) > 0.;
        !ground && mw_player::ladder_at(&view, &body)
    }

    /// 本机手里东西的键（如 `base:wooden_pickaxe`），宿主按它取模型。
    pub fn holding(&self) -> Option<&str> {
        self.in_hand.as_deref()
    }

    /// 本机副手里东西的键。
    pub fn off_holding(&self) -> Option<&str> {
        self.in_off.as_deref()
    }

    /// 物品 `key` 有立体模型且材质包带齐贴图时的样子。
    pub(crate) fn gear_shape(&self, key: &str) -> Option<DropShape> {
        let (kind, metal) = held::gear_of(key)?;
        let tiles = held::GEAR_IMAGES.map(|part| match part {
            "head" => self.icon_slot(&format!("base:held_head_{}", metal.name())),
            other => self.icon_slot(&format!("base:held_{other}")),
        });
        (!tiles.contains(&0)).then_some(DropShape::Gear { kind, tiles })
    }

    /// 物品 `key`（带 `base:`）拿在手里画什么：方块是小方块，器具是立体模型，别的是图标薄片。
    pub fn held_shape_of(&self, key: &str) -> DropShape {
        let blocks = self
            .block_tiles
            .get_or_init(|| self.tile_blocks().into_iter().collect());
        match blocks.get(key) {
            Some(tiles) => DropShape::Cube { tiles: *tiles },
            None => self.gear_shape(key).unwrap_or_else(|| DropShape::Sprite {
                tile: self.icon_slot(key),
            }),
        }
    }

    /// 穿戴盔甲 `key`（带或不带 `base:`）对应的不透明驻留材质槽位。
    pub fn armor_tile_of(&self, key: &str) -> Option<u16> {
        let short = key.strip_prefix("base:").unwrap_or(key);
        let (block, fallback) = if short.starts_with("fiber_") {
            ("base:hay_bale", "base:player_ranger_coat")
        } else if short.starts_with("copper_") {
            ("base:copper_block", "base:player_smith_accent")
        } else if short.starts_with("heavy_iron_") {
            ("base:plate_casing", "base:player_smith_coat")
        } else if short.starts_with("iron_") {
            ("base:iron_block", "base:player_suit_coat")
        } else {
            ("base:iron_block", "base:player_smith_metal")
        };
        let blocks = self
            .block_tiles
            .get_or_init(|| self.tile_blocks().into_iter().collect());
        if let Some(tiles) = blocks.get(block) {
            return Some(tiles[0]);
        }
        let slot = self.icon_slot(fallback);
        (slot != 0).then_some(slot)
    }

    /// 补上贴图槽和所在位置的光。材质包没有这套外观的贴图时用缺省格。
    pub fn figure_draw(&self, person: Person, pose: Pose, style: Style) -> FigureDraw {
        let tiles = std::array::from_fn(|i| {
            let key = format!("base:player_{}_{}", style.key(), TILE_NAMES[i]);
            self.icon_slot(&key)
        });
        let chest = person.feet + (person.turn * glam::Vec3::Y * 1.2).as_dvec3();
        let light = self.dim.spaces.ring_light(chest).unwrap_or_else(|| {
            let at = mw_player::cell_at(chest);
            let world = self.dim.streamer.world();
            world.light_or_sky(BlockPos::new(at.x, at.y, at.z), self.registry())
        });
        FigureDraw {
            person,
            pose,
            style,
            tiles,
            block_light: light.block * 17,
            sky_light: light.sky * 17,
            held_outline: Vec::new(),
            off_outline: Vec::new(),
            model: self.models.figures.get(style),
            outfit: None,
        }
    }
}
