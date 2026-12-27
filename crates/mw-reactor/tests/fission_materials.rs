//! 堆芯材料：锆包壳、核级石墨、两种控制棒和含硼屏蔽块。

use mw_reactor::fission::{rates, Cell, Core, Layout, Mode, ROD_LIFE_HALF_MS};

fn board(cells: &[(usize, usize, Cell)]) -> Layout {
    let mut l = Layout::default();
    for &(r, c, cell) in cells {
        l.cells[r][c] = cell;
    }
    l
}

fn one(extra: Cell) -> (u64, u64) {
    let l = board(&[(2, 2, Cell::Rod), (2, 1, extra)]);
    let r = rates(&l, &l.live_rods(), Mode::Full);
    (r.rod_power[2][2], r.rod_heat[2][2])
}

#[test]
fn each_material_moves_power_and_heat_its_own_way() {
    assert_eq!(one(Cell::Empty), (20, 12));
    assert_eq!(one(Cell::Moderator), (25, 12));
    assert_eq!(one(Cell::Graphite), (28, 14));
    assert_eq!(one(Cell::ControlBoron), (17, 6));
    assert_eq!(one(Cell::ControlHafnium), (17, 6));
    let zirc = board(&[(2, 2, Cell::ZircRod)]);
    let r = rates(&zirc, &zirc.live_rods(), Mode::Full);
    assert_eq!((r.rod_power[2][2], r.rod_heat[2][2]), (24, 12));
}

#[test]
fn boron_wears_out_with_the_rods_and_hafnium_does_not() {
    for (control, heat_after) in [(Cell::ControlBoron, 12), (Cell::ControlHafnium, 6)] {
        let mut core = Core::new(board(&[(2, 2, Cell::Rod), (2, 1, control)]));
        core.place(4, 4, Cell::Sink, false);
        let life = core.life_half_ms(2, 1).unwrap();
        assert_eq!(life == ROD_LIFE_HALF_MS, control == Cell::ControlBoron);
        let back = Core::decode(&core.encode()).unwrap();
        assert_eq!(back, core);
        // 换一根新燃料棒，看旧控制棒还管不管用。
        core.advance(ROD_LIFE_HALF_MS);
        core.place(2, 2, Cell::Rod, true);
        assert_eq!(core.current_rates().rod_heat[2][2], heat_after);
    }
}

#[test]
fn a_shield_holds_twice_what_plating_does() {
    let plated = board(&[(0, 0, Cell::Plating), (0, 1, Cell::Plating)]);
    let shielded = board(&[(0, 0, Cell::Shield)]);
    assert_eq!(plated.lines(), shielded.lines());
}
