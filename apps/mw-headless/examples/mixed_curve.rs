//! 混合工厂的逐刻样本，供前后对比使用。场景与 `mixed_factory` 相同，单线程推进整刻。
//! 平时经 `tools/compare_bench.py` 运行，见 docs/guides/scale-bench.md。
#![deny(unsafe_code)]

mod scale_curve {
    pub(super) mod alloc;
    pub(super) mod tick;
}
#[allow(dead_code)]
mod mixed_site {
    pub(super) mod kinds;
    pub(super) mod run;
    pub(super) mod site;
}
use mixed_site::{run, site::Site};
use scale_curve::tick::{case_json, report_json, tier, Plan};
use std::cell::RefCell;

#[global_allocator]
static GLOBAL: scale_curve::alloc::CountingAlloc = scale_curve::alloc::CountingAlloc;

/// 场景名与是否放电池：储能会改变电网走哪条求解路径，两种都测。
const CASES: [(&str, bool); 2] = [("mixed_factory", true), ("mixed_factory_no_storage", false)];
const SIZES: [usize; 2] = [1_000, 10_000];

fn main() {
    let (mut warmup, mut ticks, mut max_n) = (40_usize, 400_usize, usize::MAX);
    let (mut time_only, mut only, mut out) = (false, None::<String>, None);
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut number = || args.next().unwrap().parse::<usize>().unwrap();
        match arg.as_str() {
            "--warmup" => warmup = number(),
            "--ticks" => ticks = number(),
            "--max-n" => max_n = number(),
            "--time-only" => time_only = true,
            "--full" => {} // 不追加档位，只为与其他示例的参数一致。
            "--only" => only = args.next(),
            "--out" => out = args.next(),
            "--list" => {
                for (name, _) in CASES {
                    println!("{name} machines {SIZES:?} full+[]");
                }
                return;
            }
            _ => panic!("unknown option {arg}"),
        }
    }
    let plan = Plan {
        warmup,
        ticks,
        time_only,
    };
    let picked = |name: &str| {
        only.as_ref()
            .is_none_or(|o| o.split(',').any(|x| x == name))
    };
    let cases: Vec<String> = CASES
        .iter()
        .filter(|(name, _)| picked(name))
        .map(|&(name, storage)| {
            let tiers: Vec<_> = SIZES
                .into_iter()
                .filter(|&n| n <= max_n)
                .map(|n| {
                    let build = |n| RefCell::new(Site::build(n, storage).unwrap());
                    let step =
                        |s: &mut RefCell<Site>| run::step(s.get_mut(), None, &mut [0; 7]).unwrap();
                    tier(n, plan, build, step, |s| {
                        run::digest(&mut s.borrow_mut()).unwrap()
                    })
                })
                .collect();
            case_json(name, "machines", "", &tiers)
        })
        .collect();
    let json = report_json(&cases);
    match out {
        Some(path) => std::fs::write(path, json).unwrap(),
        None => println!("{json}"),
    }
}
