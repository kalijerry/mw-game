//! 厂房有一部分区块不在场：看不到的保持原样，看得到的改动立刻生效（#1888）。
mod plant_kit;

use mw_plant_line::Res;
use mw_world::{ChunkPos, WorldEvent, AIR};
use plant_kit::*;

/// 主厂区所在区块流出，留在场的西墙又被改动：设备、在制批次与洁净度都保留，回来后接着生产。
#[test]
fn an_unloaded_chunk_keeps_the_devices_the_work_and_the_clean_air() {
    let (mut world, mut site) = built();
    let mut io = Io {
        stock: 6,
        ..Io::default()
    };
    run(&world, &mut site, &mut io, 97_000);
    let before = site.view(TERM).unwrap();
    assert!(before.busy > 0 && before.formed);

    let home = TERM.chunk();
    world.1.push(home);
    // 相关部件变化会重新汇总，外壳变化会重检成形；两件事都看不到另一半。
    world.set(&mut site, p(-1, 1, 1), FILTER);
    world.set(&mut site, p(-1, 2, 2), FILTER);
    site.recheck(&world);
    let view = site.view(TERM).unwrap();
    assert_eq!((view.devices, view.busy), (2, before.busy));
    assert!(view.formed);
    assert_eq!(view.cleanliness, before.cleanliness);

    world.1.clear();
    site.on_events(&world, &[WorldEvent::ChunkLoaded(home)]);
    run(&world, &mut site, &mut io, 30_000);
    let view = site.view(TERM).unwrap();
    assert!(view.formed && view.devices == 2);
    let made = io.got.get(&Res::Item(20)).copied().unwrap_or(0);
    assert!(made >= 6 * 6, "六批都要出货，不多不少地接上：{made}");
    assert_eq!((io.stock, view.busy), (0, 0));
}

/// 厂房跨在两个区块上，原点那边流出；留在场的西边有墙、进料口和过滤器。
fn half_away() -> (Grid, mw_mod_plant::PlantSite) {
    let (mut world, mut site) = built();
    run(&world, &mut site, &mut Io::default(), 200_000);
    assert_eq!(site.view(TERM).unwrap().cleanliness, 100);
    world.1.push(TERM.chunk());
    (world, site)
}

/// 在场的墙开了洞，不等另一半回来就判漏停产。
#[test]
fn a_hole_in_a_loaded_wall_leaks_at_once() {
    let (mut world, mut site) = half_away();
    let hole = p(-1, 1, 1);
    world.set(&mut site, hole, AIR);
    let mut io = Io {
        stock: 4,
        ..Io::default()
    };
    run(&world, &mut site, &mut io, 30_000);
    let view = site.view(TERM).unwrap();
    assert_eq!((view.formed, view.cleanliness), (false, 0));
    assert_eq!((view.gaps, io.got.len()), (vec![hole], 0));
    // 回来后结论不变，补上墙恢复。
    world.1.clear();
    site.on_events(&world, &[WorldEvent::ChunkLoaded(TERM.chunk())]);
    run(&world, &mut site, &mut io, 50);
    assert!(!site.view(TERM).unwrap().formed);
    world.set(&mut site, hole, WALL);
    run(&world, &mut site, &mut io, 50);
    let view = site.view(TERM).unwrap();
    assert!(view.formed && view.devices == 2);
}

/// 厂房整个在场，只是洞外的空气往上探进了没载入的区块：同样是漏。
#[test]
fn a_hole_leaks_even_when_the_sky_above_is_not_loaded() {
    let (mut world, mut site) = built();
    run(&world, &mut site, &mut Io::default(), 200_000);
    for x in -1..=0 {
        world.1.push(ChunkPos::new(x, 1, 0));
    }
    world.set(&mut site, p(-1, 1, 1), AIR);
    run(&world, &mut site, &mut Io::default(), 200);
    let view = site.view(TERM).unwrap();
    assert_eq!((view.formed, view.cleanliness), (false, 0));
}

/// 不在场的是西边：在场的一台机器拆掉立刻少一台，看不到的墙上进料口与能量口照旧。
#[test]
fn a_device_removed_from_the_loaded_half_stops_at_once() {
    let (mut world, mut site) = built();
    run(&world, &mut site, &mut Io::default(), 200_000);
    let west = ChunkPos::new(-1, 0, 0);
    world.1.push(west);
    world.set(&mut site, p(2, 0, 1), AIR);
    let view = site.view(TERM).unwrap();
    assert_eq!((view.formed, view.devices), (true, 1));
    assert_eq!(site.power_ports(TERM), [p(-1, 0, 4)]);
    // 少看到的西边回来，少掉的口照实去掉。
    world.0.insert(p(-1, 0, 4), WALL);
    world.1.clear();
    site.on_events(&world, &[WorldEvent::ChunkLoaded(west)]);
    assert_eq!(site.power_ports(TERM), []);
    assert_eq!(site.view(TERM).unwrap().devices, 1);
}
