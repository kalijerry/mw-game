//! 发射器全量已登记底座物品世界行为的权威端回归测试。

use super::clock::{block_at, full_host, put_dispenser, set_blocks, step};
use crate::authority::state::AuthorityState;
use mw_items::{ItemRegistry, ItemStack};
use mw_mod_drops::{DropsSnapshot, DROPS_ID};
use mw_mod_vitals::StatusKind;
use mw_sandbox::brewing_recipes::{
    effect_code, BrewBottle, PotionForm, POTION_PAYLOAD_DOMAIN, POTION_PAYLOAD_VERSION,
};
use mw_sandbox::cauldron::CauldronContents;
use mw_sandbox::copper_golem::CARVED_PUMPKIN_BLOCK;
use mw_session::PlayerId;
use mw_transport::{CART_CHEST_KIND, CART_FURNACE_KIND, CART_HOPPER_KIND, CART_TNT_KIND};
use std::sync::Arc;

fn stack(reg: &Arc<ItemRegistry>, key: &str, count: u32) -> ItemStack {
    ItemStack::new(reg.id(key).unwrap(), count)
}

fn pulse(st: &mut AuthorityState, lever: [i64; 3]) {
    set_blocks(st, &[(lever, "base:lever")]);
    step(st, 1);
    set_blocks(st, &[(lever, "base:lever_on")]);
    step(st, 1);
}

#[test]
fn dispenser_cauldron_powder_snow_bottles_and_campfire_relight() {
    let (mut st, reg) = full_host();
    step(&mut st, 1);
    let dim = st.route.cur_dim.as_str().to_owned();

    // 炼药锅倒入与舀回细雪桶。
    let disp = [2, 4, 2];
    let cauld = [3, 4, 2];
    set_blocks(&mut st, &[(cauld, "base:cauldron")]);
    put_dispenser(
        &mut st,
        &reg,
        disp,
        "base:dispenser:east",
        &[(0, stack(&reg, "powder_snow_bucket", 1))],
    );
    pulse(&mut st, [1, 4, 2]);
    assert_eq!(
        st.tools
            .cauldrons
            .cauldrons
            .get(&(dim.clone(), cauld))
            .map(|c| c.contents),
        Some(CauldronContents::PowderSnow { level: 3 })
    );
    assert_eq!(
        st.chests.containers.get(disp).unwrap().slots()[0].map(|s| reg.get(s.item).key.as_str()),
        Some("bucket")
    );
    pulse(&mut st, [1, 4, 2]);
    assert!(!st
        .tools
        .cauldrons
        .cauldrons
        .contains_key(&(dim.clone(), cauld)));
    assert_eq!(
        st.chests.containers.get(disp).unwrap().slots()[0].map(|s| reg.get(s.item).key.as_str()),
        Some("powder_snow_bucket")
    );

    // 玻璃瓶从水方块装水瓶（不消耗水源）。
    let bottle_disp = [2, 8, 2];
    set_blocks(&mut st, &[([3, 8, 2], "base:water")]);
    put_dispenser(
        &mut st,
        &reg,
        bottle_disp,
        "base:dispenser:east",
        &[(0, stack(&reg, "glass_bottle", 1))],
    );
    pulse(&mut st, [1, 8, 2]);
    assert_eq!(block_at(&st, [3, 8, 2]), "base:water");
    assert_eq!(
        st.chests.containers.get(bottle_disp).unwrap().slots()[0]
            .map(|s| reg.get(s.item).key.as_str()),
        Some("water_bottle")
    );

    // 玻璃瓶从炼药锅装取带载荷药水瓶。
    let pot_disp = [2, 12, 2];
    let pot_cauld = [3, 12, 2];
    let spec = BrewBottle::Potion {
        effect: effect_code::SPEED,
        amplifier: 0,
        duration_ms: 180_000,
        form: PotionForm::Drink,
        extended: false,
    };
    set_blocks(&mut st, &[(pot_cauld, "base:cauldron")]);
    st.tools.cauldrons.cauldrons.insert(
        (dim, pot_cauld),
        mw_sandbox::cauldron::Cauldron {
            contents: CauldronContents::Potion { spec, level: 1 },
            drip_acc_ms: 0,
        },
    );
    put_dispenser(
        &mut st,
        &reg,
        pot_disp,
        "base:dispenser:east",
        &[(0, stack(&reg, "glass_bottle", 1))],
    );
    pulse(&mut st, [1, 12, 2]);
    let filled = st.chests.containers.get(pot_disp).unwrap().slots()[0].unwrap();
    assert_eq!(reg.get(filled.item).key, "potion");
    assert!(reg.payload(filled, POTION_PAYLOAD_DOMAIN).is_some());

    // fire_starter 复燃熄灭篝火而不消耗自身。
    let camp_disp = [8, 4, 2];
    set_blocks(&mut st, &[([9, 4, 2], "base:campfire_unlit")]);
    put_dispenser(
        &mut st,
        &reg,
        camp_disp,
        "base:dispenser:east",
        &[(0, stack(&reg, "fire_starter", 1))],
    );
    pulse(&mut st, [7, 4, 2]);
    assert_eq!(block_at(&st, [9, 4, 2]), "base:campfire");
    assert_eq!(
        st.chests.containers.get(camp_disp).unwrap().slots()[0].map_or(0, |s| s.count),
        1
    );
}

