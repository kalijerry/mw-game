use mw_contract::{
    Board, Book, Depot, OfficeState, Pos, Sample, SiteState, Stock, BATCH_MS, MAX_BENCHES,
    SAMPLE_MS, TICK_MS,
};
use std::collections::BTreeMap;

const MULTI_FILE_A: &str = r#"{"contracts":[
 {"id":"starter","kind":"small","phases":[
   {"lots":[{"id":"l1","specs":[{"id":"s1","items":{"rod":2}}]}],"reward":{"ore":4}}]}
]}"#;

const MULTI_FILE_B: &str = r#"{"contracts":[
 {"id":"oversize_proj","kind":"project","requires":["starter"],
  "site":{"distance":100,"water":false,"altitude":80,"oversize":true,"crate_item":"big_crate"},
  "phases":[
    {"lots":[
      {"id":"frame","specs":[
        {"id":"steel","items":{"plate":10}},
        {"id":"alloy","items":{"bar":6}}
      ]},
      {"id":"trim","specs":[{"id":"std","items":{"bolt":4}}],"swap":{"ingot":8}}
    ],"crates":3,"build":[{"from":[1,0,2],"to":[2,0,2],"block":"base:girder"}],"reward":{"coin":5}},
    {"lots":[{"id":"cap","specs":[{"id":"top","items":{"lid":2}}]}],
     "crates":2,"build":[{"from":[0,1,1],"to":[0,1,1],"block":"base:cap"}],"reward":{"coin":10}}
  ]}
]}"#;

#[derive(Default)]
struct MemoryDepot {
    input: BTreeMap<Pos, Stock>,
    output: BTreeMap<Pos, Stock>,
    give_cap: Option<u64>,
}

impl MemoryDepot {
    fn put(&mut self, at: Pos, item: &str, n: u64) {
        let slot = self.input.entry(at).or_default().entry(item.into());
        *slot.or_default() += n;
    }

    fn got(&self, at: Pos, item: &str) -> u64 {
        let out = self.output.get(&at);
        out.and_then(|s| s.get(item)).copied().unwrap_or(0)
    }

    fn left(&self, at: Pos, item: &str) -> u64 {
        let inp = self.input.get(&at);
        inp.and_then(|s| s.get(item)).copied().unwrap_or(0)
    }
}

impl Depot for MemoryDepot {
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
        let put = self.give_cap.map_or(n, |cap| n.min(cap));
        if put > 0 {
            let slot = self.output.entry(desk).or_default().entry(item.into());
            *slot.or_default() += put;
        }
        put
    }
}

fn load_book() -> Book {
    Book::parse(&[MULTI_FILE_A, MULTI_FILE_B]).expect("valid multi-file book")
}

fn new_office(board: &mut Board, at: Pos, benches: u8, powered: bool) {
    board.open_office(at);
    board.set_benches(at, benches);
    board.set_power(at, powered);
}

