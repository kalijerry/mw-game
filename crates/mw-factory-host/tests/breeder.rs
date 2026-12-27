//! 从贮存场物料口投料，检查新旧两路并行、余热返件和推进步长。
mod grand_kit;
use grand_kit::{at, Site, POOL};
use mw_mod_structure::Facing;

fn plant() -> Site {
    let mut s = Site::open();
    s.build(
        "base:dry_store",
        "dry_store_controller_t6",
        POOL,
        Facing::North,
    );
    s.put(at([-4, 0, 0]), "port_item_in");
    s.put(at([4, 0, 0]), "port_item_out");
    s.put(at([-2, 0, 8]), "port_energy_t3");
    s.flush();
    s.wake(1);
    s
}

fn insert(s: &mut Site, key: &str, n: u32) {
    let id = s.item(key);
    assert_eq!(s.machine([-4, 0, 0], |m| m.input.insert(id, n)), n, "{key}");
}

fn stock(s: &mut Site, key: &str) -> u32 {
    let id = s.item(key);
    s.machine([4, 0, 0], |m| m.output.count(id))
}

fn output(s: &Site) -> u64 {
    let grid = s.state.industry.shop.factory.plant.grid();
    (0..grid.spec().sources.len())
        .map(|i| grid.free_output(i))
        .sum()
}

#[test]
fn two_batches_and_a_parallel_cell() {
    for dt in [100, 1000] {
        let mut s = plant();
        for (key, n) in [
            ("salt", 5),
            ("source_rod_t2", 2),
            ("accelerator_t1", 1),
            ("fission_rod_cooled", 9),
            ("decay_generator_t1", 1),
            ("decay_pellet", 1),
        ] {
            insert(&mut s, key, n);
        }
        s.run(dt, 1000);
        // 没装夹钳。普通陈化和电池仍发电。
        assert_eq!(output(&s), 26);
        insert(&mut s, "rod_tongs", 1);
        s.run(dt, 30000);
        assert_eq!(stock(&mut s, "source_rod_depleted"), 1);
        assert_eq!(stock(&mut s, "decay_pellet"), 2);
        s.run(dt, 30000);
        assert_eq!(stock(&mut s, "fission_rod_spent"), 1);
        insert(&mut s, "fuel_salt_processor_t4", 1);
        s.run(dt, 60000);
        assert_eq!(stock(&mut s, "source_rod_depleted"), 2);
        assert_eq!(stock(&mut s, "decay_pellet"), 4);
        assert_eq!(stock(&mut s, "fission_rod_spent"), 2);
        assert_eq!(stock(&mut s, "decay_pellet_spent"), 1);
        assert_eq!(output(&s), 2);
    }
}
