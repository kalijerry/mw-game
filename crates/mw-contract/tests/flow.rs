use mw_contract::{Board, Book, Depot, OfficeState, Pos, Sample, Stock, BATCH_MS, SAMPLE_MS};
use std::collections::BTreeMap;

const BOOK: &str = r#"{"contracts":[
 {"id":"small","kind":"small","phases":[{"lots":[{"id":"a","specs":[{"id":"x","items":{"rod":4}}]}],"reward":{"ore":8}}]},
 {"id":"large","kind":"large","requires":["small"],"phases":[{"lots":[
   {"id":"a","specs":[{"id":"heavy","items":{"plate":64}},{"id":"light","items":{"alloy":32}}]},
   {"id":"b","specs":[{"id":"x","items":{"gear":16}}],"swap":{"ingot":96}}],"reward":{"crane":1}}]},
 {"id":"bridge","kind":"project","requires":["small"],"site":{"distance":32,"water":true,"crate_item":"crate"},
  "phases":[{"lots":[{"id":"a","specs":[{"id":"x","items":{"rod":2}}]}],"crates":2,
     "build":[{"from":[0,0,1],"to":[0,0,3],"block":"base:concrete"}],"reward":{"ore":1}},
    {"lots":[{"id":"a","specs":[{"id":"x","items":{"rod":2}}]}],"crates":1,
     "build":[{"from":[0,1,1],"to":[0,1,1],"block":"base:concrete"}],"reward":{"ore":2}}]}
]}"#;

#[derive(Default)]
struct Io {
    input: BTreeMap<Pos, Stock>,
    output: BTreeMap<Pos, Stock>,
}

impl Depot for Io {
    fn peek(&mut self, desk: Pos) -> Stock {
        self.input.get(&desk).cloned().unwrap_or_default()
    }
    fn take(&mut self, desk: Pos, item: &str, n: u64) -> u64 {
        let have = self.input.entry(desk).or_default();
        let Some(slot) = have.get_mut(item) else {
            return 0;
        };
        let got = n.min(*slot);
        *slot -= got;
        if *slot == 0 {
            have.remove(item);
        }
        got
    }
    fn give(&mut self, desk: Pos, item: &str, n: u64) -> u64 {
        *self
            .output
            .entry(desk)
            .or_default()
            .entry(item.into())
            .or_default() += n;
        n
    }
}

impl Io {
    fn put(&mut self, at: Pos, item: &str, n: u64) {
        *self
            .input
            .entry(at)
            .or_default()
            .entry(item.into())
            .or_default() += n;
    }
    fn got(&self, at: Pos, item: &str) -> u64 {
        let out = self.output.get(&at);
        out.and_then(|s| s.get(item)).copied().unwrap_or(0)
    }
}

const DESK: Pos = [0, 0, 0];
const SITE: Pos = [40, 0, 0];

fn setup() -> (Book, Board, Io) {
    let book = Book::parse(&[BOOK]).unwrap();
    let mut board = Board::default();
    board.open_office(DESK);
    board.set_power(DESK, true);
    board.set_benches(DESK, 1);
    (book, board, Io::default())
}

fn finish_small(book: &Book, board: &mut Board, io: &mut Io) {
    assert!(board.take(book, DESK, "small"));
    io.put(DESK, "rod", 4);
    board.advance(book, BATCH_MS + 100, io);
    assert_eq!(board.done("small"), 1);
}

#[test]
fn small_order_pays_and_can_be_taken_again_and_unlocks_large() {
    let (book, mut board, mut io) = setup();
    assert!(!board.take(&book, DESK, "large"), "区域权限还没有");
    finish_small(&book, &mut board, &mut io);
    assert_eq!(io.got(DESK, "ore"), 8);
    finish_small_again(&book, &mut board, &mut io);
    assert!(board.take(&book, DESK, "large"));
}

fn finish_small_again(book: &Book, board: &mut Board, io: &mut Io) {
    assert!(board.take(book, DESK, "small"));
    io.put(DESK, "rod", 4);
    board.advance(book, BATCH_MS + 100, io);
    assert_eq!(board.done("small"), 2);
}

/// 从收下 64 件板、16 件齿轮到办结要多久。
fn time_large(sample: &[&str]) -> u64 {
    let (book, mut board, mut io) = setup();
    finish_small(&book, &mut board, &mut io);
    assert!(board.take(&book, DESK, "large"));
    for lot in sample {
        assert!(board.sample(&book, DESK, lot));
    }
    io.put(DESK, "plate", 64);
    io.put(DESK, "gear", 16);
    let mut ms = 0;
    while board.done("large") == 0 {
        board.advance(&book, 1_000, &mut io);
        ms += 1_000;
        assert!(ms < 1_000_000);
    }
    assert_eq!(io.got(DESK, "crane"), 1);
    ms
}

#[test]
fn sampling_beats_batch_checks_on_big_lots_and_more_benches_help() {
    // 大分项送样划算，小分项直接抽检划算。
    let (none, big, both) = (time_large(&[]), time_large(&["a"]), time_large(&["a", "b"]));
    assert!(big < none && big < both, "{none} {big} {both}");
    assert_eq!(none, 5 * BATCH_MS);
    assert_eq!(big, SAMPLE_MS + BATCH_MS);
}

