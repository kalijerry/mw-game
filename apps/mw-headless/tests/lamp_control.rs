//! 实际电路读数、整份供电授权和已有装备账本之间的接口。

use mw_circuit::{Look, Piece, Site, Switch};
use mw_mod_gear::GearSystem;
use mw_packs::lamps::{Facing, Fixture, LampControl};
use mw_power::{Grid, GridSpec, LoadReq, Port, Source, SourceKind};
use mw_runtime::System;

#[test]
fn power_and_switch_are_independent_from_signal_and_optics() {
    let mut input = LampControl {
        fixture: Fixture::Ceiling,
        enabled: true,
        signal: None,
        invert: true,
    };
    assert_eq!(input.demand(), 1);
    assert_eq!(input.powered(1), Some(Fixture::Ceiling));
    input.signal = Some(true);
    assert_eq!(input.demand(), 0);
    assert_eq!(input.powered(5), None);
    input.signal = Some(false);
    for lens in [
        Fixture::Fixed(Facing::East),
        Fixture::Rotating,
        Fixture::Warning { red: false },
        Fixture::Warning { red: true },
    ] {
        input.fixture = lens;
        assert_eq!(input.demand(), 5);
        assert_eq!(input.powered(4), None);
        assert_eq!(input.powered(5), Some(lens));
    }
    input.enabled = false;
    assert_eq!(input.powered(5), None);
}

fn run(step: u64, readers: &[u64]) -> (u64, u64, Vec<u8>) {
    let port = Port {
        node: 0,
        tier: 1,
        width: 1,
        seq: 0,
    };
    let mut grid = Grid::new(GridSpec {
        nodes: 1,
        sources: vec![Source {
            port,
            kind: SourceKind::Fuel,
            priority: 0,
            max_output: 5,
        }],
        ..Default::default()
    });
    grid.add_fuel(0, 20_000);
    let mut site = Site::new();
    site.advance(0, &[]);
    site.edit([1, 0, 0], Some(Piece::Wire(0)));
    site.edit([2, 0, 0], Some(Piece::Lamp(Look::Off)));
    let mut gear = GearSystem::empty();
    gear.command(0, b"lamp_add 1 2 0 0 0 east").unwrap();

    // 开 250 毫秒，供电不足 250，恢复 650，开关关 350，再开 500。最后拆掉灯。
    for (at, end, lever, supply, lit) in [
        (250, 500, true, 5, true),
        (500, 750, true, 4, false),
        (750, 1400, true, 5, true),
        (1400, 1750, false, 5, false),
        (1750, 2250, true, 5, true),
        (2250, 3250, true, 5, false),
    ] {
        site.edit([0, 0, 0], Some(Piece::Switch(Switch::Lever, lever)));
        if at == 2250 {
            site.edit([2, 0, 0], None);
        }
        site.advance(at, &[]);
        let input = LampControl {
            fixture: Fixture::Rotating,
            enabled: true,
            signal: Some(site.level([2, 0, 0]) > 0),
            invert: false,
        };
        grid.set_source_rating(0, 1, supply);
        let load = LoadReq {
            id: 1,
            port,
            min_tier: 1,
            demand: input.demand(),
        };
        let request = (load.demand > 0).then_some(load);
        let flow = grid.dispatch(request.as_slice());
        let grant = flow.loads.first().map_or(0, |l| l.granted);
        let cmd = input
            .switch_command(&gear.snapshot().lamps[0], grant)
            .unwrap();
        gear.command(at, cmd.as_bytes()).unwrap();
        let lamp = gear.snapshot().lamps[0];
        assert_eq!(lamp.on, lit, "{at}");
        assert_eq!(input.switch_command(&lamp, grant), None);
        if at == 500 {
            gear = gear.restore(gear.version(), &gear.save()).unwrap();
        }
        for &frames in readers {
            for _ in 0..frames {
                let view = gear.snapshot();
                assert_eq!(view.lamps[0].on, input.powered(grant).is_some());
            }
        }
        let mut left = end - at;
        while left > 0 {
            let dt = step.min(left);
            grid.advance(&flow, dt);
            left -= dt;
        }
    }
    let used = gear.snapshot().total_lamp_energy;
    (used, 20_000 - grid.fuel(0), gear.save())
}

#[test]
fn two_viewers_reconnect_and_removal_never_add_energy() {
    let single = run(1000, &[1]);
    assert_eq!((single.0, single.1), (7, 7000));
    assert_eq!(run(13, &[30, 144]), single);
    assert_eq!(run(1, &[]), single);
}
