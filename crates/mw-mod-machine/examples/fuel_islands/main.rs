//! 万台同节点独立供电。每对发电机和机器共用一个电缆节点，各节点间没有导线。
//! cargo run --release --locked -p mw-mod-machine --example fuel_islands -- \
//!     --threads 1,2,4,8 --hz 60 --supply fuel --stages
//! 预热 1 秒，计时 10 秒。补燃料、核账不计入推进。命中数包含预热阶段。
//! --dry 让第一台发电机始终缺油，测量其余机器正常工作时的回退成本。
//! --full 每帧另写出全表，--mixed 交替使用两种功率，检验授权顺序。首帧另列。
use mw_machine::{register_machine_blocks, Inventory, Machine, Mode, Recipe};
use mw_mod_machine::Workshop;
use mw_power::{Grid, GridSpec, Port, Source, SourceKind};
use mw_runtime::SimPool;
use mw_world::Registry;
use std::time::Instant;
mod audit_ops;
use audit_ops::run;

const COUNT: usize = 10_000;
const STOCK: u32 = 256;
const TANK: u64 = 38_400;
const PERIODS: [u64; 5] = [180, 240, 360, 460, 580];

fn watts(i: usize, mixed: bool) -> u64 {
    10 + u64::from(mixed && i % 2 == 1)
}

fn port(node: usize, seq: u32) -> Port {
    Port {
        node,
        tier: 1,
        width: 1,
        seq,
    }
}

#[derive(Clone, Copy)]
struct Case {
    kind: SourceKind,
    mixed: bool,
    dry: bool,
}

fn build(Case { kind, mixed, dry }: Case) -> Workshop {
    let mut blocks = Registry::new();
    register_machine_blocks(&mut blocks).unwrap();
    let mut shop = Workshop::new(&blocks).unwrap();
    let plant = &mut shop.factory.plant;
    let sources = (0..COUNT)
        .map(|i| Source {
            port: port(i, i as u32),
            kind,
            priority: 3,
            max_output: 30,
        })
        .collect();
    let mut grid = Grid::new(GridSpec {
        nodes: COUNT,
        sources,
        ..Default::default()
    });
    for i in 0..COUNT {
        match kind {
            SourceKind::Fuel => grid.add_fuel(i, if dry && i == 0 { 0 } else { TANK }),
            SourceKind::Free => grid.set_free_output(i, 30),
        }
    }
    *plant.grid_mut() = grid;
    for i in 0..COUNT {
        let mut machine = Machine::new(
            1,
            1,
            // 设备和发电机各自按放置顺序编号，故意让两侧序号相同。
            port(i, i as u32),
            Inventory::new(1024),
            Inventory::new(1024),
        );
        machine.input.insert(1, STOCK);
        let mode = i % PERIODS.len();
        let recipe = Recipe {
            id: 1 + mode as u32,
            inputs: vec![(1, 1)],
            outputs: vec![(2, 1)],
            min_tier: 0,
            fluids: Default::default(),
            modes: vec![Mode {
                duration_ms: PERIODS[mode],
                power: watts(i, mixed),
            }],
        };
        machine.set_order(recipe, STOCK.into(), 0).unwrap();
        plant.add_machine(machine);
    }
    shop
}

fn mix(hash: &mut u64, value: u64) {
    *hash = (*hash ^ value).wrapping_mul(0x100000001b3);
}

fn main() {
    let mut threads = vec![1, 2, 4, 8];
    let mut hz = 60;
    let mut kind = SourceKind::Fuel;
    let mut stages = false;
    let mut full = false;
    let mut mixed = false;
    let mut dry = false;
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--threads" => {
                threads = args
                    .next()
                    .expect("缺少线程数")
                    .split(',')
                    .map(|n| n.parse::<usize>().expect("请用逗号分隔线程数"))
                    .collect();
                assert!(threads.iter().all(|&n| n > 0));
            }
            "--hz" => {
                hz = args.next().expect("缺少更新频率").parse().unwrap();
                assert!(matches!(hz, 20 | 60 | 120));
            }
            "--supply" => {
                kind = match args.next().as_deref() {
                    Some("free") => SourceKind::Free,
                    Some("fuel") => SourceKind::Fuel,
                    _ => panic!("--supply 只接受 fuel 或 free"),
                };
            }
            "--stages" => stages = true,
            "--full" => full = true,
            "--mixed" => mixed = true,
            "--dry" => dry = true,
            _ => panic!("未知选项 {flag}"),
        }
    }
    assert!(!dry || kind == SourceKind::Fuel, "--dry 只适用于燃料电源");
    println!("supply,threads,hz,warmup,frames,hits,avg_ns,p99_ns,max_ns,hash,cold_ns,full,mixed,orders_ns,solve_ns,event_limits_ns,advance_ns");
    let case = Case { kind, mixed, dry };
    let mut reference = None;
    for n in threads {
        let hash = run(case, n, hz, stages, full);
        assert_eq!(hash, *reference.get_or_insert(hash));
    }
}
