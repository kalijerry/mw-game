//! 跨模块接线测试：用途清单校验、产运守恒、断电暂停、存档往返、未完工隔离与 64 位通道边界。

use std::collections::BTreeMap;

use mw_contract::{Board, Book, Depot, Pos, Stock};
use mw_megaproject::{exit_clear, Lines, Services, HEIGHT, LENGTH, WIDTH};

const OFFICE: Pos = [0, 64, 0];
const SITE: Pos = [600, 64, 0];
const FAR_DESK: Pos = [1_000_000_000_000, 64, -2_000_000_000_000];

#[derive(Clone, Default, PartialEq, Eq, Debug)]
struct Yard {
    input: BTreeMap<Pos, Stock>,
    output: BTreeMap<Pos, Stock>,
    give_cap: Option<u64>,
    blocked: bool,
}

impl Depot for Yard {
    fn peek(&mut self, desk: Pos) -> Stock {
        self.input.get(&desk).cloned().unwrap_or_default()
    }

    fn take(&mut self, desk: Pos, item: &str, n: u64) -> u64 {
        let held = self.input.entry(desk).or_default();
        let have = held.get(item).copied().unwrap_or(0);
        let got = have.min(n);
        if got < have {
            held.insert(item.to_owned(), have - got);
        } else {
            held.remove(item);
        }
        got
    }

    fn give(&mut self, desk: Pos, item: &str, n: u64) -> u64 {
        if self.blocked {
            return 0;
        }
        let put = self.give_cap.map_or(n, |cap| n.min(cap));
        if put > 0 {
            let slot = self.output.entry(desk).or_default();
            *slot.entry(item.to_owned()).or_default() += put;
        }
        put
    }
}

fn open_board(office: Pos, site: Pos, book: &Book, id: &str) -> Board {
    let mut board = Board::default();
    board.open_office(office);
    board.open_site(site, 0, false);
    board.set_benches(office, 1);
    board.set_power(office, true);
    board.set_power(site, true);
    assert!(board.take(book, office, id));
    board
}

fn finish_project(yard: &mut Yard, id: &str, second: bool) -> Board {
    let raw = format!(
        r#"{{"contracts":[{{"id":"{id}","kind":"project","site":{{"distance":512,"crate_item":"crate"}},"phases":[{{"crates":1,"reward":{{}},"lots":[{{"id":"top","specs":[{{"id":"alpha","items":{{"a":1}}}},{{"id":"beta","items":{{"b":1}}}}]}}]}}]}}]}}"#
    );
    let book = Book::parse(&[&raw]).unwrap();
    let mut board = open_board(OFFICE, SITE, &book, id);
    if second {
        assert!(board.cycle_spec(&book, OFFICE, "top"));
    }
    let item = if second { "b" } else { "a" };
    yard.input.entry(OFFICE).or_default().insert(item.into(), 1);
    board.advance(&book, 60_000, yard);
    yard.input
        .entry(SITE)
        .or_default()
        .insert("crate".into(), 1);
    board.advance(&book, 1_000, yard);
    assert_eq!(board.done(id), 1);
    yard.output.clear();
    board
}

fn dual_services() -> Services {
    Services::parse(
        r#"{"services":[{"project":"line","every_ms":1000,"lot":"top","give":{"alpha":{"crude":4},"beta":{"cell":2}},"freight":8,"ride":true}]}"#,
    )
    .unwrap()
}

#[test]
fn service_parse_rejects_invalid_and_looks_up_valid() {
    let bad_cases = [
        r#"{"services":[{"project":"a","every_ms":10,"ride":true},{"project":"a","every_ms":20,"ride":true}]}"#,
        r#"{"services":[{"project":"a","every_ms":10}]}"#,
        r#"{"services":[{"project":"a","every_ms":0,"freight":1}]}"#,
        r#"{"services":[],"extra":1}"#,
        r#"{"services":[{"project":"a","every_ms":10,"ride":true,"extra":1}]}"#,
        r#"{"services":}"#,
    ];
    for raw in bad_cases {
        let err = Services::parse(raw).expect_err(raw);
        assert!(!err.to_string().is_empty(), "empty error for {raw}");
    }
    let valid = Services::parse(
        r#"{"services":[{"project":"prod","every_ms":500,"give":{"":{"ingot":2}}},{"project":"haul","every_ms":1000,"freight":4},{"project":"link","every_ms":250,"ride":true}]}"#,
    )
    .unwrap();
    let ids: Vec<&str> = valid.all().iter().map(|s| s.project.as_str()).collect();
    assert_eq!(ids, vec!["prod", "haul", "link"]);
    assert_eq!(valid.get("haul").unwrap().freight, 4);
    assert!(valid.get("link").unwrap().ride);
    assert!(valid.get("missing").is_none());
}

