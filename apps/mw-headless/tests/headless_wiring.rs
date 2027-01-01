//! 无窗口运行器公开 API 的纯 CPU 接线与分页执行器集成测试。

use mw_headless::{wire_circuit, Pages, SerialPages};
use mw_mod_machine::{AllocStrategy, MachineModule, MachineSnapshot, RecipeSpec, MACHINE_ID as M};
use mw_mod_power::{BlockPowerModule, PowerReading, BLOCK_POWER_ID as P};
use mw_power::PageExecutor;
use mw_runtime::{ModuleSet, RawCmd, World, WorldConfig};
use mw_world::{BlockPos, Coord};
use rayon::ThreadPoolBuilder;

const RECIPE_DURATION_MS: u64 = 1_000;
const RECIPE_POWER_MW: u64 = 20;
const PAGE_SIZE: usize = 512;

fn make_machine_module() -> MachineModule {
    MachineModule::new(
        AllocStrategy::Flow,
        vec![RecipeSpec {
            id: 1,
            name: "base:stamp_copper_plate".into(),
            min_tier: 1,
            inputs: vec![(1, 2)],
            outputs: vec![(2, 1)],
            duration_ms: RECIPE_DURATION_MS,
            power: RECIPE_POWER_MW,
        }],
    )
    .wired()
}

fn build_wired_world(threads: usize) -> World {
    let mut set = ModuleSet::new();
    set.add(make_machine_module()).add(BlockPowerModule);
    wire_circuit(&mut set);
    set.build(WorldConfig {
        threads,
        seed: 7,
        ..Default::default()
    })
    .unwrap()
}

fn submit_text(w: &mut World, op: u64, target: &str, text: &str) {
    let cmd = RawCmd {
        player: 1,
        op,
        expected_revision: w.revision(target).unwrap(),
        target: target.into(),
        payload: text.as_bytes().to_vec(),
    };
    w.submit(cmd).unwrap();
}

fn setup_basic_line(threads: usize) -> (World, BlockPos, BlockPos, BlockPos) {
    let mut w = build_wired_world(threads);
    let gen_pos = BlockPos::new(Coord::from(0_i64), Coord::from(0_i64), Coord::from(0_i64));
    let cable_pos = BlockPos::new(Coord::from(1_i64), Coord::from(0_i64), Coord::from(0_i64));
    let mach_pos = BlockPos::new(Coord::from(2_i64), Coord::from(0_i64), Coord::from(0_i64));
    submit_text(
        &mut w,
        1,
        P,
        &format!(
            "place {} {} {} base:generator",
            gen_pos.x, gen_pos.y, gen_pos.z
        ),
    );
    submit_text(
        &mut w,
        2,
        P,
        &format!("fuel {} {} {} base:coal 1", gen_pos.x, gen_pos.y, gen_pos.z),
    );
    submit_text(
        &mut w,
        3,
        P,
        &format!(
            "place {} {} {} base:cable",
            cable_pos.x, cable_pos.y, cable_pos.z
        ),
    );
    submit_text(
        &mut w,
        4,
        M,
        &format!(
            "place_machine {} {} {} 1 1 64",
            mach_pos.x, mach_pos.y, mach_pos.z
        ),
    );
    submit_text(
        &mut w,
        5,
        M,
        &format!("insert {} {} {} 1 4", mach_pos.x, mach_pos.y, mach_pos.z),
    );
    submit_text(
        &mut w,
        6,
        M,
        &format!("order {} {} {} 1 2", mach_pos.x, mach_pos.y, mach_pos.z),
    );
    (w, gen_pos, cable_pos, mach_pos)
}

#[test]
fn pages_and_serial_pages_match_across_page_sizes_and_executors() {
    for &page_size in &[1usize, 7, PAGE_SIZE] {
        for &len in &[0usize, 1, 6, 7, 8, 511, 512, 513, 1_200] {
            let mut serial_buf = vec![usize::MAX; len];
            SerialPages.for_each(&mut serial_buf, page_size, |start, page| {
                assert_eq!(start % page_size, 0);
                assert_eq!(page.len(), (len - start).min(page_size));
                let local = SerialPages.generate(page.len(), page_size, |i| start + i);
                page.copy_from_slice(&local);
            });
            assert!(serial_buf.iter().copied().eq(0..len));
            let serial_join = SerialPages.join(|| len * 2, || len + 13);

            for threads in [1usize, 2, 4] {
                let pool = ThreadPoolBuilder::new()
                    .num_threads(threads)
                    .build()
                    .unwrap();
                pool.install(|| {
                    let mut par_buf = vec![usize::MAX; len];
                    Pages.for_each(&mut par_buf, page_size, |start, page| {
                        assert_eq!(start % page_size, 0);
                        assert_eq!(page.len(), (len - start).min(page_size));
                        let local = Pages.generate(page.len(), page_size, |i| start + i);
                        page.copy_from_slice(&local);
                    });
                    assert_eq!(par_buf, serial_buf);
                    assert_eq!(Pages.join(|| len * 2, || len + 13), serial_join);
                });
            }
        }
    }
}

