//! 饮食与厨房模组接线集成测试：进阶备料/菜肴联动、编解码拒收、步长无关确定性与 64 位远坐标隔离。

use mw_mod_diet::{
    cookware_provides, DietModule, DietSnapshot, DietSystem, DishCooked, KitchenSite,
    KitchenSitesModule, KitchenSnapshot, MealEaten, DIET_ID, KITCHEN_SITES_ID, MIN_FEAST_DISHES,
};
use mw_runtime::sites::Site;
use mw_runtime::{
    BlockPos, BuildError, Builder, Context, Module, ModuleSet, RawCmd, Stage, System, Wake, World,
    WorldConfig,
};
use std::sync::{Arc, Mutex};

const FAR_X: i64 = 1_000_000_000_000;
const FAR_Z: i64 = -2_000_000_000_000;

fn send(w: &mut World, target: &str, player: u64, op: u64, text: &str) -> Result<Vec<u8>, String> {
    let expected_revision = if target == DIET_ID {
        w.snapshot::<DietSnapshot>().unwrap().0
    } else {
        w.snapshot::<KitchenSnapshot>().unwrap().0
    };
    let cmd = RawCmd {
        target: target.into(),
        player,
        op: if target == DIET_ID { op } else { op + 1_000 },
        expected_revision,
        payload: text.as_bytes().to_vec(),
    };
    w.submit(cmd)
        .map(|r| r.output)
        .map_err(|e| format!("{e:?}"))
}

fn diet_snap(w: &World) -> &DietSnapshot {
    w.snapshot::<DietSnapshot>().unwrap().1
}

fn kitchen_snap(w: &World) -> &KitchenSnapshot {
    w.snapshot::<KitchenSnapshot>().unwrap().1
}

#[derive(Clone, Default)]
struct EventObs(Arc<Mutex<Vec<MealEaten>>>, Arc<Mutex<Vec<DishCooked>>>);

impl System for EventObs {
    type Snapshot = usize;
    fn name(&self) -> &'static str {
        "base:diet_wiring_obs"
    }
    fn stage(&self) -> Stage {
        Stage::Snapshot
    }
    fn first_wake(&self) -> Wake {
        Wake::EveryTick
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let (mut mg, mut cg) = (self.0.lock().unwrap(), self.1.lock().unwrap());
        let (ml, cl) = (mg.len(), cg.len());
        mg.extend(ctx.events::<MealEaten>().map(|(_, e)| e.clone()));
        cg.extend(ctx.events::<DishCooked>().map(|(_, e)| *e));
        if mg.len() != ml || cg.len() != cl {
            ctx.changed();
        }
        Wake::EveryTick
    }
    fn snapshot(&self) -> usize {
        self.0.lock().unwrap().len() + self.1.lock().unwrap().len()
    }
    fn save(&self) -> Vec<u8> {
        vec![]
    }
    fn restore(&self, _: u32, _: &[u8]) -> Result<Self, String> {
        Ok(Self::default())
    }
}

struct ObsMod(EventObs);
impl Module for ObsMod {
    fn id(&self) -> &'static str {
        "base:diet_wiring_obs"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(self.0.clone())
    }
}

fn cfg(threads: usize) -> WorldConfig {
    WorldConfig {
        seed: 91,
        tick_ms: 50,
        threads,
    }
}

