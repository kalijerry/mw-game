use mw_filter::{Card, Cond, Join, Mode, Rule, MAX_CARDS};
use mw_program::*;

struct Catalog;
const ITEMS: [(&str, &str); 4] = [
    ("iron_ingot", "铁锭"),
    ("copper_ingot", "铜锭"),
    ("signal_item", "信号"),
    ("keep_item", "留"),
];

impl Names for Catalog {
    fn name(&self, key: &str) -> Option<&str> {
        ITEMS.iter().find(|i| i.0 == key).map(|i| i.1)
    }
    fn key(&self, word: &str) -> Option<&str> {
        ITEMS
            .iter()
            .find(|i| i.0 == word || i.1 == word)
            .map(|i| i.0)
    }
}

fn prog(body: Vec<Stmt>) -> Program {
    Program {
        triggers: vec![Trigger { every: 1, body }],
    }
}
fn card(not: bool, cond: Cond) -> Card {
    Card { not, cond }
}
fn rule(mode: Mode, join: Join, cards: Vec<Card>) -> Rule {
    Rule { mode, join, cards }
}
fn mv(from: &str, to: &str, filter: Option<Rule>) -> Stmt {
    Stmt::Move(Move {
        from: vec![from.into()],
        to: vec![to.into()],
        filter,
        batch: None,
        keep: None,
        upto: None,
    })
}
fn stock(label: &str, key: &str) -> Check {
    Check::Stock {
        labels: vec![label.into()],
        filter: rule(
            Mode::White,
            Join::All,
            vec![card(false, Cond::Item(key.into()))],
        ),
        test: Test::AtLeast,
        n: 1,
    }
}
fn nest_if(depth: usize, leaf: Stmt) -> Stmt {
    if depth == 0 {
        return leaf;
    }
    Stmt::If(If {
        check: stock("仓", "iron_ingot"),
        then: vec![nest_if(depth - 1, leaf)],
        other: vec![],
    })
}

#[test]
fn dispatch_statements_and_conditions_round_trip_all_three_forms() {
    let source = concat!(
        "每 5 秒\n  开 熔炉, 锻机\n  停 矿机\n  补单 铁锭 到 120\n  补料 熔炉, 锻机\n",
        "  发信号 0\n  发信号 15\n  如果 熔炉 停工\n    发信号 1\n  否则\n",
        "    如果 熔炉, 锻机 缺料\n      补料 熔炉\n    结束\n  结束\n",
        "  如果 熔炉 缺电\n    停 熔炉\n  结束\n  如果 熔炉 堵料\n    开 仓库\n  结束\n",
        "  如果 信号 少于 15\n    如果 信号 至少 0\n      从 矿箱 到 熔炉\n    结束\n  结束\n结束\n",
    );
    let parsed = parse_sentence(source, &Catalog).expect("parse dispatch");
    assert!(!parsed.comments);
    assert_eq!(print_sentence(&parsed.program, &Catalog), source);
    let luau = to_luau(&parsed.program);
    assert_eq!(luau, to_luau(&parsed.program));
    assert_eq!(from_luau(&luau).expect("from_luau").program, parsed.program);
    assert_eq!(from_saved_luau(&luau).expect("saved"), parsed.program);
    assert!(validate_for_save(&parsed.program).is_ok());
    assert!(parsed.program.needs_dispatch());
}

#[test]
fn needs_dispatch_and_labels_cover_nested_branches() {
    let empty = Program { triggers: vec![] };
    assert!(!empty.needs_dispatch() && empty.labels().is_empty());

    let stock_only = prog(vec![Stmt::If(If {
        check: stock("仓A", "iron_ingot"),
        then: vec![mv("矿箱", "熔炉", None)],
        other: vec![mv("备用箱", "熔炉", None)],
    })]);
    assert!(!stock_only.needs_dispatch());
    assert_eq!(
        stock_only.labels().into_iter().collect::<Vec<_>>(),
        vec!["仓A", "备用箱", "熔炉", "矿箱"]
    );

    let iron = rule(
        Mode::White,
        Join::All,
        vec![card(false, Cond::Item("iron_ingot".into()))],
    );
    let nested = prog(vec![Stmt::If(If {
        check: stock("甲", "copper_ingot"),
        then: vec![Stmt::Restock {
            item: iron,
            upto: 10,
        }],
        other: vec![Stmt::Emit(3)],
    })]);
    assert!(nested.needs_dispatch());
    assert_eq!(nested.labels().into_iter().collect::<Vec<_>>(), vec!["甲"]);
    assert!(Check::Signal {
        test: Test::AtLeast,
        level: 4
    }
    .labels()
    .is_empty());
    assert_eq!(
        Check::Stalled {
            labels: vec!["炉".into()],
            why: Stall::Blocked
        }
        .labels(),
        &["炉".to_owned()]
    );
}

