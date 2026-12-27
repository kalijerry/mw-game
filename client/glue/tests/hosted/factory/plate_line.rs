//! 足尺寸压板线在真实一局里：拿着一件对准已放好的一件就接上，连成线后从任意一格接电、进料，整批压，画面跟着走。
use super::machine_kit::contents;
use crate::{creative, view};
use mw_net_glue::Stepper;
use mw_play::{conduit_group, Mode, SitePage};
use mw_scene::voxel::{models::Models, parts_spec::Templates, rig::Look};
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};

const PIECES: [&str; 4] = ["press_t5", "mill_stand", "mill_cooling", "mill_coiler"];

fn models() -> Models {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/packs/default/");
    let read = |f: &str| std::fs::read_to_string(format!("{dir}{f}")).unwrap();
    let templates = Templates::parse(&read("models/templates.json")).unwrap();
    let blocks = mw_pack_index::blocks_json(std::path::Path::new(dir)).unwrap();
    let mut models = Models::from_pack(&templates, &blocks, &conduit_group).unwrap();
    let rigs = mw_scene::voxel::rig::book::topics(dir.as_ref()).unwrap();
    models.add_rigs(&blocks, &rigs).unwrap();
    models
}

/// 半空里一块石台，人站在上面朝南看；返回玩家前方第三格，加热炉的主格放在那里。
fn game(dir: &std::path::Path) -> (Stepper, BlockPos) {
    mw_network::authority::create_world(dir, 7).unwrap();
    let cfg = StreamConfig {
        radius_h: 5,
        ..view()
    };
    let mut b = Stepper::open_with(&models(), dir, cfg).unwrap();
    creative(&mut b);
    let up = b.at(0, 32, 0);
    b.go([up.x, up.y, up.z]).unwrap();
    b.command("/gamemode survival".into(), |_| true).unwrap();
    b.mode = Mode::Survival;
    b.beats(5).unwrap();
    let furnace = b.at(0, 0, 3);
    (b, furnace)
}

/// 放好加热炉，再拿着其余各件一次次对着它点右键。
fn build(b: &mut Stepper, furnace: BlockPos) {
    b.set([0, 0, 3], "base:mill_furnace").unwrap();
    b.beats(20).unwrap();
    for piece in PIECES {
        let id = b.block_id(&format!("base:{piece}"));
        b.hold(piece, 1).unwrap();
        b.aim([0.5, 0.6, 3.0]);
        b.click().unwrap();
        // 接在线的空头上，离点的那一格很远。
        b.until(piece, |b| {
            b.count(piece) == 0
                && (-45..=45).any(|x| b.game.block(furnace.offset([x, 0, 0])) == Some(id))
        })
        .unwrap_or_else(|e| panic!("{piece} 没用掉：{e}"));
    }
}

/// 服务端对压机停摆原因的判断，写成文字（本包不直接依赖机器库）。
fn held(b: &mut Stepper, press: BlockPos) -> String {
    let found = b.net.stage(move |s| {
        let factory = s.factory().unwrap();
        format!("{:?}", factory.industry.shop.diagnose(press))
    });
    found.unwrap()
}

/// 服务端回给 `at` 的窗口是不是站点页。
fn site_page(b: &mut Stepper, at: BlockPos) -> bool {
    SitePage::matches(&contents(b, at))
}

#[test]
fn pieces_join_by_aiming_and_the_line_runs_from_any_cell() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut b, furnace) = game(&tmp.path().join("world"));
    build(&mut b, furnace);
    b.beats(4).unwrap();
    // 朝南看着放，正面朝北，线往西边（玩家右手）还是东边由朝向定：朝北时往东排。
    let press = furnace.offset([13, 0, 0]);
    let coiler = furnace.offset([13 + 6 + 9 + 15, 0, 0]);
    for (at, name) in [(press, "press_t5"), (coiler, "mill_coiler")] {
        let id = b.game.registry().lookup(&format!("base:{name}")).unwrap();
        assert_eq!(b.game.block(at), Some(id), "{name}");
    }
    assert_eq!(b.game.rig_stands().len(), 5, "停着时没有钢在走");

    // 控制柜和配电柜背靠加热炉，配齐才开工；每件点开是自己的页面。
    assert_eq!(held(&mut b, press), "Some(Unserved)");
    b.set([-1, 0, 17], "base:plant_control:south").unwrap();
    b.set([2, 0, 17], "base:plant_power:south").unwrap();
    b.beats(4).unwrap();
    assert_ne!(held(&mut b, press), "Some(Unserved)");
    assert!(site_page(&mut b, coiler) && !site_page(&mut b, press));

    // 电从卷取机最东头的走道接，料从加热炉最西头进。
    let cable = coiler.offset([9, 1, 1]);
    let power = coiler.offset([10, 1, 1]);
    let source = furnace.offset([-13, 0, 6]);
    for (at, name) in [
        (cable, "cable_t5"),
        (power, "creative_source"),
        (source, "crusher"),
        (source.offset([1, 0, 0]), "pipe_t0"),
        (source.offset([2, 0, 0]), "pipe_t0"),
    ] {
        let o = b.at(0, 0, 0);
        let rel = [at.x - o.x, at.y - o.y, at.z - o.z].map(|v| v as i32);
        b.set(rel, &format!("base:{name}")).unwrap();
    }
    b.beats(4).unwrap();
    let plate = b.items.id("iron_plate").unwrap().0;
    let ingot = b.items.id("iron_ingot").unwrap().0;
    b.net
        .stage(move |s| {
            let ind = &mut s.factory().unwrap().industry;
            assert!(ind.use_block(power), "电源调到五档");
            ind.with_machine(source, |m| m.output.insert(ingot, 24));
            let recipes = ind.shop.recipes_at(press);
            let rolls = recipes.iter().find(|r| r.outputs[0].0 == plate).unwrap().id;
            ind.shop.set_recipe_choice(press, Some(rolls)).unwrap();
        })
        .unwrap();
    let (mut ran, mut made) = (false, 0);
    for _ in 0..200 {
        b.beats(10).unwrap();
        let mut stands = b.game.rig_stands();
        // 送料的粉碎机和背后两台柜子也有造型，不算在线里。
        let feeder = source.x as f64;
        let cabinet = furnace.z as f64 + 14.;
        stands.retain(|s| s.placed.at[0] != feeder && s.placed.at[2] != cabinet);
        if stands.len() == 6 {
            ran = true;
            let line = &stands[..5];
            assert!(line.iter().all(|s| s.placed.look == Look::Run));
            let first = line[0].placed.seconds;
            assert!(line.iter().all(|s| s.placed.seconds == first), "同一个节拍");
            let steel = &stands[5].placed;
            assert_eq!(
                steel.at,
                [furnace.x as f64 - 10., furnace.y as f64, furnace.z as f64]
            );
        }
        made = b
            .net
            .stage(move |s| {
                let ind = &mut s.factory().unwrap().industry;
                ind.with_machine(press, |m| m.output.count(plate)).unwrap()
            })
            .unwrap();
        if made > 0 && ran {
            break;
        }
    }
    let why = held(&mut b, press);
    assert!(ran && made > 0, "开过工 {ran}，压出 {made} 块，{why}");
}
