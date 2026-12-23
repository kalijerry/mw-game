//! 单机回归：钓鱼抛竿状态存档恢复、遗迹封门不可挖开且仅对应能级切割工具可切开。

use mw_items::{ItemStack, PlayerInv};
use mw_play::{default_items, Mode, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, Coord, AIR, UNBREAKABLE};
use std::time::Duration;

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

fn wait_chunks(g: &mut VoxelGame) {
    for _ in 0..80 {
        g.frame(&FrameInput::default(), 0.0);
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn look_at(g: &mut VoxelGame, target: BlockPos) {
    let eye = g.player().camera().eye;
    let d = glam::DVec3::new(
        target.x as f64 + 0.5,
        target.y as f64 + 0.5,
        target.z as f64 + 0.5,
    ) - eye;
    let yaw = d.x.atan2(-d.z) as f32;
    let horiz = (d.x * d.x + d.z * d.z).sqrt();
    let pitch = d.y.atan2(horiz) as f32;
    g.player_mut().look.yaw = yaw;
    g.player_mut().look.pitch = pitch;
}

#[test]
fn fishing_cast_survives_save_reopen_and_clears_after_reel_in() {
    let dir = std::env::temp_dir().join(format!(
        "mw-fishing-save-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = std::fs::remove_dir_all(&dir);

    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let rod = items.id("fishing_rod").unwrap();
    let fish = items.id("raw_fish").unwrap();
    inv.inv.set(0, Some(ItemStack::new(rod, 1)));
    inv.select(0);

    let mut game = VoxelGame::open(Some(dir.clone()), 2026, cfg()).unwrap();
    wait_chunks(&mut game);
    let water_id = game.registry().lookup("base:water").unwrap();
    let feet = game.player().body.pos;
    let water = BlockPos::new(
        feet.x.floor() as Coord,
        feet.y.floor() as Coord,
        feet.z.floor() as Coord + 2,
    );
    assert!(game.set_block(water, water_id).is_some());
    look_at(&mut game, water);

    let use_once = FrameInput {
        use_pressed: true,
        ..FrameInput::default()
    };
    let out = {
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        game.frame_with(&use_once, 0.05, &mut s)
    };
    assert!(
        out.notices.iter().any(|n| n.contains("抛竿")),
        "应提示抛竿: {:?}",
        out.notices
    );
    game.save().unwrap();
    let cast_saved = game
        .with_save_store(|st| {
            use mw_save::StateStore;
            st.read_state(mw_sandbox::fishing::SAVE_DOMAIN).unwrap()
        })
        .flatten();
    let (saved_water, saved_line, saved_told) =
        mw_sandbox::fishing::decode_cast(&cast_saved.expect("应写入 fishing 域")).unwrap();
    assert_eq!(saved_water, water);
    assert!(!saved_told);
    let saved_pos = game.player().body.pos;
    drop(game);

    // 重开同一存档，不重新抛竿，直接等到咬钩并提竿钓出一条生鱼。
    let mut reopened = VoxelGame::open(Some(dir.clone()), 2026, cfg()).unwrap();
    reopened.player_mut().teleport(saved_pos.as_vec3());
    wait_chunks(&mut reopened);
    look_at(&mut reopened, water);
    // 存档刚重开后游戏时刻未倒退，推进帧直至进入咬钩窗口（最多 20 秒）。
    let mut bite_seen = false;
    for _ in 0..400 {
        let out = {
            let mut s = Survival {
                inv: &mut inv,
                items: &items,
                mode: Mode::Survival,
            };
            reopened.frame_with(&FrameInput::default(), 0.05, &mut s)
        };
        if out.notices.iter().any(|n| n.contains("咬钩")) {
            bite_seen = true;
            break;
        }
        let now = reopened.sim_now_ms();
        if now >= saved_line.bite_at_ms && now < saved_line.bite_at_ms + 2_000 {
            break;
        }
    }
    assert!(bite_seen, "重开后应仍处于抛竿状态并收到咬钩提示");
    let reel = {
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        reopened.frame_with(&use_once, 0.05, &mut s)
    };
    assert!(
        reel.notices.iter().any(|n| n.contains("钓到")),
        "重开后应直接提竿钓上鱼: {:?}",
        reel.notices
    );
    let fish_count: u32 = inv
        .inv
        .slots()
        .iter()
        .flatten()
        .filter(|s| s.item == fish)
        .map(|s| s.count)
        .sum();
    assert_eq!(fish_count, 1);

    // 收竿后再存档，域应被移除以免旧线复活。
    reopened.save().unwrap();
    let cleared = reopened
        .with_save_store(|st| {
            use mw_save::StateStore;
            st.read_state(mw_sandbox::fishing::SAVE_DOMAIN).unwrap()
        })
        .flatten();
    assert!(cleared.is_none(), "收竿保存后不应保留旧抛竿状态");
    drop(reopened);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ruin_doors_cannot_be_mined_with_pickaxe_and_require_matching_cutter() {
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);

    let mut game = VoxelGame::open(None, 2026, cfg()).unwrap();
    wait_chunks(&mut game);
    let reg = game.registry_arc();
    for name in [
        "base:ruin_door_t1",
        "base:ruin_door_t2",
        "base:ruin_door_t3",
    ] {
        let id = reg.lookup(name).unwrap();
        let def = reg.def(id).unwrap();
        assert_eq!(def.break_ms, UNBREAKABLE, "{name} 应不可用镐挖开");
        assert!(def.usable, "{name} 应可右键交互");
    }

    let door_t1 = reg.lookup("base:ruin_door_t1").unwrap();
    let door_t2 = reg.lookup("base:ruin_door_t2").unwrap();
    let feet = game.player().body.pos;
    let p1 = BlockPos::new(
        feet.x.floor() as Coord,
        feet.y.floor() as Coord + 1,
        feet.z.floor() as Coord + 2,
    );
    let p2 = p1.offset([1, 0, 0]);
    let between = p1.offset([0, 0, -1]);
    assert!(game.set_block(between, AIR).is_some());
    assert!(game.set_block(between.offset([1, 0, 0]), AIR).is_some());
    assert!(game.set_block(p1, door_t1).is_some());
    assert!(game.set_block(p2, door_t2).is_some());

    let pick = items.id("iron_pick").unwrap();
    let cut1 = items.id("cut_tool_t1").unwrap();
    let cut2 = items.id("cut_tool_t2").unwrap();

    // 手持铁镐长按左键挖 t1，挖不开。
    inv.inv.set(0, Some(ItemStack::new(pick, 1)));
    inv.select(0);
    look_at(&mut game, p1);
    let attack = FrameInput {
        attack_held: true,
        ..FrameInput::default()
    };
    for _ in 0..120 {
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        game.frame_with(&attack, 0.1, &mut s);
    }
    assert_eq!(game.block(p1), Some(door_t1), "铁镐不应挖开封门");

    // 显式右键 iron_pick：提示需要能级 1 的切割工具。
    look_at(&mut game, p1);
    let use_once = FrameInput {
        use_pressed: true,
        ..FrameInput::default()
    };
    let out = {
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        game.frame_with(&use_once, 0.05, &mut s)
    };
    assert_eq!(
        out.target.map(|h| h.cell),
        Some(mw_player::CellVec::new(p1.x, p1.y, p1.z)),
        "应瞄准 t1 封门，eye={:?} block_between={:?}",
        out.camera.eye,
        game.block(between)
    );
    assert_eq!(game.block(p1), Some(door_t1));
    assert!(
        out.notices.iter().any(|n| n.contains("能级 1")),
        "{:?}",
        out.notices
    );

    // 手持 cut_tool_t1 右键 t2：能级不够，仍保持封门。
    inv.inv.set(0, Some(ItemStack::new(cut1, 1)));
    look_at(&mut game, p2);
    let out = {
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        game.frame_with(&use_once, 0.05, &mut s)
    };
    assert_eq!(game.block(p2), Some(door_t2));
    assert!(
        out.notices.iter().any(|n| n.contains("能级 2")),
        "{:?}",
        out.notices
    );

    // 手持 cut_tool_t1 右键 t1：切开为空气。
    look_at(&mut game, p1);
    {
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        game.frame_with(&use_once, 0.05, &mut s);
    }
    assert_eq!(game.block(p1), Some(AIR));

    // 手持 cut_tool_t2 右键 t2：切开为空气。
    inv.inv.set(0, Some(ItemStack::new(cut2, 1)));
    look_at(&mut game, p2);
    {
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        game.frame_with(&use_once, 0.05, &mut s);
    }
    assert_eq!(game.block(p2), Some(AIR));
}
