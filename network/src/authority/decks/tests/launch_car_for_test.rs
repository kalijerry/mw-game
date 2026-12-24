//! 从 `tests` 拆出：`launch_car_for_test`、`step_yard_for_test`、`control_craft_for_test` 等。

use super::*;

impl Decks {
    /// 测试用：在平坦测试世界里启动一辆真实物理小车并接入 `Decks::yard`。
    pub(in crate::authority) fn launch_car_for_test(
        &mut self,
        names: &[String],
        gravity: mw_fleet::UniformGravity,
    ) -> (u32, mw_world::World) {
        let mut world = mw_world::World::new();
        let id = |n: &str| BlockId(names.iter().position(|s| s == n).unwrap() as u32);
        let [stone, planks, wheel, engine, core] = [
            "base:stone",
            "base:planks",
            "base:vehicle_wheel",
            "base:vehicle_engine",
            "base:vehicle_core",
        ]
        .map(id);
        for cx in -3..=3 {
            for cz in -3..=3 {
                for cy in -1..=1 {
                    let mut c = mw_world::Chunk::filled(AIR);
                    if cy == 0 {
                        for x in 0..16u8 {
                            for z in 0..16u8 {
                                c.set(mw_world::LocalPos::new(x, 0, z), stone);
                            }
                        }
                    }
                    world.insert_chunk(mw_world::ChunkPos::new(cx, cy, cz), c);
                }
            }
        }
        let at = BlockPos::new(4, 2, 4);
        for x in -2i32..=2 {
            for z in -2i32..=2 {
                let b = match (x.abs(), z.abs()) {
                    (0, 0) => core,
                    (1, 0) => engine,
                    _ => planks,
                };
                world.set_block(at.offset([x, 0, z]), b);
                if (x.abs(), z.abs()) == (2, 2) {
                    world.set_block(at.offset([x, -1, z]), wheel);
                }
            }
        }
        let mut y = yard::Yard::open(names).unwrap();
        y.fleet.set_gravity_field(gravity);
        let (key, _) = y
            .fleet
            .launch(
                &mut world,
                &mut self.spaces,
                &y.catalog,
                (at, mw_fleet::Heading::East),
                &|_, _| false,
            )
            .unwrap();
        self.yard = Some(y);
        (key.0, world)
    }

    /// 测试用：推进测试车队到 `now_ms`。
    pub(in crate::authority) fn step_yard_for_test(
        &mut self,
        world: &mw_world::World,
        now_ms: u64,
    ) {
        if let Some(yard) = self.yard.as_mut() {
            yard.fleet
                .step(world, &mut self.spaces, &yard.catalog, now_ms);
        }
    }

    /// 测试用：设置载具驾驶输入。
    pub(in crate::authority) fn control_craft_for_test(&mut self, key: u32, c: mw_fleet::Controls) {
        if let Some(yard) = self.yard.as_mut() {
            yard.fleet.control(SpaceKey(key), c);
        }
    }

    /// 重置载具物理步采样锚点，避免传送或重载后产生虚假加速度。
    pub(in crate::authority) fn reset_craft_anchor(&mut self, key: u32) {
        if let Some(yard) = self.yard.as_mut() {
            yard.fleet.reset_motion_anchor(SpaceKey(key));
        }
    }

    /// 测试用：按给定尺寸建一座环并挂上摆放，返回空间编号。
    pub(in crate::authority) fn ring_space_for_test(
        &mut self,
        wrap: Option<mw_space_store::Wrap>,
        ring: Ring,
        cells: &[(BlockPos, mw_world::BlockId)],
    ) -> SpaceKey {
        let key = self.spaces.create(wrap);
        if let Some(sp) = self.spaces.get_mut(key) {
            for &(pos, id) in cells {
                sp.set(pos, id);
            }
            sp.set_note(mw_space_walk::encode_ring(&ring, None));
        }
        self.rings.insert(key, ring);
        key
    }

    /// 测试用：建一座真实熔星炉环（240 s 一圈、三层甲板），可选挂上归属 `owner`。
    pub(in crate::authority) fn forge_ring_for_test(&mut self, owned: bool) -> SpaceKey {
        let forge = mw_forge_ring::Forge {
            controller: BlockPos::new(0, 100, 0),
            facing: mw_forge_ring::Facing::North,
        };
        let ring = forge.ring();
        let key = self.spaces.create(mw_forge_ring::wrap());
        if let Some(sp) = self.spaces.get_mut(key) {
            let stone = mw_world::BlockId(1);
            mw_forge_ring::pave(sp, [stone; 3]);
            let mut note = mw_space_walk::encode_ring(&ring, None);
            if owned {
                let owner = mw_forge_ring::Owner::new(forge.controller);
                note.extend(mw_forge_ring::encode_owner(owner));
                self.owners.insert(key, owner);
            }
            sp.set_note(note);
        }
        self.rings.insert(key, ring);
        key
    }

    /// 测试用：替换环的附加数据。
    pub(in crate::authority) fn set_ring_note_for_test(&mut self, key: SpaceKey, note: Vec<u8>) {
        if let Some(sp) = self.spaces.get_mut(key) {
            sp.set_note(note);
        }
    }
}