#[test]
fn wire_circuit_joins_generator_and_machine_with_exact_consumption() {
    let (mut w, gen_pos, _, _) = setup_basic_line(1);
    let initial_fuel = w.snapshot::<PowerReading>().unwrap().1.energy[&gen_pos];
    w.advance(RECIPE_DURATION_MS).unwrap();
    let m = &w.snapshot::<MachineSnapshot>().unwrap().1.machines[0];
    let remaining_fuel = w.snapshot::<PowerReading>().unwrap().1.energy[&gen_pos];
    let expected_energy = RECIPE_DURATION_MS * RECIPE_POWER_MW;
    assert_eq!(m.energy_used, expected_energy);
    assert_eq!(initial_fuel - remaining_fuel, expected_energy);
    assert_eq!(m.output_total, 1);
}

#[test]
fn wire_circuit_is_invariant_across_threads_and_step_schedules() {
    let run = |threads: usize, steps: &[u64]| {
        let (mut w, _, _, _) = setup_basic_line(threads);
        for &ms in steps {
            w.advance(ms).unwrap();
        }
        assert_eq!(w.now_ms(), RECIPE_DURATION_MS);
        let (_, m) = w.snapshot::<MachineSnapshot>().unwrap();
        let (_, p) = w.snapshot::<PowerReading>().unwrap();
        (w.digest(), m.clone(), p.clone())
    };
    let baseline = run(1, &[RECIPE_DURATION_MS]);
    for threads in [1usize, 2, 4] {
        assert_eq!(run(threads, &[250, 250, 500]), baseline);
        assert_eq!(run(threads, &[13, 37, 250, 100, 600]), baseline);
    }
}

#[test]
fn wire_circuit_idempotent_at_unchanged_clock_and_halts_when_cable_removed() {
    let (mut w, gen_pos, cable_pos, _) = setup_basic_line(2);
    let initial_fuel = w.snapshot::<PowerReading>().unwrap().1.energy[&gen_pos];
    w.advance(120).unwrap();
    let digest_before = w.digest();
    let m_before = w.snapshot::<MachineSnapshot>().unwrap().1.machines[0].clone();
    let fuel_before = w.snapshot::<PowerReading>().unwrap().1.energy[&gen_pos];

    w.advance(0).unwrap();
    assert_eq!(w.digest(), digest_before);
    assert_eq!(
        w.snapshot::<MachineSnapshot>().unwrap().1.machines[0],
        m_before
    );
    assert_eq!(
        w.snapshot::<PowerReading>().unwrap().1.energy[&gen_pos],
        fuel_before
    );

    submit_text(
        &mut w,
        7,
        P,
        &format!("remove {} {} {}", cable_pos.x, cable_pos.y, cable_pos.z),
    );
    let fuel_at_cut = w.snapshot::<PowerReading>().unwrap().1.energy[&gen_pos];
    w.advance(300).unwrap();
    let m_after = &w.snapshot::<MachineSnapshot>().unwrap().1.machines[0];
    let fuel_after = w.snapshot::<PowerReading>().unwrap().1.energy[&gen_pos];
    assert_eq!(m_after.progress_ms, Some(120));
    assert_eq!(m_after.energy_used, 120 * RECIPE_POWER_MW);
    assert_eq!(fuel_at_cut, initial_fuel - 120 * RECIPE_POWER_MW);
    assert_eq!(fuel_after, fuel_at_cut);
}

#[test]
fn wire_circuit_paged_path_matches_serial_and_threaded_worlds() {
    let run = |threads: usize| {
        let mut w = build_wired_world(threads);
        let gen_pos = BlockPos::new(Coord::from(0_i64), Coord::from(0_i64), Coord::from(0_i64));
        submit_text(
            &mut w,
            1,
            P,
            &format!(
                "place {} {} {} base:generator",
                gen_pos.x, gen_pos.y, gen_pos.z
            ),
        );
        submit_text(
            &mut w,
            2,
            P,
            &format!("fuel {} {} {} base:coal 1", gen_pos.x, gen_pos.y, gen_pos.z),
        );
        submit_text(&mut w, 3, P, "place 1 0 0 base:cable");
        let mut op = 4_u64;
        for i in 2..=(PAGE_SIZE as i64 + 1) {
            let x = Coord::from(i);
            submit_text(&mut w, op, M, &format!("place_machine {x} 0 0 1 1 64"));
            op += 1;
        }
        submit_text(&mut w, op, M, "insert 2 0 0 1 2");
        submit_text(&mut w, op + 1, M, "order 2 0 0 1 1");
        w.advance(100).unwrap();
        let machines = &w.snapshot::<MachineSnapshot>().unwrap().1.machines;
        assert_eq!(machines.len(), PAGE_SIZE);
        let total_energy: u64 = machines.iter().map(|m| m.energy_used).sum();
        let fuel_left = w.snapshot::<PowerReading>().unwrap().1.energy[&gen_pos];
        (w.digest(), total_energy, fuel_left)
    };
    let serial = run(1);
    let threaded = run(2);
    assert_eq!(threaded, serial);
    assert_eq!(serial.1, 100 * RECIPE_POWER_MW);
}
