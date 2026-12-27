//! 配合饲料多产、喂着出生的幼崽是良种，存档往返不丢。
use mw_mod_husbandry::host::*;
use mw_runtime::local::Interval;
use mw_runtime::Coord;

const TROUGH: PenPos = [0, 0, 0];

#[derive(Default)]
struct Herd {
    cows: u64,
    born: u64,
}
impl PastureHost for Herd {
    fn loaded(&self, _: PenPos) -> bool {
        true
    }
    fn seed(&self) -> u64 {
        1
    }
    fn cell(&self, _: PenPos) -> Option<Cell> {
        Some(Cell::Other)
    }
    fn strays(&self) -> Vec<Stray> {
        (0..self.cows)
            .map(|id| Stray {
                id,
                species: ANIMAL_DAIRY_KIND.into(),
                pos_mm: [500, 0, 500],
            })
            .collect()
    }
    fn spawn(&mut self, _: &str, _: [Coord; 3]) -> Option<u64> {
        self.born += 1;
        Some(100 + self.born)
    }
    fn drop_item(&mut self, _: PenPos, _: &str, _: u32) {}
    fn auto_collect(&self) -> bool {
        false
    }
}

fn run(host: &mut HusbandryHost, herd: &mut Herd, from: u64, to: u64) {
    host.step(to, &[], Interval { from, to }, herd);
}

fn milk(host: &HusbandryHost) -> u32 {
    host.produced(TROUGH).iter().map(|p| p.1).sum()
}

fn pen(cows: u64) -> (HusbandryHost, Herd) {
    let mut host = HusbandryHost::new();
    let mut herd = Herd { cows, born: 0 };
    host.use_idle(TROUGH, 0);
    run(&mut host, &mut herd, 0, 0);
    (host, herd)
}

#[test]
fn mixed_feed_yields_more_than_the_same_amount_of_fodder() {
    let (mut plain, mut a) = pen(1);
    plain.stock_feed(TROUGH, FEED_MIX_UNITS * 2);
    let (mut rich, mut b) = pen(1);
    rich.stock_mix(TROUGH);
    rich.stock_mix(TROUGH);
    run(&mut plain, &mut a, 0, 600_000);
    run(&mut rich, &mut b, 0, 600_000);
    assert!(milk(&plain) > 0);
    assert!(
        milk(&rich) > milk(&plain),
        "{} {}",
        milk(&rich),
        milk(&plain)
    );
}

#[test]
fn calves_born_on_mixed_feed_are_pedigree_and_stay_so_after_reload() {
    for (mixed, expected) in [(true, 1), (false, 0)] {
        let (mut host, mut herd) = pen(2);
        if mixed {
            host.feed_mixed(TROUGH, 0, &mut herd);
            host.feed_mixed(TROUGH, 0, &mut herd);
        } else {
            for _ in 0..FEED_MIX_UNITS * 2 {
                host.feed(TROUGH, 0, &mut herd);
            }
        }
        run(&mut host, &mut herd, 0, 9_000);
        assert_eq!(herd.born, 1);
        let mut back = HusbandryHost::new();
        back.load(Some(&host.save()), None).unwrap();
        let entry = back.pasture().pen(TROUGH).unwrap();
        assert_eq!(entry.pedigree(0), expected);
    }
}
