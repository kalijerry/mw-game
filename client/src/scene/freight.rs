//! Shapes are measured in 32nds of a cell. The simulation owns each parcel.
//! Only the small hover of an item lying on the ground uses display time.
use super::{
    Block, Cell, Cube, Model, World, DIRS, FRAME, GOLD, INK, MINT, RED, SILVER, STEEL, TEAL, WHITE,
};
use mw_factory::freight::{Freight, Kind, INITIAL_CARGO, SINK_CAPACITY};
use std::collections::BTreeMap;

const COPPER: u32 = 0xe66d27;
const BRASS: u32 = 0xffcb57;

pub(super) fn depot(m: &mut Model, source: bool) {
    let (paint, trim) = if source {
        (0xd68023, GOLD)
    } else {
        (TEAL, MINT)
    };
    m.add([16., 16., 16.], [27., 25., 27.], paint);
    for y in [2., 29.] {
        m.add([16., y, 16.], [31., 3., 31.], INK);
        m.add([16., y + 1.35, 16.], [31.5, 0.8, 31.5], STEEL);
    }
    for x in [3., 29.] {
        for z in [3., 29.] {
            m.add([x, 16., z], [3., 26., 3.], FRAME);
            for y in [4., 27.] {
                m.add([x, y, z], [4.5, 2.5, 4.5], SILVER);
            }
        }
    }
    for n in 0..5 {
        let x = 6. + n as f32 * 5.;
        m.add([x, 30.8, 16.], [4.4, 1.2, 25.], trim);
        m.add([x, 16., 2.], [3., 20., 2.], trim);
    }
    for x in [1.5, 30.5] {
        m.add([x, 16., 16.], [2., 18., 23.], FRAME);
        m.add([x, 16., 16.], [2.5, 12., 16.], INK);
        for y in [8.4, 23.6] {
            m.add([x, y, 16.], [3., 1.4, 17.], trim);
        }
    }
    // Raised front hatch, loading/unloading stencil and inset level gauge.
    m.add([13., 16., 30.], [15., 19., 1.8], trim);
    m.add([13., 16., 31.], [13., 16., 0.8], INK);
    m.add([24., 16., 30.], [5.5, 19., 2.], FRAME);
    let sign = if source { 1. } else { -1. };
    m.lit([13., 16. - sign, 31.65], [3., 8., 0.5], WHITE, 0.4);
    for i in 0..3 {
        let u = i as f32 * 1.6;
        m.lit(
            [13., 16. + (2. + u) * sign, 31.7],
            [9. - 2. * u, 1.6, 0.5],
            WHITE,
            0.4,
        );
    }
}

fn gauge(m: &mut Model, level: u32, capacity: u32, color: u32) {
    for i in 0..8 {
        let on = level * 8 > i * capacity;
        let paint = if !on {
            INK
        } else if level == capacity && color == MINT {
            RED
        } else {
            color
        };
        m.lit(
            [24., 9. + 2. * i as f32, 31.3],
            [3.6, 1.45, 0.6],
            paint,
            if on { 0.7 } else { 0. },
        );
    }
}

pub(super) fn tracks(out: &mut Vec<Cube>, world: &World, line: &Freight) {
    let next: BTreeMap<_, _> = world
        .transfer
        .windows(2)
        .map(|pair| (pair[0], pair[1]))
        .collect();
    for (pos, kind, _, _) in line.pipes() {
        let m = &mut Model::device(out, pos);
        let roof = kind == Kind::Sealed;
        let trim = if roof { MINT } else { GOLD };
        let neighbor = |d: Cell| std::array::from_fn(|i| pos[i] + d[i]);
        let joined = DIRS.map(|d| {
            matches!(
                world.blocks.get(&neighbor(d)),
                Some(Block::Press | Block::Warehouse | Block::Pipe)
            )
        });
        if !joined[3] {
            m.add([16., 1.2, 16.], [12., 2.4, 16.], INK);
            m.add([16., 2.9, 16.], [10., 1., 14.], STEEL);
            m.add([16., 6.2, 16.], [5., 6., 7.], FRAME);
            m.add([16., 6., 16.], [5.7, 1.8, 7.7], trim);
            m.add([16., 10., 16.], [13., 3., 13.], FRAME);
        }
        // Corner posts leave a clear sight line to the cargo at junctions.
        for x in [9., 23.] {
            for z in [9., 23.] {
                let height = if roof { 12. } else { 6. };
                m.add([x, 10. + height * 0.5, z], [2., height, 2.], FRAME);
                m.add([x, 10. + height, z], [2.2, 1.4, 2.2], trim);
            }
        }
        if roof && !joined[2] {
            m.add([16., 22., 16.], [12., 2., 12.], TEAL);
            m.add([16., 23., 16.], [9., 1., 9.], SILVER);
        }
        for (i, d) in DIRS.into_iter().enumerate() {
            if joined[i] {
                arm(m, i, roof, next.get(&pos) == Some(&neighbor(d)));
            }
        }
    }
}

