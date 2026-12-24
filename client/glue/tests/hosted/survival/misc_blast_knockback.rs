//! 爆炸对生存玩家的击退推力与护甲击退抗性（对照旧单机 `client/play/tests/armor_combat.rs`，#3910）。
use super::misc_blast_kit::{is, put};
use super::misc_flat::flat;
use glam::Vec3;
use mw_net_glue::{Stepper, Window};
use mw_player::FrameInput;
use mw_ui::slot_ops::{SlotOp, KIND_QUICK};
use mw_ui::slots::Region;
use std::time::{Duration, Instant};

/// 装备重铁全套护甲（60% 击退抗性）。
fn equip_heavy_iron(b: &mut Stepper) {
    for part in ["helmet", "chestplate", "leggings", "boots"] {
        let key = format!("heavy_iron_{part}");
        b.hold(&key, 1).unwrap();
        let op = SlotOp {
            region: Region::Player,
            kind: KIND_QUICK,
            slot: b.inv.selected as u16,
            slot2: 0,
            button: 0,
            count: 1,
        };
        b.slots(Window::Inventory, &[op]).unwrap();
        b.until("穿上护甲", |b| b.count(&key) == 0).unwrap();
    }
    b.beats(2).unwrap();
}

/// 在玩家东侧 `dx` 格放一枚炸药并点燃，返回冲击波作用期间的最大速度、最低生命值和是否触发过伤害。
fn blast_peak_at(dx: i32, armored: bool) -> (f32, Vec3, u32, u32) {
    let mut w = flat(7);
    let b = &mut w.bench;
    b.beats(10).unwrap();
    if armored {
        equip_heavy_iron(b);
    }
    let start_hp = b.game.vitals_view().health;
    let charge = [dx, 0, 0];
    put(b, charge, "base:tnt");
    // 用旁边的拉杆点燃，玩家全程保持生存模式。
    put(b, [dx + 1, 0, 0], "base:lever_on");

    let mut peak_vel = Vec3::ZERO;
    let mut peak_horiz = 0.0f32;
    let mut min_hp = start_hp;
    let mut saw_blast = false;
    let mut ticks = 0;
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline {
        b.net.receive(&mut b.game, &b.items, &mut b.inv);
        let vel = b.game.player().body.vel;
        let horiz = vel.x.hypot(vel.z);
        if horiz > peak_horiz {
            peak_horiz = horiz;
            peak_vel = vel;
        }
        if is(b, charge, "base:air") {
            saw_blast = true;
        }
        b.frame(FrameInput::default());
        min_hp = min_hp.min(b.game.vitals_view().health);
        if ticks < 160 {
            b.net.tick().unwrap();
            ticks += 1;
        } else if saw_blast && peak_horiz > 0.0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(saw_blast, "炸药应在时限内起爆 (dx={dx}, armored={armored})");
    (peak_horiz, peak_vel, start_hp, min_hp)
}

#[test]
fn blast_pushes_survival_player_and_armor_reduces_knockback() {
    let (bare, bare_vel, bare_start, bare_min) = blast_peak_at(3, false);
    let (clad, clad_vel, clad_start, clad_min) = blast_peak_at(3, true);
    eprintln!(
        "dx=3 bare_h={bare:.3} vel={bare_vel:?} hp={bare_start}->{bare_min}; \
         clad_h={clad:.3} vel={clad_vel:?} hp={clad_start}->{clad_min}"
    );
    assert!(
        bare > 1.0 && bare_vel.x < -1.0,
        "东侧爆炸应把玩家向西(-X)明显推开: bare={bare} vel={bare_vel:?}"
    );
    assert!(
        clad < bare * 0.65,
        "重铁全套（60% 击退抗性）应大幅减弱击退: bare={bare} clad={clad}"
    );
}

#[test]
fn outer_blast_ring_still_shoves_player_without_damage() {
    let (bare7, bare7_vel, bare7_start, bare7_min) = blast_peak_at(7, false);
    let (clad7, clad7_vel, clad7_start, clad7_min) = blast_peak_at(7, true);
    eprintln!(
        "dx=7 bare_h={bare7:.3} vel={bare7_vel:?} hp={bare7_start}->{bare7_min}; \
         clad_h={clad7:.3} vel={clad7_vel:?} hp={clad7_start}->{clad7_min}"
    );
    assert_eq!(bare7_min, bare7_start, "外圈冲击波不应扣血");
    assert!(
        bare7 > 0.5 && bare7_vel.x < -0.5,
        "外圈无伤冲击波仍应把玩家向西推开: bare={bare7} vel={bare7_vel:?}"
    );
    assert!(
        clad7 > 0.0 && clad7 < bare7 * 0.65,
        "重铁全套应大幅减弱外圈冲击波击退: bare={bare7} clad={clad7}"
    );
}