#[test]
fn book_rejects_invalid_definitions_and_chains_across_files() {
    let book = load_book();
    assert_eq!(book.contracts().len(), 2);
    assert!(book.get("oversize_proj").is_some());

    let bad_cases = [
        vec![MULTI_FILE_B],
        vec![MULTI_FILE_A, MULTI_FILE_A],
        vec![r#"{"contracts":[],"extra":1}"#],
        vec![r#"{"contracts":[{"id":"p","kind":"project","phases":[]}]}"#],
        vec![
            r#"{"contracts":[{"id":"s","kind":"small","phases":[{"lots":[{"id":"a","specs":[{"id":"x","items":{"r":1}}]}],"crates":1,"reward":{}}]}]}"#,
        ],
        vec![
            r#"{"contracts":[{"id":"s","kind":"small","phases":[{"lots":[{"id":"a","specs":[{"id":"x","items":{}}]}],"reward":{}}]}]}"#,
        ],
        vec![
            r#"{"contracts":[{"id":"s","kind":"small","phases":[{"lots":[{"id":"a","specs":[{"id":"x","items":{"r":1}}]},{"id":"a","specs":[{"id":"y","items":{"r":1}}]}],"reward":{}}]}]}"#,
        ],
    ];
    for files in bad_cases {
        assert!(Book::parse(&files).is_err(), "expected error for {files:?}");
    }
}

#[test]
fn power_bench_and_exit_gates_transition_office_and_site_views() {
    let book = load_book();
    let office: Pos = [0, 80, 0];
    let site: Pos = [120, 80, 0];
    let mut board = Board::default();
    let mut depot = MemoryDepot::default();

    assert!(board.office_view(&book, office).is_none());
    assert!(board.site_view(&book, site).is_none());
    assert!(!board.powered(office));

    new_office(&mut board, office, 99, false);
    assert_eq!(board.offices().next(), Some((office, MAX_BENCHES)));
    let oview = |b: &Board| b.office_view(&book, office).unwrap().state;
    let sview = |b: &Board| b.site_view(&book, site).unwrap().state;
    assert_eq!(oview(&board), OfficeState::NoPower);

    board.set_power(office, true);
    assert!(board.powered(office));
    assert_eq!(oview(&board), OfficeState::Idle);
    assert!(board.next(&book, office));
    assert!(board.take(&book, office, "starter"));
    assert!(!board.next(&book, office));
    depot.put(office, "rod", 2);
    board.advance(&book, BATCH_MS + TICK_MS, &mut depot);
    assert_eq!(board.done("starter"), 1);

    board.set_benches(office, 0);
    assert!(board.take(&book, office, "oversize_proj"));
    assert!(board.swap(&book, office, "trim"));
    assert_eq!(board.needs(&book, office), vec!["plate", "ingot"]);
    depot.put(office, "plate", 10);
    depot.put(office, "ingot", 8);
    board.advance(&book, TICK_MS, &mut depot);
    assert_eq!(oview(&board), OfficeState::NoBench);

    board.set_benches(office, 2);
    board.advance(&book, BATCH_MS + TICK_MS, &mut depot);
    assert_eq!(oview(&board), OfficeState::NoExit);
    assert_eq!(depot.got(office, "big_crate"), 0);

    board.set_exit(office, true);
    board.advance(&book, TICK_MS, &mut depot);
    assert_eq!(oview(&board), OfficeState::Shipping);
    assert_eq!(depot.got(office, "big_crate"), 3);

    board.open_site(site, 0, false);
    assert_eq!(sview(&board), SiteState::NoPower);
    board.set_power(site, true);
    let sv = board.site_view(&book, site).unwrap();
    assert_eq!(sv.state, SiteState::Receiving);
    assert_eq!(sv.wants, vec![("big_crate".to_owned(), 3)]);
}

#[test]
fn large_coords_rotation_close_site_refund_and_handoff_preserve_goods() {
    let book = load_book();
    let office_a: Pos = [5_000_000_000, 90, -5_000_000_000];
    let office_b: Pos = [5_000_000_010, 90, -5_000_000_000];
    let site_a: Pos = [5_000_000_120, 80, -5_000_000_000];
    let site_b: Pos = [5_000_000_130, 85, -5_000_000_000];

    let mut board = Board::default();
    let mut depot = MemoryDepot::default();
    new_office(&mut board, office_a, 2, true);
    new_office(&mut board, office_b, 2, true);
    board.set_exit(office_a, true);
    board.set_exit(office_b, true);

    assert!(board.take(&book, office_a, "starter"));
    assert!(!board.take(&book, office_b, "starter"), "active elsewhere");
    depot.put(office_a, "rod", 2);
    board.advance(&book, BATCH_MS + TICK_MS, &mut depot);

    assert!(board.take(&book, office_a, "oversize_proj"));
    assert!(board.cycle_spec(&book, office_a, "frame"));
    assert!(!board.cycle_spec(&book, office_a, "trim"), "single spec");
    assert!(board.swap(&book, office_a, "trim"));
    assert!(!board.sample(&book, office_a, "trim"), "swapped lot");
    assert!(board.sample(&book, office_a, "frame"));
    assert!(!board.sample(&book, office_a, "frame"), "already sampling");

    depot.put(office_a, "bar", 6);
    depot.put(office_a, "ingot", 8);
    board.advance(&book, TICK_MS, &mut depot);
    let view = board.office_view(&book, office_a).unwrap();
    assert!(matches!(view.lots[0].sample, Sample::Testing(_)));
    board.advance(&book, SAMPLE_MS, &mut depot);
    assert_eq!(depot.got(office_a, "big_crate"), 3);

    board.open_site(site_a, 2, false);
    board.set_power(site_a, true);
    depot.put(site_a, "big_crate", 2);
    board.advance(&book, TICK_MS, &mut depot);
    assert_eq!(depot.left(site_a, "big_crate"), 0);
    let refund = board.close_site(&book, site_a);
    assert_eq!(refund.get("big_crate").copied(), Some(2));

    board.open_site(site_b, 3, false);
    board.set_power(site_b, true);
    depot.put(site_b, "big_crate", 3);
    board.advance(&book, TICK_MS, &mut depot);
    let cells: Vec<Pos> = board.builds().iter().map(|b| b.0).collect();
    let expected = [
        [site_b[0] + 2, site_b[1], site_b[2] - 1],
        [site_b[0] + 2, site_b[1], site_b[2] - 2],
    ];
    assert_eq!(cells, expected);
    board.built(&cells);

    assert!(board.close_office(office_a).is_empty());
    assert!(board.take(&book, office_b, "oversize_proj"));
    depot.put(office_b, "lid", 2);
    board.advance(&book, BATCH_MS + TICK_MS, &mut depot);
    depot.put(site_b, "big_crate", 2);
    board.advance(&book, TICK_MS, &mut depot);

    assert_eq!(board.done("oversize_proj"), 1);
    let done = board.finished().collect::<Vec<_>>();
    assert_eq!(done.len(), 1);
    assert_eq!((done[0].0, done[0].1.office), ("oversize_proj", office_b));
    assert_eq!(done[0].1.site, site_b);
    let chosen = done[0].1.specs.get("frame").map(String::as_str);
    assert_eq!(chosen, Some("alloy"));
    assert!(!done[0].1.specs.contains_key("trim"));
}

#[test]
fn partial_depot_capacity_and_serde_roundtrip_match_uninterrupted_run() {
    let book = load_book();
    let office: Pos = [0, 80, 0];
    let run = |split: bool| {
        let mut board = Board::default();
        let mut depot = MemoryDepot {
            give_cap: Some(1),
            ..MemoryDepot::default()
        };
        new_office(&mut board, office, 1, true);
        board.take(&book, office, "starter");
        depot.put(office, "rod", 2);
        board.advance(&book, BATCH_MS / 2, &mut depot);
        if split {
            let json = serde_json::to_string(&board).expect("serialize");
            board = serde_json::from_str(&json).expect("deserialize");
            board.set_power(office, true);
        }
        board.advance(&book, BATCH_MS / 2 + TICK_MS, &mut depot);
        for _ in 0..4 {
            board.advance(&book, TICK_MS, &mut depot);
        }
        let ms = board.take_milestones();
        (board.done("starter"), depot.got(office, "ore"), ms)
    };
    let (done_a, ore_a, ms_a) = run(false);
    let (done_b, ore_b, ms_b) = run(true);
    assert_eq!((done_a, ore_a), (1, 4));
    assert_eq!((done_a, ore_a), (done_b, ore_b));
    assert_eq!(ms_a, vec!["signed", "batch", "done:starter"]);
    assert_eq!(ms_b, vec!["batch", "done:starter"]);
}