#[test]
fn validate_enforces_structural_and_value_boundaries() {
    let ok_p = |p: &Program| assert!(validate(p).is_ok());
    let err_p = |p: &Program| assert!(validate(p).is_err());
    let ok_s = |s| ok_p(&prog(vec![s]));
    let err_s = |s| err_p(&prog(vec![s]));

    ok_s(nest_if(MAX_DEPTH, mv("a", "b", None)));
    err_s(nest_if(MAX_DEPTH + 1, mv("a", "b", None)));

    let trig = |body| Trigger { every: 1, body };
    let mut ts: Vec<_> = (0..MAX_TRIGGERS).map(|_| trig(vec![])).collect();
    ok_p(&Program {
        triggers: ts.clone(),
    });
    ts.push(trig(vec![]));
    err_p(&Program { triggers: ts });

    let half = MAX_STATEMENTS / 2;
    let body = |n| (0..n).map(|_| mv("a", "b", None)).collect();
    ok_p(&Program {
        triggers: vec![trig(body(half)), trig(body(MAX_STATEMENTS - half))],
    });

    let long = "字".repeat(MAX_LABEL + 1);
    ok_s(mv(&"字".repeat(MAX_LABEL), "b", None));
    for bad in [
        "", &long, "a b", "a\"b", "a,b", "a，b", "a、b", "a\\b", "a#b", "a\nb",
    ] {
        err_s(mv(bad, "b", None));
    }

    let q = |b, k, u| {
        Stmt::Move(Move {
            from: vec!["a".into()],
            to: vec!["b".into()],
            filter: None,
            batch: b,
            keep: k,
            upto: u,
        })
    };
    ok_s(q(Some(1), Some(0), Some(1)));
    for s in [
        q(Some(0), None, None),
        q(None, None, Some(0)),
        Stmt::Emit(16),
        Stmt::Switch {
            labels: vec![],
            on: true,
        },
    ] {
        err_s(s);
    }

    let food = card(false, Cond::Food);
    for r in [
        rule(Mode::White, Join::All, vec![]),
        rule(Mode::White, Join::Any, vec![food.clone()]),
        rule(Mode::White, Join::All, vec![food; MAX_CARDS + 1]),
    ] {
        err_s(mv("a", "b", Some(r)));
    }
    let ir = |m, n| rule(m, Join::All, vec![card(n, Cond::Item("iron_ingot".into()))]);
    for s in [
        Stmt::Restock {
            item: ir(Mode::White, false),
            upto: 0,
        },
        Stmt::Restock {
            item: ir(Mode::Black, false),
            upto: 1,
        },
        Stmt::Restock {
            item: ir(Mode::White, true),
            upto: 1,
        },
        Stmt::Restock {
            item: rule(
                Mode::White,
                Join::All,
                vec![card(false, Cond::Name("矿".into()))],
            ),
            upto: 1,
        },
    ] {
        err_s(s);
    }
}

#[test]
fn quoting_and_oversized_saved_luau_are_strict() {
    let it = |k: &str| card(false, Cond::Item(k.into()));
    let filter = rule(
        Mode::White,
        Join::Any,
        vec![it("signal_item"), it("keep_item")],
    );
    let program = prog(vec![mv("甲", "乙", Some(filter))]);
    let text = print_sentence(&program, &Catalog);
    assert!(text.contains("\"信号\" 或 \"留\""));
    assert_eq!(
        parse_sentence(&text, &Catalog).expect("reparse").program,
        program
    );

    let wide = "甲乙丙丁戊己庚辛壬癸子丑寅卯辰巳午未申酉";
    let big = prog((0..MAX_STATEMENTS).map(|_| mv(wide, wide, None)).collect());
    assert!(validate_for_save(&big).is_ok());
    let luau = to_luau(&big);
    assert!(luau.len() > MAX_TEXT);
    assert_eq!(from_luau(&luau).expect_err("over MAX_TEXT").line, 0);
    assert_eq!(from_saved_luau(&luau).expect("canonical").triggers.len(), 1);
    assert_eq!(
        from_saved_luau(&format!("{luau}\n")).expect_err("ws").line,
        0
    );
    assert_eq!(
        from_saved_luau("every(1, function() move('a', 'b') end)")
            .expect("short")
            .triggers
            .len(),
        1
    );
}

#[test]
fn invalid_inputs_and_error_display_are_accurate() {
    let e0 = from_luau(&" ".repeat(MAX_TEXT + 1)).expect_err("too big");
    assert!(e0.line == 0 && !e0.to_string().starts_with("第 "));
    for (src, line) in [
        (
            "every(1, function()\n  move('a', 'b', { filter = 'bad' })\nend)",
            2,
        ),
        (
            "every(1, function()\n  move('a', 'b', { batch = 1, batch = 2 })\nend)",
            2,
        ),
        (
            "every(1, function()\n  if stalled('炉', 'x') then end\nend)",
            2,
        ),
        ("every(1, function()\n  emit(300)\nend)", 2),
        ("every(1, function()\n  move('a\\n', 'b')\nend)", 2),
        ("--[[ l1\nl2 ]]\nlocal bad = 1", 3),
    ] {
        let e = from_luau(src).expect_err(src);
        assert_eq!(e.line, line, "{src}");
        assert!(e.to_string().starts_with(&format!("第 {line} 行：")));
    }
    for (src, line) in [
        ("每 1 秒\n  从 a 到 b 每次 1 每次 2\n结束", 2),
        ("每 1 秒\n  从 a 到 b 只要 铁锭 不要 铜锭\n结束", 2),
        ("每 1 秒\n  从 a 到 b 只要 类别 未知\n结束", 2),
        ("每 1 秒\n  从 a 到 b 多余 词\n结束", 2),
        ("每 1 秒\n  发信号 300\n结束", 2),
    ] {
        assert_eq!(
            parse_sentence(src, &Catalog).expect_err(src).line,
            line,
            "{src}"
        );
    }
}
