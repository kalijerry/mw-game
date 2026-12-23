//! 单机战斗反馈与敌怪窒息集成测试（仅在 `--features combat` 下编译）：
//! 1. 敌怪近战命中玩家施加护甲抗性减免后的击退并产出带扣血量与来源坐标的 `FxEvent::Hurt`；
//!    无敌帧、创造模式与死亡状态均不得施加击退或误发受击事件。
//! 2. 头部卡在实心不透明方块中的敌怪持续窒息闪红、致死并掉落战利品；玻璃与空气中安全。

#![cfg(feature = "combat")]

mod arena_kit;

use mw_items::{ItemStack, PlayerInv};
use mw_play::{
    combat_pack, DamageSource, FxEvent, Mode, PackConfig, Survival, VoxelGame, BONE_ITEM,
    MOB_WANDERER_KIND,
};
use mw_player::FrameInput;
use mw_runtime::Residency;
use mw_stream::StreamConfig;
use mw_world::{coord, BlockPos, BlockRegistry, Coord};

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

fn new_arena(seed: i64) -> VoxelGame {
    let mut g = VoxelGame::open_with_packs(
        &Default::default(),
        None,
        seed,
        cfg(),
        Default::default(),
        PackConfig::with_packs(vec![combat_pack()]),
    )
    .unwrap();
    for _ in 0..160 {
        g.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    arena_kit::flatten(&mut g);
    g
}

fn equip_heavy_iron(items: &mw_items::ItemRegistry, inv: &mut PlayerInv) {
    for (slot, part) in ["helmet", "chestplate", "leggings", "boots"]
        .iter()
        .enumerate()
    {
        let key = format!("heavy_iron_{part}");
        let id = items.id(&key).unwrap_or_else(|| panic!("missing {key}"));
        inv.armor.set(slot, Some(ItemStack::new(id, 1)));
    }
}

fn aim_at(g: &mut VoxelGame, pos_mm: [Coord; 3]) {
    let aim = glam::Vec3::new(
        pos_mm[0] as f32 / 1_000.0,
        pos_mm[1] as f32 / 1_000.0 + 0.9,
        pos_mm[2] as f32 / 1_000.0,
    );
    let dir = (aim - g.player().camera().eye.as_vec3()).normalize();
    g.player_mut().look.yaw = dir.x.atan2(-dir.z);
    g.player_mut().look.pitch = dir.y.clamp(-1.0, 1.0).asin();
}

/// 在玩家东侧 1.6 格放一只敌怪并先轻击一次解除新手保护，推进到敌怪反击命中。
fn run_first_mob_hit(armored: bool) -> (glam::Vec3, (u32, Option<[f64; 3]>)) {
    let mut g = new_arena(404);
    let (items, _) = mw_play::default_items().unwrap();
    let mut inv = PlayerInv::new();
    if armored {
        equip_heavy_iron(&items, &mut inv);
    }
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    // 同步一次护甲与体征基线。
    g.frame_with(&FrameInput::default(), 0.016, &mut s);
    let feet = g.player().body.pos;
    let mob_pos = [
        ((feet.x + 1.6) * 1_000.0) as Coord,
        (feet.y * 1_000.0) as Coord,
        (feet.z * 1_000.0) as Coord,
    ];
    g.spawn_actor_kind(MOB_WANDERER_KIND, mob_pos, Some(Residency::Ephemeral))
        .expect("mob_wanderer registered");
    // 徒手轻击一次提前结束开局保护，让敌怪立即追击并反击。
    aim_at(&mut g, mob_pos);
    g.frame_with(
        &FrameInput {
            attack_held: true,
            ..FrameInput::default()
        },
        0.016,
        &mut s,
    );
    for _ in 0..100 {
        let out = g.frame_with(&FrameInput::default(), 0.05, &mut s);
        if let Some(FxEvent::Hurt { amount, from, .. }) = out
            .fx_events
            .into_iter()
            .find(|e| matches!(e, FxEvent::Hurt { .. }))
        {
            return (g.player().body.vel, (amount, from));
        }
    }
    panic!("mob should hit survival player within 5s (armored={armored})");
}

#[test]
fn sp_mob_attack_applies_armor_reduced_knockback_and_hurt_fx() {
    let (bare_vel, (bare_dmg, bare_from)) = run_first_mob_hit(false);
    assert!(bare_dmg > 0, "裸装应扣血");
    assert!(
        bare_from.is_some(),
        "敌怪命中应携带来源坐标用于定向镜头反馈"
    );
    assert!(
        bare_vel.x < -2.0 && bare_vel.y > 1.0,
        "东侧敌怪应把玩家向西(-X)且略向上(+Y)击退: {bare_vel:?}"
    );

    let (armored_vel, (armored_dmg, armored_from)) = run_first_mob_hit(true);
    assert!(armored_dmg > 0 && armored_from.is_some());
    assert!(
        armored_vel.x.abs() < bare_vel.x.abs() * 0.7,
        "重铁全套(60% 击退抗性)应显著减弱水平击退: armored={armored_vel:?} bare={bare_vel:?}"
    );
}

#[test]
fn sp_mob_knockback_and_hurt_respect_creative_invuln_and_dead() {
    let mut g = new_arena(405);
    let (items, _) = mw_play::default_items().unwrap();
    let mut inv = PlayerInv::new();
    let mut creative = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Creative,
    };
    g.frame_with(&FrameInput::default(), 0.016, &mut creative);
    let feet = g.player().body.pos;
    let mob_pos = [
        ((feet.x + 1.2) * 1_000.0) as Coord,
        (feet.y * 1_000.0) as Coord,
        (feet.z * 1_000.0) as Coord,
    ];
    g.spawn_actor_kind(MOB_WANDERER_KIND, mob_pos, Some(Residency::Ephemeral))
        .expect("mob_wanderer registered");
    for _ in 0..40 {
        let out = g.frame_with(&FrameInput::default(), 0.05, &mut creative);
        assert!(
            !out.fx_events
                .iter()
                .any(|e| matches!(e, FxEvent::Hurt { .. })),
            "创造模式不得触发受击事件"
        );
        assert!(g.player().body.vel.x.abs() < 0.01, "创造模式不得被敌怪击退");
    }

    // 切回生存后先通过直接伤害进入 500 ms 无敌窗，再把速度归零，窗内不触发第二次受击或击退。
    creative.mode = Mode::Survival;
    g.frame_with(&FrameInput::default(), 0.016, &mut creative);
    assert!(g.apply_damage(DamageSource::Turret, 2).is_some());
    g.frame_with(&FrameInput::default(), 0.016, &mut creative);
    g.player_mut().body.vel = glam::Vec3::ZERO;
    for _ in 0..4 {
        let out = g.frame_with(&FrameInput::default(), 0.05, &mut creative);
        assert!(
            !out.fx_events
                .iter()
                .any(|e| matches!(e, FxEvent::Hurt { .. })),
            "无敌时间内不得重复触发受击事件"
        );
        assert!(
            g.player().body.vel.x.abs() < 0.01,
            "无敌时间内不得施加敌怪击退"
        );
    }

    // 死亡状态下也不得被击退或发受击事件。
    g.apply_damage(DamageSource::Command, u32::MAX);
    g.frame_with(&FrameInput::default(), 0.05, &mut creative);
    g.player_mut().body.vel = glam::Vec3::ZERO;
    for _ in 0..10 {
        let out = g.frame_with(&FrameInput::default(), 0.05, &mut creative);
        assert!(!out
            .fx_events
            .iter()
            .any(|e| matches!(e, FxEvent::Hurt { .. })));
        assert!(g.player().body.vel.x.abs() < 0.01);
    }
}

