//! 单机存下的大环，服务端读得出来。
use super::*;
use mw_motion::{Drive, Quat, Seat};
use mw_space_store::SaveLedger;
use mw_space_walk::encode_ring;
use mw_world::AIR;

#[test]
fn a_ring_saved_by_the_single_player_game_opens_here() {
    let names = ["base:air", "base:stone"];
    let blocks = crate::save_read::block_registry(names).unwrap();
    let dir = std::env::temp_dir().join(format!("mw-decks-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut store = mw_save::DirStore::create(&dir, &blocks, Default::default()).unwrap();
    assert!(Decks::open(&mut store, &blocks).unwrap().rings.is_empty());

    let ring = Ring {
        seat: Seat {
            at: [10.0, 200.0, -4.0],
            turn: Quat::about([0.0, 1.0, 0.0], 0.5),
        },
        drive: Drive::steady(500, 0.25, 1.0 / 120.0),
    };
    let at = BlockPos::new(479, 2, 0);
    let mut made = Decks::default();
    let key = made.add_ring(ring, &[(at, BlockId(1))]);
    let space = made.spaces.get_mut(SpaceKey(key)).unwrap();
    space.set_note(encode_ring(&ring, None));
    let cart = made.spaces.create(None);
    made.spaces
        .get_mut(cart)
        .unwrap()
        .set_note(b"cart".to_vec());
    let mut ledger = SaveLedger::default();
    made.spaces.save(&mut store, &mut ledger, &blocks).unwrap();

    let read = Decks::open(&mut store, &blocks).unwrap();
    let deck = read.at(key, 9_000).unwrap();
    assert!(read.at(cart.0, 9_000).is_none(), "载具不挡开服，也还上不去");
    assert_eq!(deck.placed, made.at(key, 9_000).unwrap().placed);
    let is = |x, want| matches!(deck.cell(BlockPos::new(x, 2, 0)), DeckCell::Block(b) if b == want);
    assert!(is(-1, BlockId(1)) && is(479, BlockId(1)) && is(0, AIR));
    assert!(matches!(
        deck.cell(BlockPos::new(0, -4, 0)),
        DeckCell::Frame
    ));

    let space = made.spaces.get_mut(SpaceKey(key)).unwrap();
    space.set_note(b"broken".to_vec());
    made.spaces.save(&mut store, &mut ledger, &blocks).unwrap();
    assert!(
        Decks::open(&mut store, &blocks).is_err(),
        "坏掉的不能悄悄丢掉"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn open_in_checks_dim_version_vacuum_and_legacy_outer_deck() {
    use mw_space_walk::{encode_ring_state, RingSaveState, RING_NOTE_VERSION, RING_VACUUM_TAG};
    let blocks = crate::save_read::block_registry(["base:air", "base:stone"]).unwrap();
    let dir = std::env::temp_dir().join(format!("mw-decks-3554-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut store = mw_save::DirStore::create(&dir, &blocks, Default::default()).unwrap();
    let ring = Ring {
        seat: Seat {
            at: [0.5, 400.0, 0.5],
            turn: Quat::IDENTITY,
        },
        drive: Ring::drive_between_periods(0, 15.0, 15.0, 0),
    };
    let mut made = Decks::default();
    let key = made.add_ring(ring, &[]);
    let mut ledger = SaveLedger::default();
    let mut save_note = |made: &mut Decks, store: &mut mw_save::DirStore, note: Vec<u8>| {
        made.spaces.get_mut(SpaceKey(key)).unwrap().set_note(note);
        made.spaces.save(store, &mut ledger, &blocks).unwrap();
    };
    let state_with = |dim: Option<&str>, exts: Vec<String>| {
        encode_ring_state(&RingSaveState {
            version: RING_NOTE_VERSION,
            ring,
            time_ms: Some(0),
            dim: dim.map(str::to_owned),
            player: None,
            extensions: exts,
            migrated_from_legacy: false,
            unrecovered_fields: Vec::new(),
        })
    };

    // 跨维度环记录与未知版本必须拒绝。
    save_note(
        &mut made,
        &mut store,
        state_with(Some("pack:other"), vec![]),
    );
    assert!(Decks::open_in(&mut store, &blocks, "base:overworld").is_err());
    let bad_ver = state_with(Some("base:overworld"), vec![]);
    let bad_ver = String::from_utf8(bad_ver)
        .unwrap()
        .replace("version 2", "version 99");
    save_note(&mut made, &mut store, bad_ver.into_bytes());
    assert!(Decks::open_in(&mut store, &blocks, "base:overworld").is_err());

    // 独立真空环保留真空标记并下发给客户端。
    let vac_note = state_with(Some("base:overworld"), vec![RING_VACUUM_TAG.into()]);
    save_note(&mut made, &mut store, vac_note.clone());
    let read = Decks::open_in(&mut store, &blocks, "base:overworld").unwrap();
    assert!(read.ring_vacuum(SpaceKey(key)));
    let (_, _, _, wire_note) = read.rings().find(|(k, ..)| *k == key).unwrap();
    let wire_text = String::from_utf8(wire_note).unwrap();
    assert!(wire_text.contains(RING_VACUUM_TAG));

    // 熔星炉归属环必须忽略真空标记。
    let mut owned_note = vac_note;
    owned_note.extend(mw_forge_ring::encode_owner(mw_forge_ring::Owner::new(
        BlockPos::new(1, 2, 3),
    )));
    save_note(&mut made, &mut store, owned_note);
    let read = Decks::open_in(&mut store, &blocks, "base:overworld").unwrap();
    assert!(!read.ring_vacuum(SpaceKey(key)));
    assert_eq!(
        read.ring_external_gravity(SpaceKey(key)),
        read.dim_gravity_accel()
    );

    // 无版本旧档外甲板玩家触发脱困提示。
    save_note(
        &mut made,
        &mut store,
        b"seat 0.5 400 0.5 0 0 0 1\ndrive 0 1 0 0.05 0.05 0\nplayer 10 0 50 0 0\n".to_vec(),
    );
    let read = Decks::open_in(&mut store, &blocks, "base:overworld").unwrap();
    assert!(read.legacy.players.contains_key(&SpaceKey(key)));
    assert!(read
        .legacy
        .notices
        .iter()
        .any(|n| n.contains("暂未启用安全绳约束")));
    std::fs::remove_dir_all(&dir).unwrap();
}

impl Decks {
    pub(in crate::authority) fn space_for_test(&mut self, key: u32) -> &mut mw_space_store::Space {
        self.spaces.get_mut(SpaceKey(key)).unwrap()
    }
    pub(in crate::authority) fn add_ring(
        &mut self,
        ring: Ring,
        blocks: &[(BlockPos, BlockId)],
    ) -> u32 {
        use mw_ring::RingShape;
        let shape = RingShape::legacy();
        let wrap = mw_space_store::Wrap::new(shape.along(), shape.around());
        let key = self.spaces.create(wrap);
        let space = self.spaces.get_mut(key).unwrap();
        for &(at, block) in blocks {
            space.set(at, block);
        }
        self.rings.insert(key, ring);
        key.0
    }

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