// Orient one half-segment. Distance follows the outgoing face, including risers.
fn arm(m: &mut Model, face: usize, roof: bool, arrow: bool) {
    let axis = face / 2;
    let sign = if face % 2 == 0 { 1. } else { -1. };
    let orient = |[d, h, w]: [f32; 3]| match axis {
        0 => [d, h, w],
        1 => [h, d, w],
        _ => [w, h, d],
    };
    let mut piece = |[d, h, w]: [f32; 3], size, color, glow| {
        let center = orient([d * sign, h, w]).map(|v| v + 16.);
        m.lit(center, orient(size), color, glow);
    };
    let trim = if roof { MINT } else { GOLD };
    piece([11., -6., 0.], [10., 3., 14.], INK, 0.);
    for d in [7.5, 11., 14.5] {
        piece([d, -4.5, 0.], [2.4, 1., 11.], STEEL, 0.);
    }
    if roof {
        piece([11., 6., 0.], [10., 2., 13.], TEAL, 0.);
        piece([15., 7., 0.], [2., 1.5, 15.], SILVER, 0.);
    }
    for side in [-1., 1.] {
        let w = 7. * side;
        piece([12., -4., w], [8., 5., 2.], FRAME, 0.);
        piece([12., -1.8, w], [8., 1.2, 2.1], trim, 0.18);
        if roof {
            piece([12., 5., w], [8., 2., 2.], MINT, 0.3);
            piece([15., 1.5, w], [1.5, 6., 2.], STEEL, 0.);
        }
        if arrow {
            for i in 0..3 {
                let k = i as f32;
                piece(
                    [10. + 1.3 * k, -4.1, w + 1.2 * side],
                    [1.3, 3.6 - 1.1 * k, 0.5],
                    trim,
                    0.9,
                );
            }
        }
    }
}

pub(super) fn moving(out: &mut Vec<Cube>, world: &World, line: &Freight, seconds: f32) {
    let route: BTreeMap<_, _> = world
        .transfer
        .windows(3)
        .map(|w| (w[1], (w[0], w[2])))
        .collect();
    for (&cell, &block) in &world.blocks {
        match block {
            Block::Press => gauge(
                &mut Model::device(out, cell),
                line.source(),
                INITIAL_CARGO,
                GOLD,
            ),
            Block::Warehouse => gauge(
                &mut Model::device(out, cell),
                line.sink(),
                SINK_CAPACITY,
                MINT,
            ),
            _ => {}
        }
    }
    for (cell, kind, count, ms) in line.pipes() {
        if count == 0 {
            continue;
        }
        let next = route.get(&cell).copied();
        let center = parcel_position(cell, next, ms as f32 / kind.duration_ms() as f32);
        let m = &mut Model::device(out, cell);
        pallet(m, center, count);
        if next.is_none() || ms >= kind.duration_ms() {
            m.lit([16., 10., 23.], [7., 2., 1.5], RED, 0.92);
        }
    }
    for (cell, kind, load) in line.drops() {
        dropped(&mut Model::device(out, cell), kind, load, seconds);
    }
}

fn parcel_position(cell: Cell, turn: Option<(Cell, Cell)>, fraction: f32) -> [f32; 3] {
    let Some((from, to)) = turn else {
        return [16.; 3];
    };
    let neighbor = if fraction < 0.5 { from } else { to };
    let d = ((fraction - 0.5) * 32.).abs();
    std::array::from_fn(|i| 16. + (neighbor[i] - cell[i]) as f32 * d)
}

fn pallet(m: &mut Model, [x, y, z]: [f32; 3], count: u32) {
    m.add([x, y - 3.4, z], [8.2, 1.2, 8.2], INK);
    for i in 0..count {
        let p = y - 1.95 + i as f32 * 1.75;
        m.add([x, p, z], [7.3, 1.5, 7.3], COPPER);
        m.lit([x, p + 0.47, z], [7.5, 0.58, 7.5], BRASS, 0.44);
    }
    m.lit(
        [x, y - 2.55 + count as f32 * 1.75, z],
        [2.3, 0.45, 7.5],
        WHITE,
        0.45,
    );
}

fn dropped(m: &mut Model, kind: Kind, load: u32, seconds: f32) {
    let h = 8. + (seconds * 3.6).sin();
    let closed = kind == Kind::Sealed;
    let trim = if closed { MINT } else { GOLD };
    m.add([16., h - 2., 16.], [12., 3., 10.], FRAME);
    for x in [11., 21.] {
        m.add([x, h, 16.], [2., 6., 10.], trim);
        m.lit([x, h + 3., 16.], [2., 1., 10.], WHITE, 0.6);
    }
    if closed {
        m.add([16., h + 3., 16.], [8., 2., 10.], TEAL);
        for i in 0..load {
            m.add([13. + 2. * i as f32, h + 0.8, 16.], [1.6, 2.3, 10.], BRASS);
        }
    } else {
        for (i, [x, z]) in [[7., 20.], [23., 24.], [14., 26.], [19., 8.]]
            .into_iter()
            .take(load as usize)
            .enumerate()
        {
            let y = 2.8 + (seconds * 3. + i as f32).sin() * 0.6;
            m.add([x, y, z], [6.5, 2.6, 4.5], COPPER);
            m.lit([x, y + 1.4, z], [5.7, 0.8, 3.7], BRASS, 0.55);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turning_parcels_pass_through_the_center_before_climbing() {
        let turn = Some(([-1, 0, 0], [0, 1, 0]));
        let at = |phase| parcel_position([0; 3], turn, phase);
        assert_eq!(at(0.25), [8., 16., 16.]);
        assert_eq!(at(0.5), [16.; 3]);
        assert_eq!(at(0.75), [16., 24., 16.]);
        assert_eq!(parcel_position([0; 3], None, 0.75), [16.; 3]);
    }

    #[test]
    fn only_dropped_items_animate_without_simulation_time() {
        let mut world = World::transport();
        let render = |w: &World, t| super::super::moving(w, &w.view(), t);
        let before = world.save();
        assert_eq!(render(&world, 0.), render(&world, 1.));
        assert_eq!(before, world.save());
        world.use_pipe(true, Kind::Open, false).unwrap();
        let broken = world.save();
        let frame = render(&world, 0.);
        assert_ne!(frame, render(&world, 1.));
        assert_eq!(frame, render(&World::restore(&broken).unwrap(), 0.));
        assert_eq!(broken, world.save());
    }
}
