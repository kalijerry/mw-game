//! 从 `rescan_tests` 拆出：`state`、`play`、`rescanning_touched_nets_matches_rescanning_everything`。

use super::*;

pub(super) fn play(seed: u64, steps: usize, full: bool, mut see: impl FnMut(usize, &Site)) {
    let mut d = Dice(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15));
    let mut site = Site::new();
    site.quiet = seed % 4 < 2;
    // 一半种子从杂乱的方块开局，一半从规整的分叉管网开局，少受打扰。
    let messy = seed % 2 == 0;
    if messy {
        (0..160).for_each(|_| site.act(&mut d));
    } else {
        plant_trees(&mut site);
    }
    for step in 0..steps {
        let acts = if messy { 3 } else { 2 };
        (0..d.roll(acts)).for_each(|_| site.act(&mut d));
        site.flush(full);
        site.now += [16, 50, 100, 700][d.roll(4)];
        site.factory.tick_to(site.now).unwrap();
        see(step, &site);
    }
}

#[test]
fn rescanning_touched_nets_matches_rescanning_everything() {
    let mut built = [0; 3];
    for seed in 1..=60 {
        let mut full = Vec::new();
        play(seed, 120, true, |_, s| full.push(s.state()));
        play(seed, 120, false, |step, s| {
            assert_eq!(s.state(), full[step], "种子 {seed} 第 {step} 步");
            let counts = [
                s.pipes.run_count(),
                s.pipes.tree_count(),
                s.fluids.run_count(),
            ];
            for (sum, n) in built.iter_mut().zip(counts) {
                *sum += n;
            }
        });
    }
    // 三种管线都真的跑过，对照才有意义。
    assert!(built.iter().all(|&n| n > 500), "{built:?}");
}

impl Site {
    pub(super) fn state(&self) -> String {
        let name = |i: u32| Some(format!("n{i}"));
        let p = &self.pipes;
        let chests: Vec<_> = self
            .chests
            .cached_chests()
            .iter()
            .map(|(at, c)| (*at, c.read().unwrap().slots().to_vec()))
            .collect();
        let tanks: Vec<_> = self
            .chests
            .tanks_ref()
            .all()
            .iter()
            .map(|(at, t)| (*at, t.read().unwrap().contents()))
            .collect();
        let machines: Vec<_> = self
            .factory
            .machines
            .positions()
            .into_iter()
            .map(|at| {
                let id = self.factory.machines.machine_at(at).unwrap();
                let m = self.factory.plant.machine(id);
                let stock: Vec<_> = m.input.stock().chain(m.output.stock()).collect();
                (at, stock, m.fluids())
            })
            .collect();
        let places = p.cargo_places(self.now);
        format!(
            "places {places:?} runs {} trees {} fluids {}\nitems {:?}\ntrees {:?}\nnodes {:?}\nflights {:?}\nroutes {:?}\n\
             drives {:?}\nfluid {:?}\nchests {chests:?}\ntanks {tanks:?}\nmachines {machines:?}\ndrops {:?}",
            p.run_count(),
            p.tree_count(),
            self.fluids.run_count(),
            p.save_transit(name).unwrap(),
            p.save_trees(name).unwrap(),
            p.save_nodes(),
            p.save_flights(name),
            p.save_routes(name),
            p.save_drives(),
            self.fluids.save_transit(name).unwrap(),
            self.dropped,
        )
    }
}
