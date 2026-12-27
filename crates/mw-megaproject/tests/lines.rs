//! 从合同办结到建成用途：产出、停机、货运、乘车和分步一致。

use std::collections::BTreeMap;

use mw_contract::{Board, Book, Depot, Pos, Stock};
use mw_megaproject::{Lines, Services};

const OFFICE: Pos = [0, 64, 0];
const SITE: Pos = [600, 64, 0];

#[derive(Default)]
struct Yard {
    input: BTreeMap<Pos, Stock>,
    output: BTreeMap<Pos, Stock>,
    full: bool,
}

impl Depot for Yard {
    fn peek(&mut self, desk: Pos) -> Stock {
        self.input.get(&desk).cloned().unwrap_or_default()
    }

    fn take(&mut self, desk: Pos, item: &str, n: u64) -> u64 {
        let held = self.input.entry(desk).or_default();
        let have = held.get(item).copied().unwrap_or(0);
        let got = have.min(n);
        held.insert(item.to_owned(), have - got);
        held.retain(|_, n| *n > 0);
        got
    }

    fn give(&mut self, desk: Pos, item: &str, n: u64) -> u64 {
        if self.full {
            return 0;
        }
        *self
            .output
            .entry(desk)
            .or_default()
            .entry(item.to_owned())
            .or_default() += n;
        n
    }
}

/// 一期一箱的小项目，做法二选一，办完后返回账本。
fn built(yard: &mut Yard, spec: &str) -> Board {
    let book = Book::parse(&[r#"{"contracts":[{"id":"line","kind":"project",
        "site":{"distance":512,"crate_item":"crate"},"phases":[{"crates":1,"reward":{},
        "lots":[{"id":"top","specs":[{"id":"oil","items":{"a":1}},{"id":"wind","items":{"b":1}}]}]}]}]}"#])
    .unwrap();
    let mut board = Board::default();
    board.open_office(OFFICE);
    board.open_site(SITE, 0, false);
    board.set_benches(OFFICE, 1);
    board.set_power(OFFICE, true);
    board.set_power(SITE, true);
    assert!(board.take(&book, OFFICE, "line"));
    if spec == "wind" {
        assert!(board.cycle_spec(&book, OFFICE, "top"));
    }
    let item = if spec == "wind" { "b" } else { "a" };
    yard.input
        .entry(OFFICE)
        .or_default()
        .insert(item.to_owned(), 1);
    board.advance(&book, 60_000, yard);
    yard.input
        .entry(SITE)
        .or_default()
        .insert("crate".to_owned(), 1);
    board.advance(&book, 1_000, yard);
    assert_eq!(board.done("line"), 1);
    yard.output.clear();
    board
}

fn services() -> Services {
    Services::parse(
        r#"{"services":[{"project":"line","every_ms":1000,"lot":"top",
        "give":{"oil":{"crude":4},"wind":{"cell":1}},"freight":8,"ride":true}]}"#,
    )
    .unwrap()
}

#[test]
fn the_chosen_build_decides_what_comes_out_and_step_size_does_not_matter() {
    for (spec, item, n) in [("oil", "crude", 40), ("wind", "cell", 10)] {
        for step in [50, 1000, 10_000] {
            let mut yard = Yard::default();
            let board = built(&mut yard, spec);
            let mut lines = Lines::default();
            for _ in 0..10_000 / step {
                lines.advance(&services(), &board, step, &mut yard);
            }
            assert_eq!(yard.output[&SITE].get(item), Some(&n), "{spec} {step}");
        }
    }
}

#[test]
fn a_full_outlet_stops_after_one_batch_and_freight_is_never_lost() {
    let mut yard = Yard::default();
    let board = built(&mut yard, "oil");
    let mut lines = Lines::default();
    yard.full = true;
    yard.input
        .entry(SITE)
        .or_default()
        .insert("ore".to_owned(), 20);
    lines.advance(&services(), &board, 5_000, &mut yard);
    yard.full = false;
    yard.input.entry(SITE).or_default().clear();
    lines.advance(&services(), &board, 1_000, &mut yard);
    assert_eq!(yard.output[&SITE]["crude"], 4);
    let riding = yard.output[&OFFICE]["ore"];
    assert!(riding > 0 && riding <= 20);
}

#[test]
fn riding_goes_between_the_two_powered_ends_only() {
    let mut yard = Yard::default();
    let mut board = built(&mut yard, "oil");
    let ride = |b: &Board, at| Lines::ride(&services(), b, at).map(|r| r.1);
    assert_eq!(ride(&board, OFFICE), Some(SITE));
    assert_eq!(ride(&board, SITE), Some(OFFICE));
    assert_eq!(ride(&board, [1, 1, 1]), None);
    board.set_power(SITE, false);
    assert_eq!(ride(&board, SITE), None);
}