#[test]
fn spec_change_and_cancel_return_every_item_and_strays_go_back() {
    let (book, mut board, mut io) = setup();
    finish_small(&book, &mut board, &mut io);
    assert!(board.take(&book, DESK, "large"));
    io.put(DESK, "plate", 100);
    io.put(DESK, "junk", 3);
    board.advance(&book, 30_000, &mut io);
    assert_eq!(io.got(DESK, "junk"), 3);
    assert_eq!(io.input[&DESK]["plate"], 36);
    assert!(board.cycle_spec(&book, DESK, "a"));
    board.advance(&book, 100, &mut io);
    assert_eq!(io.got(DESK, "plate"), 64 + 36);
    io.put(DESK, "alloy", 10);
    io.put(DESK, "gear", 5);
    board.advance(&book, 30_000, &mut io);
    assert!(board.cancel(DESK));
    board.advance(&book, 100, &mut io);
    assert_eq!((io.got(DESK, "alloy"), io.got(DESK, "gear")), (10, 5));
}

#[test]
fn only_one_lot_per_contract_can_be_bought_elsewhere() {
    let (book, mut board, mut io) = setup();
    finish_small(&book, &mut board, &mut io);
    assert!(board.take(&book, DESK, "large"));
    assert!(!board.swap(&book, DESK, "a"), "没有换购单");
    assert!(board.swap(&book, DESK, "b"));
    assert!(!board.swap(&book, DESK, "b"));
    let view = board.office_view(&book, DESK).unwrap();
    assert_eq!(view.lots[1].sample, Sample::Swapped);
    assert_eq!(view.lots[1].items[0].0, "ingot");
}

#[test]
fn project_ships_crates_to_a_far_wet_site_and_grows_each_phase() {
    let (book, mut board, mut io) = setup();
    finish_small(&book, &mut board, &mut io);
    assert!(board.take(&book, DESK, "bridge"));
    io.put(DESK, "rod", 2);
    board.advance(&book, BATCH_MS + 100, &mut io);
    assert_eq!(io.got(DESK, "crate"), 2);
    let view = board.office_view(&book, DESK).unwrap();
    assert_eq!(view.state, OfficeState::Shipping);
    assert!(!board.cancel(DESK), "箱子已经发出去了");

    let near = [8, 0, 0];
    let dry = [0, 0, 40];
    for (at, water) in [(near, true), (dry, false), (SITE, true)] {
        board.open_site(at, 1, water);
        board.set_power(at, true);
        io.put(at, "crate", 1);
    }
    board.advance(&book, 100, &mut io);
    assert_eq!(io.input[&near]["crate"], 1);
    assert_eq!(io.input[&dry]["crate"], 1);
    assert!(board.builds().is_empty());
    io.put(SITE, "crate", 1);
    board.advance(&book, 100, &mut io);
    // 朝东的台子，背后是西。
    let cells: Vec<Pos> = board.builds().iter().map(|b| b.0).collect();
    assert_eq!(cells, [[39, 0, 0], [38, 0, 0], [37, 0, 0]]);
    assert_eq!(io.got(SITE, "ore"), 1);
    board.built(&cells);
    assert!(board.builds().is_empty());

    io.put(DESK, "rod", 2);
    board.advance(&book, BATCH_MS + 100, &mut io);
    io.put(SITE, "crate", 1);
    board.advance(&book, 100, &mut io);
    assert_eq!(board.done("bridge"), 1);
    assert!(!board.take(&book, DESK, "bridge"), "项目只建一次");
}

#[test]
fn breaking_the_office_drops_goods_and_keeps_finished_phases() {
    let (book, mut board, mut io) = setup();
    finish_small(&book, &mut board, &mut io);
    assert!(board.take(&book, DESK, "large"));
    io.put(DESK, "plate", 20);
    board.advance(&book, 100, &mut io);
    assert_eq!(board.close_office(DESK)["plate"], 20);
    board.open_office(DESK);
    assert!(board.take(&book, DESK, "large"), "能接手办到一半的");
}

#[test]
fn results_do_not_depend_on_step_size() {
    let run = |step: u64| {
        let (book, mut board, mut io) = setup();
        finish_small(&book, &mut board, &mut io);
        board.take(&book, DESK, "large");
        io.put(DESK, "plate", 64);
        board.advance(&book, 1, &mut io);
        for _ in 0..(30_000 / step) {
            board.advance(&book, step, &mut io);
        }
        board.office_view(&book, DESK)
    };
    assert_eq!(run(50), run(1_000));
    assert_eq!(run(30), run(10_000));
}

#[test]
fn an_era_project_is_built_in_phases_and_cannot_be_traded_away() {
    let era = |kind: &str, swap: &str| {
        let site = match kind {
            "project" => r#""site":{"distance":32,"crate_item":"crate"},"#,
            _ => "",
        };
        let crates = u8::from(kind == "project");
        let book = format!(
            r#"{{"contracts":[{{"id":"e","kind":"{kind}","era":true,{site}"phases":[{{"lots":[{{"id":"a","specs":[{{"id":"x","items":{{"rod":2}}}}]{swap}}}],"crates":{crates},"reward":{{"plan":1}}}}]}}]}}"#
        );
        Book::parse(&[&book]).map(|_| ())
    };
    assert_eq!(era("project", ""), Ok(()));
    assert!(era("large", "").is_err());
    assert!(era("project", r#","swap":{"ingot":4}"#).is_err());
}