#[test]
fn sp_mob_suffocation_kills_in_solid_opaque_and_spares_glass_and_air() {
    let mut g = new_arena(406);
    let stone = g.registry().lookup("base:stone").unwrap();
    let glass = g.registry().lookup("base:glass").unwrap();
    let bone = g.items().id(BONE_ITEM).unwrap();
    let feet = mw_player::cell_at(g.player().body.pos);

    // 生存模式（开局保护期间敌怪不主动追击，且正常生成死亡战利品掉落）。
    let (items, _) = mw_play::default_items().unwrap();
    let mut inv = PlayerInv::new();
    let mut survival = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };

    // 三只敌怪：石块封头（窒息致死）、玻璃封头（透明不窒息）、露天空气（不窒息）。
    let buried_cell = BlockPos::new(feet.x + coord(4), feet.y, feet.z);
    let glass_cell = BlockPos::new(feet.x - coord(4), feet.y, feet.z);
    let air_cell = BlockPos::new(feet.x, feet.y, feet.z + coord(4));
    let cell_mm = |p: BlockPos| [p.x * 1_000 + 500, p.y * 1_000, p.z * 1_000 + 500];

    // 四周与头顶围石，确保石块内的敌怪头部严格处于实心不透明方块中。
    for dy in 0..=2 {
        for dx in -1..=1 {
            for dz in -1..=1 {
                if dy == 0 && dx == 0 && dz == 0 {
                    continue;
                }
                g.set_block(
                    BlockPos::new(
                        buried_cell.x + coord(dx),
                        buried_cell.y + coord(dy),
                        buried_cell.z + coord(dz),
                    ),
                    stone,
                );
            }
        }
    }
    g.set_block(
        BlockPos::new(glass_cell.x, glass_cell.y + coord(1), glass_cell.z),
        glass,
    );

    let buried_id = g
        .spawn_actor_kind(
            MOB_WANDERER_KIND,
            cell_mm(buried_cell),
            Some(Residency::Ephemeral),
        )
        .unwrap();
    let glass_id = g
        .spawn_actor_kind(
            MOB_WANDERER_KIND,
            cell_mm(glass_cell),
            Some(Residency::Ephemeral),
        )
        .unwrap();
    let air_id = g
        .spawn_actor_kind(
            MOB_WANDERER_KIND,
            cell_mm(air_cell),
            Some(Residency::Ephemeral),
        )
        .unwrap();

    let mut saw_hurt = false;
    let mut saw_bone_drop = false;
    // 游荡者 10 血，每 0.5 s 扣 1 血约 5 s 死，加 1 s 死亡动画掉落延迟，推进 10 s。
    for _ in 0..200 {
        let _ = g.frame_with(&FrameInput::default(), 0.05, &mut survival);
        if g.actor_hurt(buried_id) > 0.0 {
            saw_hurt = true;
        }
        if g.loose_items().any(|d| d.item == bone.0)
            || survival
                .inv
                .inv
                .slots()
                .iter()
                .flatten()
                .any(|st| st.item == bone)
        {
            saw_bone_drop = true;
        }
    }

    assert!(saw_hurt, "卡在实心不透明方块中的敌怪应触发受击红闪");
    assert!(
        g.actor_record(buried_id).is_none(),
        "卡在实心不透明方块中的敌怪应窒息死亡"
    );
    assert!(saw_bone_drop, "窒息死亡的敌怪应照常掉落骨头战利品");
    assert!(
        g.actor_record(glass_id).is_some(),
        "玻璃是非不透明方块，敌怪不得窒息死亡"
    );
    assert!(g.actor_record(air_id).is_some(), "空气中的敌怪不得窒息死亡");
}
