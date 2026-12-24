//! 单机护甲的爆炸击退抗性（联机/新单机对应回归见 `client/glue/tests/hosted/survival/misc_blast_knockback.rs`）。

#[allow(dead_code)]
mod common;
#[allow(dead_code)]
mod life_kit;

use life_kit::{sandbox, settle};
use mw_items::{ItemStack, PlayerInv};
use mw_play::{Mode, Survival};
use mw_player::FrameInput;
use mw_world::{BlockPos, BlockRegistry};

fn armor_bag() -> (mw_items::ItemRegistry, PlayerInv) {
    let (items, _) = mw_play::default_items().unwrap();
    let inv = PlayerInv::new();
    (items, inv)
}

fn equip_set(items: &mw_items::ItemRegistry, inv: &mut PlayerInv, prefix: &str) {
    let parts = ["helmet", "chestplate", "leggings", "boots"];
    for (slot, part) in parts.iter().enumerate() {
        let key = format!("{prefix}_{part}");
        let id = items.id(&key).unwrap_or_else(|| panic!("missing {key}"));
        inv.armor.set(slot, Some(ItemStack::new(id, 1)));
    }
}

#[test]
fn knockback_resistance_scales_explosion_shove_velocity() {
    fn peak_speed(armored: bool) -> f32 {
        let mut g = sandbox(None, 7);
        settle(&mut g);
        let (items, mut inv) = armor_bag();
        if armored {
            equip_set(&items, &mut inv, "heavy_iron");
        }
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        g.frame_with(&FrameInput::default(), 0.016, &mut s);
        let feet = mw_player::cell_at(g.player().body.pos);
        let charge = BlockPos::new(feet.x + 2, feet.y, feet.z);
        let tnt = g.registry().lookup("base:tnt").unwrap();
        g.set_block(charge, tnt);
        g.ignite_charges(&[[charge.x, charge.y, charge.z]], 50);
        let mut peak = 0.0f32;
        for _ in 0..80 {
            g.frame_with(&FrameInput::default(), 0.016, &mut s);
            peak = peak.max(g.player().body.vel.length());
            if !g.blast_active() && peak > 0.0 {
                break;
            }
        }
        peak
    }

    let bare = peak_speed(false);
    let clad = peak_speed(true);
    assert!(bare > 1.0, "无甲爆炸应产生明显击退速度: {bare}");
    assert!(
        clad < bare * 0.65,
        "重铁全套（60% 击退抗性）应大幅减弱击退: bare={bare}, clad={clad}"
    );
}