#[test]
fn step_size_determinism_covers_state_and_balances() {
    let svc = dual_services();
    let mut reference: Option<(Lines, Yard)> = None;
    for step in [17_u64, 100, 1000, 10_000] {
        let mut yard = Yard::default();
        let board = finish_project(&mut yard, "line", false);
        yard.input.entry(SITE).or_default().insert("ore".into(), 25);
        let mut lines = Lines::default();
        let mut elapsed = 0_u64;
        while elapsed < 10_000 {
            let dt = step.min(10_000 - elapsed);
            lines.advance(&svc, &board, dt, &mut yard);
            elapsed += dt;
        }
        assert_eq!(yard.output[&SITE]["crude"], 40);
        assert_eq!(yard.output[&OFFICE]["ore"], 25);
        assert!(yard.input.get(&SITE).is_none_or(Stock::is_empty));
        if let Some((ref ref_lines, ref ref_yard)) = reference {
            assert_eq!(&lines, ref_lines, "step {step} lines mismatch");
            assert_eq!(&yard, ref_yard, "step {step} yard mismatch");
        } else {
            reference = Some((lines, yard));
        }
    }
}

#[test]
fn partial_outlet_conserves_production_and_freight_without_extra_pickup() {
    let svc = dual_services();
    let mut yard = Yard::default();
    let board = finish_project(&mut yard, "line", false);
    yard.input.entry(SITE).or_default().insert("ore".into(), 20);
    yard.give_cap = Some(1);
    let mut lines = Lines::default();

    // 第 1 周期：产出 4 件但出口一次只收 1 件；运走 8 件但终点一次只收 1 件。
    lines.advance(&svc, &board, 1_000, &mut yard);
    assert_eq!(yard.output[&SITE]["crude"], 1);
    assert_eq!(yard.output[&OFFICE]["ore"], 1);
    assert_eq!(yard.input[&SITE]["ore"], 12);

    // 接下来 3 周期：在途货物未清空前不会二次揽货，未出清批次不会再产新批。
    for tick in 2..=4 {
        lines.advance(&svc, &board, 1_000, &mut yard);
        assert_eq!(yard.output[&SITE]["crude"], tick);
        assert_eq!(yard.output[&OFFICE]["ore"], tick);
        assert_eq!(yard.input[&SITE]["ore"], 12);
    }

    // 第 5 周期：产出清空后生成新批（再出 1 件）；货运仍卡着 4 件在途，继续不揽货。
    lines.advance(&svc, &board, 1_000, &mut yard);
    assert_eq!(yard.output[&SITE]["crude"], 5);
    assert_eq!(yard.output[&OFFICE]["ore"], 5);
    assert_eq!(yard.input[&SITE]["ore"], 12);

    // 放开出口限制后，所有货物最终守恒到达办事处，工地输入清零。
    yard.give_cap = None;
    lines.advance(&svc, &board, 10_000, &mut yard);
    assert_eq!(yard.output[&OFFICE]["ore"], 20);
    assert!(yard.input.get(&SITE).is_none_or(Stock::is_empty));
}

#[test]
fn power_loss_halts_time_and_ride_checks_departure_power_only() {
    let svc = dual_services();
    let mut yard = Yard::default();
    let mut board = finish_project(&mut yard, "line", true);
    let mut lines = Lines::default();

    // 推进 500ms（未满一周期），然后断电。
    lines.advance(&svc, &board, 500, &mut yard);
    board.set_power(SITE, false);
    assert_eq!(
        Lines::ride(&svc, &board, OFFICE),
        Some(("line".into(), SITE))
    );
    assert_eq!(Lines::ride(&svc, &board, SITE), None);

    // 断电期间不攒时间，不产出；恢复供电后仍需补齐剩余 500ms。
    lines.advance(&svc, &board, 5_000, &mut yard);
    assert!(yard.output.is_empty());
    board.set_power(SITE, true);
    lines.advance(&svc, &board, 499, &mut yard);
    assert!(yard.output.is_empty());
    lines.advance(&svc, &board, 1, &mut yard);
    assert_eq!(yard.output[&SITE]["cell"], 2);
}