#[test]
fn dispenser_places_all_carts_portable_box_and_summons_copper_golem() {
    let (mut st, reg) = full_host();
    step(&mut st, 1);

    for (i, (item, kind)) in [
        ("cart_chest", CART_CHEST_KIND),
        ("cart_hopper", CART_HOPPER_KIND),
        ("cart_furnace", CART_FURNACE_KIND),
        ("cart_tnt", CART_TNT_KIND),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 4 + (i as i64) * 3;
        set_blocks(&mut st, &[([3, y, 6], "base:rail")]);
        put_dispenser(
            &mut st,
            &reg,
            [2, y, 6],
            "base:dispenser:east",
            &[(0, stack(&reg, item, 1))],
        );
        pulse(&mut st, [1, y, 6]);
        let list = st.wildlife.active_of(kind);
        assert_eq!(list.len(), 1, "missing {kind}");
        assert!(
            st.wildlife.carts.get(list[0].0).is_some(),
            "uninitialized {kind}"
        );
    }

    // 便携折叠储物箱带内容放置。
    let mut inner = vec![None; mw_items::PORTABLE_BOX_SLOTS];
    inner[0] = Some(stack(&reg, "cobble", 17));
    let packed =
        mw_mod_containers::portable::pack_box_item(&reg, "base:portable_box", &inner).unwrap();
    put_dispenser(
        &mut st,
        &reg,
        [8, 4, 6],
        "base:dispenser:east",
        &[(0, packed)],
    );
    pulse(&mut st, [7, 4, 6]);
    assert_eq!(block_at(&st, [9, 4, 6]), "base:portable_box");
    assert_eq!(
        st.chests.containers.get([9, 4, 6]).unwrap().slots()[0].map(|s| s.count),
        Some(17)
    );

    // 雕瓜放在铜块上方原子召唤铜傀儡。
    set_blocks(&mut st, &[([9, 7, 6], "base:copper_block")]);
    put_dispenser(
        &mut st,
        &reg,
        [8, 8, 6],
        "base:dispenser:east",
        &[(0, stack(&reg, "carved_pumpkin", 1))],
    );
    pulse(&mut st, [7, 8, 6]);
    assert_eq!(block_at(&st, [9, 8, 6]), "base:air");
    assert_eq!(block_at(&st, [9, 7, 6]), "base:air");
    assert_eq!(st.copper_golems.golems.len(), 1);
    let _ = CARVED_PUMPKIN_BLOCK;
}

#[test]
fn dispenser_applies_splash_lingering_potions_and_equips_player_armor() {
    let (mut st, reg) = full_host();
    step(&mut st, 1);

    let p = PlayerId(1);
    let feet = [3.5, 4.0, 10.5];
    st.admit_player(p, None, feet, 0);
    st.life.vitals.admit(p.0, 0);
    st.stand_for_test(p, feet);
    st.online.active_players.insert(p, 0);

    // 给前方玩家穿戴铁头盔，已穿戴后第二次触发不覆盖不吞件。
    let helm = stack(&reg, "iron_helmet", 1);
    put_dispenser(
        &mut st,
        &reg,
        [2, 4, 10],
        "base:dispenser:east",
        &[(0, helm), (1, helm)],
    );
    pulse(&mut st, [1, 4, 10]);
    assert_eq!(
        st.players
            .core(p)
            .unwrap()
            .active()
            .armor
            .get(0)
            .map(|s| reg.get(s.item).key.as_str()),
        Some("iron_helmet")
    );
    pulse(&mut st, [1, 4, 10]);
    assert_eq!(
        st.chests.containers.get([2, 4, 10]).unwrap().slots()[1].map_or(0, |s| s.count),
        1
    );

    // 喷溅药水生效；滞留药水生成云雾；无载荷喷溅瓶作为普通掉落物吐出。
    let splash_spec = BrewBottle::Potion {
        effect: effect_code::SPEED,
        amplifier: 0,
        duration_ms: 10_000,
        form: PotionForm::Splash,
        extended: false,
    };
    let with_potion = |key: &str, spec: BrewBottle| {
        let mut raw = vec![POTION_PAYLOAD_VERSION];
        raw.extend_from_slice(&spec.encode());
        reg.with_entry(
            stack(&reg, key, 1),
            &format!("payload.{POTION_PAYLOAD_DOMAIN}"),
            Some(raw),
        )
    };
    let splash_stack = with_potion("splash_potion", splash_spec);
    let linger_spec = BrewBottle::Potion {
        effect: effect_code::SPEED,
        amplifier: 0,
        duration_ms: 10_000,
        form: PotionForm::Lingering,
        extended: false,
    };
    let linger_stack = with_potion("lingering_potion", linger_spec);
    put_dispenser(
        &mut st,
        &reg,
        [2, 5, 10],
        "base:dispenser:east",
        &[
            (0, splash_stack),
            (1, linger_stack),
            (2, stack(&reg, "splash_potion", 1)),
        ],
    );
    pulse(&mut st, [1, 5, 10]);
    assert!(st
        .status_effects(p)
        .is_some_and(|e| e.has(StatusKind::Speed)));
    pulse(&mut st, [1, 5, 10]);
    assert_eq!(st.tools.potion_clouds.clouds.len(), 1);
    pulse(&mut st, [1, 5, 10]);
    assert_eq!(
        st.world
            .snapshot_of::<DropsSnapshot>(DROPS_ID)
            .map_or(0, |(_, s)| s.drop_count),
        1
    );
}
