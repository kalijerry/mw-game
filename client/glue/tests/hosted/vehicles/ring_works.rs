//! 大环上的箱子和机器：照常运转，存盘重开还在，`/ring clear` 拆环时里面的东西还给在场的人。
use super::clicks_ring::{go, stay, step};
use crate::{creative, view, world, World};
use mw_net_glue::Stepper;
use mw_network::authority::Scene;
use mw_play::{FrameOutput, Survival};
use mw_player::FrameInput;
use mw_world::{BlockPos, Coord};

pub(super) const PLANKS: u32 = 40;
const COAL: u32 = 12;

/// 环上两样东西的内容记在哪。
#[derive(Clone, Copy)]
struct Site {
    chest: [Coord; 3],
    crusher: [Coord; 3],
}

/// 箱子旁边从下往上叠一台发电机、一段电缆和一台粉碎机，都装好料，发电机也加了燃料。
fn build(b: &Stepper) -> Site {
    let [x, y, z] = [b.at(0, 0, 0)].map(|p| [p.x as f64, p.y as f64, p.z as f64])[0];
    let work = move |s: &mut Scene<'_>| -> Result<Site, String> {
        let mut all = || -> Result<Site, _> {
            let ring = s.ring([x, y, z])?;
            let chest = s.put_on_ring(ring, [6, 0, 20], "chest")?;
            let engine = s.put_on_ring(ring, [3, 0, 20], "generator")?;
            s.put_on_ring(ring, [3, 1, 20], "cable_t1")?;
            let crusher = s.put_on_ring(ring, [3, 2, 20], "crusher")?;
            s.fill(chest, 0, "plank", PLANKS)?;
            s.feed(crusher, "coal", COAL)?;
            s.fuel(engine, "coal", 4)?;
            Ok(Site { chest, crusher })
        };
        all().map_err(|e: Box<dyn std::error::Error + Send + Sync>| format!("{e:#}"))
    };
    b.net.stage(work).unwrap().unwrap()
}

/// 箱子里的木板，粉碎机里的煤（算上在做的）和做好的粉。
fn held(b: &Stepper, site: Site) -> (u32, u32, u32) {
    let look = move |s: &mut Scene<'_>| {
        let planks = s.count(site.chest, "plank").unwrap();
        let [x, y, z] = site.crusher;
        let shop = &mut s.factory().unwrap().industry;
        let [coal, dust] = ["coal", "powder_coal"].map(|k| shop.items().id(k).unwrap().0);
        let (left, made) = shop
            .read_machine(BlockPos::new(x, y, z), |unit| {
                let doing = unit.capture().batches.into_iter().flat_map(|b| b.inputs);
                let doing: u32 = doing.filter(|i| i.0 == coal).map(|i| i.1).sum();
                (unit.input.count(coal) + doing, unit.output.count(dust))
            })
            .expect("粉碎机还在");
        (planks, left, made)
    };
    b.net.stage(look).unwrap()
}

#[test]
fn a_ring_keeps_its_works_running_and_gives_everything_back_when_cleared() {
    let World {
        bench: mut b,
        _tmp,
        dir,
    } = world(2026);
    creative(&mut b);
    let site = build(&b);
    b.beats(120).unwrap();
    let (planks, left, made) = held(&b, site);
    assert_eq!((planks, left + made), (PLANKS, COAL));
    assert!(made > 0, "电从电缆送到了");

    b.close(&dir).unwrap();
    let mut b = Stepper::open(&dir, view()).unwrap();
    let (planks, left, kept) = held(&b, site);
    assert_eq!((planks, left + kept), (PLANKS, COAL), "重开后都还在");
    assert!(kept >= made);
    b.beats(120).unwrap();
    let (_, left, more) = held(&b, site);
    assert!(more > kept, "重开后接着粉碎：{kept} -> {more}");
    assert_eq!(left + more, COAL);

    let had = ["plank", "coal", "powder_coal"].map(|k| b.count(k));
    b.net.server_command("/ring clear".into());
    b.beats_until("东西都还回来", 400, |b| {
        b.count("plank") == had[0] + PLANKS
            && b.count("coal") + b.count("powder_coal") == had[1] + had[2] + COAL
    })
    .unwrap();
    assert!(b.count("powder_coal") >= had[2] + more);
}

