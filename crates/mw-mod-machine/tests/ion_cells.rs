//! 稀有气体灌成离子燃料罐。

mod bench;

use bench::stock::{run, Stock};

#[test]
fn rare_gases_fill_ion_cells() {
    let mut s = Stock::default();
    for (gas, amount, cell) in [
        ("krypton", 200, "ion_cell_krypton"),
        ("xenon", 100, "ion_cell_xenon"),
    ] {
        s.add(gas, amount);
        s.add("fuel_cell", 1);
        let inputs = [(gas, amount as u32), ("fuel_cell", 1)];
        run(&mut s, "base:chem_controller_t3", 3, &inputs, cell, 1);
        assert_eq!(s.has(cell), 1);
    }
}