#[test]
fn kitchen_site_prep_chain_and_diet_prepare_consume_wiring() {
    assert_eq!(cookware_provides("base:cookware_juicer"), Some(&["榨"][..]));
    let obs = EventObs::default();
    let mut w = ModuleSet::new()
        .add(DietModule)
        .add(KitchenSitesModule)
        .add(ObsMod(obs.clone()))
        .build(cfg(1))
        .unwrap();

    // 灶台站点多步备料链（面粉、奶油、黄油、盐、腌肉）与出货盘/料仓分流。
    let k_cmds = [
        "place 0 64 0",
        "store 0 64 0 cookware_board 1",
        "store 0 64 0 cookware_clay_pot 1",
        "store 0 64 0 cookware_earth_oven 1",
        "store 0 64 0 cookware_juicer 1",
        "store 0 64 0 cookware_ferment_jar 1",
        "store 0 64 0 produce_wheat 2",
        "store 0 64 0 milk 1",
        "store 0 64 0 sand 4",
        "store 0 64 0 raw_meat 1",
        "prep 0 64 0 flour_wheat",
        "prep 0 64 0 flour_wheat",
        "prep 0 64 0 cream",
        "prep 0 64 0 butter",
        "prep 0 64 0 salt",
        "prep 0 64 0 salted_meat",
    ];
    for (i, line) in k_cmds.iter().enumerate() {
        send(&mut w, KITCHEN_SITES_ID, 1, (i + 1) as u64, line).unwrap();
    }
    let origin = BlockPos::new(0, 64, 0);
    let st = &kitchen_snap(&w)[&origin];
    assert_eq!(st.pantry.get("flour_wheat"), Some(&2));
    assert_eq!(st.pantry.get("butter"), Some(&1));
    assert_eq!(st.out.get("salted_meat"), Some(&1));
    assert!(!st.pantry.contains_key("salt") && st.kinds().len() >= 2);
    for (i, line) in [
        "kind 0 64 0",
        "back 0 64 0",
        "cook 0 64 0 dish_bake_wheat",
        "unload 0 64 0 salted_meat 1",
        "empty 0 64 0",
        "strip 0 64 0",
    ]
    .iter()
    .enumerate()
    {
        send(&mut w, KITCHEN_SITES_ID, 1, (17 + i) as u64, line).unwrap();
    }
    let after = &kitchen_snap(&w)[&origin];
    assert!(after.cookware.is_empty() && after.pantry.is_empty());
    assert_eq!(after.out.get("dish_bake_wheat"), Some(&1));
    assert_eq!(after.out.get("cookware_board"), Some(&1));

    // prepare 缺水原子拒收，补水后成功入包并更新图鉴；事件联动与越权拒收。
    for (op, l) in [
        (1, "player_join 1"),
        (2, "bag_put 1 base:tea_dried 1"),
        (3, "kitchen_process 煮"),
    ] {
        send(&mut w, DIET_ID, 1, op, l).unwrap();
    }
    assert!(send(&mut w, DIET_ID, 1, 4, "prepare 1 base:dish_infuse_tea").is_err());
    assert_eq!(diet_snap(&w).total_cooked, 0);
    send(&mut w, DIET_ID, 1, 5, "kitchen_water 1500").unwrap();
    send(&mut w, DIET_ID, 1, 6, "prepare 1 base:dish_infuse_tea").unwrap();
    assert_eq!(diet_snap(&w).kitchen_water_micro, 500);
    assert_eq!(diet_snap(&w).recipe_book.cooked_later_distinct, 1);
    assert!(!diet_snap(&w).milestone().feast_ready && MIN_FEAST_DISHES > 1);
    send(
        &mut w,
        DIET_ID,
        1,
        7,
        "eat 1 base:dish_infuse_tea 4 produce",
    )
    .unwrap();
    w.step().unwrap();
    assert_eq!(
        (obs.1.lock().unwrap().len(), obs.0.lock().unwrap().len()),
        (1, 1)
    );
    assert!(send(&mut w, DIET_ID, 2, 8, "bag_put 1 base:rice 1").is_err());
    assert!(send(&mut w, DIET_ID, 1, 9, "consume 1 base:nonexistent_dish").is_err());
}

