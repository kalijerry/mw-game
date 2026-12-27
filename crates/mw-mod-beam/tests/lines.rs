//! 世界里的束线：直线、分束、储存环，以及缺泵缺电的后果。

use mw_beam::{Reject, Terminal};
use mw_mod_beam::{BeamSite, Cell, Why};
use mw_world::{BlockDef, BlockPos, BlockRegistry, Registry, WorldEvent, AIR};

const NAMES: [(&str, Cell); 11] = [
    ("p", Cell::ProtonSource),
    ("e", Cell::ElectronSource),
    ("pipe", Cell::Pipe),
    ("cav", Cell::Cavity),
    ("quad", Cell::Quad),
    ("bend", Cell::Bend(1)),
    ("junction", Cell::Junction),
    ("implant", Cell::End(Terminal::Implant)),
    ("litho", Cell::End(Terminal::Lithography)),
    ("pump", Cell::Pump),
    ("power", Cell::Power),
];

/// 按 (x, z, 名字) 摆一层。
fn lay(blocks: &[(i32, i32, &str)]) -> BeamSite {
    let mut reg = Registry::new();
    for (name, _) in NAMES {
        reg.register(BlockDef::solid(&format!("base:{name}"), 0))
            .unwrap();
    }
    let mut site = BeamSite::new(&reg, &NAMES);
    let events: Vec<_> = blocks
        .iter()
        .map(|&(x, z, name)| WorldEvent::BlockChanged {
            pos: BlockPos::new(x.into(), 0, z.into()),
            old: AIR,
            new: reg.lookup(&format!("base:{name}")).unwrap(),
        })
        .collect();
    site.apply(&events);
    site
}

fn at(x: i32, z: i32) -> BlockPos {
    BlockPos::new(x.into(), 0, z.into())
}

/// 质子源、两个加速腔、一个离子注入终端；`cabinets` 决定腔旁边有没有泵和电。
fn straight(cabinets: bool) -> BeamSite {
    let mut blocks = vec![
        (0, 0, "p"),
        (1, 0, "quad"),
        (2, 0, "cav"),
        (3, 0, "cav"),
        (4, 0, "implant"),
    ];
    if cabinets {
        blocks.extend([(2, 1, "pump"), (2, -1, "power")]);
    }
    lay(&blocks)
}

#[test]
fn cavities_need_a_pump_and_power_beside_them() {
    assert_eq!(straight(true).status()[&at(4, 0)], Ok(1000));
    assert_eq!(
        straight(false).status()[&at(4, 0)],
        Err(Why::Beam(Reject::TooSoft { least: 10 }))
    );
}

#[test]
fn a_junction_shares_the_beam_between_its_terminals() {
    let site = lay(&[
        (0, 0, "p"),
        (1, 0, "quad"),
        (2, 0, "cav"),
        (3, 0, "junction"),
        (4, 0, "implant"),
        (3, 1, "implant"),
        (2, -1, "pump"),
        (2, 1, "power"),
    ]);
    let status = site.status();
    assert_eq!(status[&at(4, 0)], Ok(500));
    assert_eq!(status[&at(3, 1)], Ok(500));
}

/// 质子从西边注入岔口 (2,0)，环向东绕一圈从北边回来，引出口朝南。
fn ring() -> Vec<(i32, i32, &'static str)> {
    let mut blocks = vec![(0, 0, "p"), (1, 0, "quad"), (2, 0, "junction")];
    let path = [
        (3, 0, "cav"),
        (4, 0, "quad"),
        (5, 0, "bend"),
        (5, 1, "cav"),
        (5, 2, "quad"),
        (5, 3, "cav"),
        (5, 4, "bend"),
        (4, 4, "cav"),
        (3, 4, "quad"),
        (2, 4, "pipe"),
        (1, 4, "cav"),
        (0, 4, "bend"),
        (0, 3, "quad"),
        (0, 2, "bend"),
        (1, 2, "cav"),
        (2, 2, "bend"),
        (2, 1, "quad"),
    ];
    blocks.extend(path);
    blocks.extend([
        (1, 1, "power"),
        (4, 2, "power"),
        (3, 3, "power"),
        (1, 5, "power"),
    ]);
    blocks.extend([(4, 1, "pump"), (3, 2, "pump"), (1, 3, "pump")]);
    blocks.push((2, -1, "implant"));
    blocks
}

#[test]
fn a_closed_ring_feeds_the_side_exit() {
    // 最短直边只有一段，环的能量停在 40，正好给离子注入。
    let rate = lay(&ring()).status()[&at(2, -1)];
    assert!(rate.is_ok(), "{rate:?}");
    // 拆掉一段管道，环断了，引出口收不到。
    let broken: Vec<_> = ring()
        .into_iter()
        .filter(|b| (b.0, b.1) != (2, 4))
        .collect();
    assert!(lay(&broken).status()[&at(2, -1)].is_err());
}

#[test]
fn lines_survive_saving() {
    let site = straight(true);
    let mut again = straight(false);
    again.load(&site.save()).unwrap();
    assert_eq!(again.status(), site.status());
}
