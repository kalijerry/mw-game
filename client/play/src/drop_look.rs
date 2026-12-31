//! What dropped items look like: the play layer decides, the renderer draws.
//!
//! A drop of a block item is a small cube with the block's real tiles; any
//! other item is a flat sprite of its icon. Everything here is plain data from
//! `mw_scene::voxel::drops`, so no GPU type reaches the game logic.

use crate::game::VoxelGame;
use mw_scene::voxel::drops::{
    bob, copies_for, spin, DropInstance, DropShape, DropVisualEvent, DropVisualInput,
};
use mw_world::{BlockPos, Coord};

impl VoxelGame {
    /// Every loose item as a drawable instance, for `drop_meshes`. `phase`
    /// shifts the spin and bob of each drop by its own id so a pile does not
    /// move in lockstep.
    pub fn drop_instances(&self) -> Vec<DropInstance> {
        let allow_missing = self.remote_life.is_some();
        self.loose_items()
            .filter_map(|d| {
                let shape = self.drop_shape(d.item, allow_missing)?;
                let age = d.age + d.id as f32 * 0.37;
                let (block_light, sky_light) = self.drop_light(d.pos);
                Some(DropInstance {
                    pos: d.pos,
                    yaw: spin(age),
                    lift: bob(age),
                    shape,
                    copies: copies_for(d.count),
                    block_light,
                    sky_light,
                })
            })
            .collect()
    }

    /// 导出掉落物纯数据视觉输入；联机优先取自 `DropTracker`，离线/单测回退 `self.loose.all()`。
    pub fn drop_visual_inputs(&self) -> Vec<DropVisualInput> {
        if let Some(life) = &self.remote_life {
            return life
                .drop_tracker
                .tracks
                .iter()
                .filter(|(id, _)| life.drops.contains_key(id))
                .filter_map(|(_, t)| {
                    let shape = self.drop_shape(t.item, true)?;
                    let (block_light, sky_light) = self.drop_light(t.world_pos);
                    Some(DropVisualInput {
                        id: t.id,
                        pos: t.world_pos,
                        vel: t.extrap_vel,
                        age: t.age,
                        flags: t.flags,
                        impact_speed: t.impact_speed,
                        shape,
                        copies: copies_for(t.count),
                        item_id: t.item,
                        block_light,
                        sky_light,
                    })
                })
                .collect();
        }
        self.dim
            .simulation
            .state()
            .base
            .loose
            .all()
            .iter()
            .filter_map(|d| {
                let shape = self.drop_shape(d.item, false)?;
                let (block_light, sky_light) = self.drop_light(d.pos);
                Some(DropVisualInput {
                    id: d.id,
                    pos: d.pos,
                    vel: d.vel,
                    age: d.age,
                    flags: 0,
                    impact_speed: 0.0,
                    shape,
                    copies: copies_for(d.count),
                    item_id: d.item,
                    block_light,
                    sky_light,
                })
            })
            .collect()
    }

    /// 离屏摆拍用：一个停在 `pos` 的掉落物，不经过模拟。
    pub fn staged_drop(&self, id: u64, item_id: u32, pos: [f64; 3]) -> Option<DropVisualInput> {
        let shape = self.drop_shape(item_id, false)?;
        let (block_light, sky_light) = self.drop_light(pos);
        Some(DropVisualInput {
            id,
            pos,
            vel: [0.; 3],
            age: 1.,
            flags: 0,
            impact_speed: 0.,
            shape,
            copies: 1,
            item_id,
            block_light,
            sky_light,
        })
    }

    /// 取出并清空待消费的掉落物视觉事件，按当前本机玩家编号填写 `is_local_collector`。
    pub fn take_drop_visual_events(&mut self) -> Vec<DropVisualEvent> {
        let Some(life) = &mut self.remote_life else {
            return Vec::new();
        };
        life.drop_tracker.drain_visual_events()
    }

    /// 按物品数字编号查询物品键；`u32::MAX` 或未知编号返回 `None`。
    pub fn item_key(&self, item_id: u32) -> Option<&str> {
        if item_id == u32::MAX {
            return None;
        }
        let items = &self.dim.simulation.state().base.items;
        crate::dropped::item_def(items, item_id).map(|def| def.key.as_str())
    }

    /// Resident slot of an item's icon, by item key such as `base:stone`;
    /// the missing tile when the pack has no icon for it.
    pub fn icon_slot(&self, key: &str) -> u16 {
        self.models.icon_id(key).map_or(0, |id| self.slots.slot(id))
    }

    pub(crate) fn drop_shape(&self, item_id: u32, allow_missing: bool) -> Option<DropShape> {
        let key = match self.item_key(item_id) {
            Some(key) => key,
            None if allow_missing => "missing",
            None => return None,
        };
        let block = if key.contains(':') {
            key.to_owned()
        } else {
            format!("base:{key}")
        };
        let blocks = self
            .block_tiles
            .get_or_init(|| self.tile_blocks().into_iter().collect());
        Some(match blocks.get(&block) {
            Some(tiles) => DropShape::Cube { tiles: *tiles },
            None => self
                .gear_shape(&block)
                .unwrap_or_else(|| DropShape::Sprite {
                    tile: self.icon_slot(&block),
                }),
        })
    }

    pub(crate) fn drop_light(&self, pos: [f64; 3]) -> (u8, u8) {
        let at = BlockPos::new(
            pos[0].floor() as Coord,
            (pos[1] + 0.2).floor() as Coord,
            pos[2].floor() as Coord,
        );
        let light = self.dim.streamer.world().light_or_sky(at, self.registry());
        (light.block * 17, light.sky * 17)
    }
}