#[test]
fn diet_codec_and_kitchen_site_reject_corrupted_truncated_and_invalid_payloads() {
    let mut sys = DietSystem::empty();
    let far_add = format!("cabinet_add {FAR_X} 64 {FAR_Z} 3");
    let far_put = format!("cabinet_put {FAR_X} 64 {FAR_Z} 0 base:tea_dried 2");
    for cmd in [
        "player_join 1",
        "player_join 2",
        "kitchen_water 2000",
        "kitchen_process 煮",
        far_add.as_str(),
        far_put.as_str(),
        "prepare 1 base:dish_infuse_tea",
        "eat 1 base:dish_infuse_tea 4 produce",
        "bag_put 2 base:berry 3",
    ] {
        sys.command(0, cmd.as_bytes()).unwrap();
    }
    let saved = sys.save();
    let restored = sys.restore(1, &saved).unwrap();
    assert_eq!(restored.save(), saved);
    let rs = restored.snapshot();
    assert_eq!((rs.player_count, rs.kitchen_cabinets), (2, 1));
    assert_eq!(
        rs.recipe_book.eaten_counts.get("base:dish_infuse_tea"),
        Some(&1)
    );
    for bad in [
        &[][..],
        &saved[..saved.len() - 1],
        &saved[..saved.len() / 2],
    ] {
        assert!(sys.restore(1, bad).is_err());
    }
    assert!(sys.restore(0, &saved).is_err() && sys.restore(2, &saved).is_err());
    let mut extra = saved.clone();
    extra.push(0x42);
    assert!(sys.restore(1, &extra).is_err());
    let tag = 0x3130_4B44u32.to_le_bytes();
    let pos = saved.windows(4).position(|w| w == tag).expect("DK01 tag");
    let mut bad_tag = saved.clone();
    bad_tag[pos] ^= 0xFF;
    assert!(sys.restore(1, &bad_tag).is_err());

    let mut site = KitchenSite::default();
    site.edit("store", &["cookware_steamer", "1"]).unwrap();
    site.edit("store", &["produce_wheat", "3"]).unwrap();
    assert_eq!(
        KitchenSite::decode(&site.encode()).unwrap().view(),
        site.view()
    );
    for bad in [
        &[0xFF, 0xFE][..],
        b"k not_a_num\n",
        b"p flour_wheat -1\n",
        b"bad line\n",
    ] {
        assert!(KitchenSite::decode(bad).is_err());
    }
}

fn drive_far_world(mode: u8) -> (u64, DietSnapshot, KitchenSnapshot) {
    let mut w = ModuleSet::new()
        .add(DietModule)
        .add(KitchenSitesModule)
        .build(cfg(2))
        .unwrap();
    let far_a = format!("{FAR_X} 64 {FAR_Z}");
    let far_b = format!("{} 64 {FAR_Z}", FAR_X + 2);
    for (op, line) in [
        (1, "player_join 1".into()),
        (2, "kitchen_water 2000".into()),
        (3, "kitchen_process 煮".into()),
        (4, format!("cabinet_add {far_a} 1")),
        (5, format!("cabinet_put {far_a} 0 base:tea_dried 1")),
        (6, "prepare 1 base:dish_infuse_tea".into()),
    ] {
        send(&mut w, DIET_ID, 1, op, &line).unwrap();
    }
    for (op, line) in [
        (1, format!("place {far_a}")),
        (2, format!("place {far_b}")),
        (3, format!("store {far_a} cookware_board 1")),
        (4, format!("store {far_a} produce_wheat 2")),
        (5, format!("prep {far_a} flour_wheat")),
    ] {
        send(&mut w, KITCHEN_SITES_ID, 1, op, &line).unwrap();
    }
    let steps: &[u64] = match mode {
        0 => &[1_200],
        1 => &[50; 24],
        _ => &[150, 300, 750],
    };
    for &ms in steps {
        let _ = w.advance(ms).unwrap();
    }
    (w.digest(), diet_snap(&w).clone(), kitchen_snap(&w).clone())
}

#[test]
fn step_size_invariance_and_far_coord_kitchen_isolation() {
    let (d0, ds0, ks0) = drive_far_world(0);
    let (d1, ds1, ks1) = drive_far_world(1);
    let (d2, ds2, ks2) = drive_far_world(2);
    assert_eq!((d0, &ds0, &ks0), (d1, &ds1, &ks1));
    assert_eq!((d0, &ds0, &ks0), (d2, &ds2, &ks2));
    let (va, vb) = (
        &ks0[&BlockPos::new(FAR_X, 64, FAR_Z)],
        &ks0[&BlockPos::new(FAR_X + 2, 64, FAR_Z)],
    );
    assert_eq!(va.pantry.get("flour_wheat"), Some(&1));
    assert_eq!(va.pantry.get("produce_wheat"), Some(&1));
    assert!(vb.cookware.is_empty() && vb.pantry.is_empty() && vb.out.is_empty());
    assert_eq!((ds0.kitchen_cabinets, ds0.kitchen_water_micro), (1, 1000));
}