#[test]
fn serde_roundtrip_mid_cycle_matches_uninterrupted_run() {
    let svc = dual_services();
    let mut yard = Yard::default();
    let board = finish_project(&mut yard, "line", false);
    yard.input.entry(SITE).or_default().insert("ore".into(), 10);
    yard.blocked = true;
    let mut lines = Lines::default();

    // 制造挂起的 made、cargo 与部分 ms，往返序列化后结果应完全一致。
    lines.advance(&svc, &board, 1_400, &mut yard);
    let json = serde_json::to_string(&lines).unwrap();
    let mut restored: Lines = serde_json::from_str(&json).unwrap();
    assert_eq!(restored, lines);

    let mut yard_copy = yard.clone();
    yard.blocked = false;
    yard_copy.blocked = false;
    lines.advance(&svc, &board, 2_600, &mut yard);
    restored.advance(&svc, &board, 2_600, &mut yard_copy);
    assert_eq!(restored, lines);
    assert_eq!(yard_copy, yard);
    assert_eq!(yard.output[&OFFICE]["ore"], 10);
}

#[test]
fn fallback_spec_and_unregistered_or_unfinished_projects_are_isolated() {
    let mut yard = Yard::default();
    let board = finish_project(&mut yard, "line", true);

    // 指定的 lot 名不存在时回退到 give 中 BTreeMap 排序第一项（alpha -> crude: 3）。
    let fb = Services::parse(r#"{"services":[{"project":"line","every_ms":1000,"lot":"missing_lot","give":{"zeta":{"cell":9},"alpha":{"crude":3}}}]}"#).unwrap();
    Lines::default().advance(&fb, &board, 1_000, &mut yard);
    assert_eq!(yard.output[&SITE]["crude"], 3);
    assert!(!yard.output[&SITE].contains_key("cell"));

    // 未在 Services 中登记的已完工项目应被忽略。
    let other = Services::parse(
        r#"{"services":[{"project":"other","every_ms":1000,"give":{"":{"crude":9}},"ride":true}]}"#,
    )
    .unwrap();
    yard.output.clear();
    Lines::default().advance(&other, &board, 5_000, &mut yard);
    assert!(yard.output.is_empty());
    assert_eq!(Lines::ride(&other, &board, OFFICE), None);

    // 尚未完工的在建项目应被忽略。
    let raw = r#"{"contracts":[{"id":"wip","kind":"project","site":{"distance":512,"crate_item":"crate"},"phases":[{"crates":1,"reward":{},"lots":[{"id":"l","specs":[{"id":"s","items":{"a":1}}]}]}]}]}"#;
    let wip_board = open_board(OFFICE, SITE, &Book::parse(&[raw]).unwrap(), "wip");
    let wip = Services::parse(
        r#"{"services":[{"project":"wip","every_ms":100,"give":{"":{"crude":5}},"ride":true}]}"#,
    )
    .unwrap();
    Lines::default().advance(&wip, &wip_board, 1_000, &mut yard);
    assert!(yard.output.is_empty());
    assert_eq!(Lines::ride(&wip, &wip_board, OFFICE), None);
}

#[test]
fn exit_clear_respects_64bit_coords_and_exact_corridor_bounds() {
    let [x, y, z] = FAR_DESK;
    let half = WIDTH / 2;
    let dirs = [(1_i64, 0_i64), (-1, 0), (0, 1), (0, -1)];

    for (open_idx, &(dx, dz)) in dirs.iter().enumerate() {
        let block_others = |p: Pos| {
            dirs.iter()
                .enumerate()
                .any(|(i, &(ox, oz))| i != open_idx && p == [x + ox * 2, y, z + oz * 2])
        };
        assert!(exit_clear(FAR_DESK, block_others), "dir {open_idx} open");

        // 通道最远端、最侧边、最高层处的单格障碍必须封死该通道。
        let corner = [
            x + dx * LENGTH + dz * half,
            y + HEIGHT - 1,
            z + dz * LENGTH + dx * half,
        ];
        assert!(
            !exit_clear(FAR_DESK, |p| block_others(p) || p == corner),
            "corner must block dir {open_idx}"
        );

        // 通道外的相邻格（超长、超宽、超高、底面以下、台子本体）不得挡路。
        let outside = [
            [x + dx * (LENGTH + 1), y, z + dz * (LENGTH + 1)],
            [x + dx + dz * (half + 1), y, z + dz + dx * (half + 1)],
            [x + dx, y + HEIGHT, z + dz],
            [x + dx, y - 1, z + dz],
            FAR_DESK,
        ];
        assert!(
            exit_clear(FAR_DESK, |p| block_others(p) || outside.contains(&p)),
            "outside cells must not block dir {open_idx}"
        );
    }
}