/// 点一下右键，交回这一帧的结果。
pub(super) fn click(b: &mut Stepper) -> FrameOutput {
    b.net.receive(&mut b.game, &b.items, &mut b.inv);
    let mut survival = Survival {
        inv: &mut b.inv,
        items: &b.items,
        mode: b.mode,
    };
    let press = FrameInput {
        use_pressed: true,
        use_held: true,
        ..Default::default()
    };
    let out = b.game.frame_with(&press, 0.05, &mut survival);
    b.net.send(&mut b.game, 0.05);
    out
}

/// 把准星指着的那格地面换成 `name`，画面上换好以后点它。返回内容记在哪和点出来的结果。
fn swap_and_click(b: &mut Stepper, name: &'static str) -> ([Coord; 3], FrameOutput) {
    let home = swap(b, name);
    (home.0, click(b))
}

/// 同上，只换不点。
pub(super) fn swap(b: &mut Stepper, name: &'static str) -> ([Coord; 3], ()) {
    let key = b.game.on_space().expect("站在环上").0;
    let cell = b.game.space_aim().expect("准星在环面上").cell;
    let at = BlockPos::new(cell[0], cell[1], cell[2]);
    let put = move |s: &mut Scene<'_>| {
        let home = s.put_on_ring(key.0, cell, name).unwrap();
        if name == "chest" {
            s.fill(home, 0, "plank", PLANKS).unwrap();
        }
        home
    };
    let home = b.net.stage(put).unwrap();
    let id = b.block_id(&format!("base:{name}"));
    let shown = (0..60).any(|_| {
        step(b, FrameInput::default());
        b.game.space_block(key, at) == Some(id)
    });
    assert!(shown, "没看到 {name}");
    (home, ())
}

/// 人会随环转到顶上掉下去，所以各样都赶在那之前点完。
#[test]
fn things_on_the_ring_open_for_whoever_stands_there() {
    let World {
        bench: mut b, _tmp, ..
    } = world(2026);
    creative(&mut b);
    b.net.server_command("/ring".into());
    go(&mut b);
    // 低头看身前一格。
    for _ in 0..15 {
        let off = b.game.deck_pose().unwrap().pitch + 1.0;
        let look = FrameInput {
            mouse_delta: glam::Vec2::new(0.0, off * 200.0),
            ..Default::default()
        };
        step(&mut b, look);
    }
    let pos = |[x, y, z]: [Coord; 3]| Some(BlockPos::new(x, y, z));

    let (_, out) = swap_and_click(&mut b, "workbench");
    assert!(out.bench, "工作台打得开");
    let (at, out) = swap_and_click(&mut b, "furnace");
    assert_eq!(out.furnace, pos(at), "熔炉打得开");
    let at = pos(at).unwrap();
    let data = b.chest(at).unwrap().expect("熔炉内容到了");
    b.game.install_remote_furnace(at, &data).unwrap();
    assert!(b.game.furnace_at(at).is_some());
    let (at, out) = swap_and_click(&mut b, "crusher");
    assert_eq!(out.opened, pos(at), "粉碎机打得开");
    assert!(b.machine(pos(at).unwrap()).unwrap().is_some());
    let (at, out) = swap_and_click(&mut b, "chest");
    assert_eq!(out.chest, pos(at), "箱子打得开");
    assert!(b.chest(pos(at).unwrap()).unwrap().is_some());

    // 挖掉箱子，里面的到手。
    let had = b.count("plank");
    step(
        &mut b,
        FrameInput {
            attack_held: true,
            ..Default::default()
        },
    );
    stay(&mut b, 20);
    assert_eq!(b.count("plank"), had + PLANKS, "{:?}", b.net.told);
}
