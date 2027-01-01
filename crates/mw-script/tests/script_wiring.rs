use mw_filter::ItemFacts;
use mw_script::{select, ScriptError, ITEM_BUDGET, MAX_SOURCE, MEMORY_LIMIT, TOTAL_BUDGET};
use std::error::Error;

fn item(
    key: &'static str,
    name: &'static str,
    cat: &'static str,
    stack: u32,
) -> ItemFacts<'static> {
    ItemFacts {
        key,
        name,
        category: cat,
        stack,
        food: cat == "food",
        tool: cat == "tool",
    }
}

fn sample_items() -> Vec<(u32, ItemFacts<'static>)> {
    vec![
        (10, item("iron_ingot", "铁锭", "material", 64)),
        (2, item("apple", "苹果", "food", 16)),
        (7, item("stone_pickaxe", "石镐", "tool", 1)),
        (5, item("wood_plank", "木板", "material", 64)),
    ]
}

#[test]
fn output_is_sorted_and_deduplicated_regardless_of_input_order() {
    let items = vec![
        (42, item("a", "甲", "material", 64)),
        (7, item("b", "乙", "material", 64)),
        (42, item("a_dup", "甲重", "material", 64)),
        (1, item("c", "丙", "food", 8)),
        (7, item("b_skip", "乙跳", "material", 1)),
    ];
    let source = "function accept(item) return item.stack >= 8 end";
    assert_eq!(select(source, items.into_iter()), Ok(vec![1, 7, 42]));
}

#[test]
fn empty_items_still_validates_script_loading() {
    let empty = std::iter::empty::<(u32, ItemFacts<'static>)>();
    assert_eq!(
        select("function accept(item) return true end", empty),
        Ok(vec![])
    );

    let empty = std::iter::empty::<(u32, ItemFacts<'static>)>();
    assert!(matches!(
        select("function accept(item)\n  invalid syntax\nend", empty),
        Err(ScriptError::Syntax { line: Some(2), .. })
    ));

    let empty = std::iter::empty::<(u32, ItemFacts<'static>)>();
    assert_eq!(select("local x = 1", empty), Err(ScriptError::NoAccept));

    let empty = std::iter::empty::<(u32, ItemFacts<'static>)>();
    assert!(matches!(
        select("error('boom')", empty),
        Err(ScriptError::Runtime { line: Some(1), .. })
    ));
}

#[test]
fn source_length_boundary_counts_utf8_bytes() {
    let base = "function accept(item) return true end\n--";
    assert!(base.len() < MAX_SOURCE);

    let exact = format!("{base}{}", "a".repeat(MAX_SOURCE - base.len()));
    assert_eq!(exact.len(), MAX_SOURCE);
    assert_eq!(
        select(&exact, sample_items().into_iter()),
        Ok(vec![2, 5, 7, 10])
    );

    let over_one = format!("{exact}a");
    assert_eq!(over_one.len(), MAX_SOURCE + 1);
    assert_eq!(
        select(&over_one, sample_items().into_iter()),
        Err(ScriptError::TooLong)
    );

    // Multi-byte UTF-8 comment: fewer chars than MAX_SOURCE, more bytes than MAX_SOURCE.
    let prefix = "function accept() return true end\n--";
    let needed_bytes = MAX_SOURCE - prefix.len() + 1;
    let cjk_count = needed_bytes.div_ceil(3);
    let utf8_over = format!("{prefix}{}", "锭".repeat(cjk_count));
    assert!(utf8_over.chars().count() < MAX_SOURCE);
    assert!(utf8_over.len() > MAX_SOURCE);
    assert_eq!(
        select(&utf8_over, sample_items().into_iter()),
        Err(ScriptError::TooLong)
    );
}

#[test]
fn non_function_accept_is_rejected() {
    for source in [
        "accept = 42",
        "accept = 'fn'",
        "accept = {}",
        "accept = true",
        "function accept() return true end\naccept = nil",
    ] {
        assert_eq!(
            select(source, sample_items().into_iter()),
            Err(ScriptError::NoAccept),
            "source: {source}"
        );
    }
}

#[test]
fn luau_truthiness_only_rejects_false_and_nil() {
    for (expr, expected) in [
        ("true", vec![2, 5, 7, 10]),
        ("0", vec![2, 5, 7, 10]),
        ("''", vec![2, 5, 7, 10]),
        ("{}", vec![2, 5, 7, 10]),
        ("false", vec![]),
        ("nil", vec![]),
    ] {
        let source = format!("function accept(item) return {expr} end");
        assert_eq!(
            select(&source, sample_items().into_iter()),
            Ok(expected),
            "expr: {expr}"
        );
    }
}

#[test]
fn sandbox_removes_all_restricted_globals_and_exposes_safe_stdlib() {
    let source = r#"
        function accept(item)
            assert(require == nil and loadstring == nil)
            assert(getfenv == nil and setfenv == nil)
            assert(newproxy == nil and collectgarbage == nil)
            assert(gcinfo == nil and print == nil)
            assert(math.random == nil and math.randomseed == nil)
            assert(os == nil and io == nil and debug == nil and package == nil)
            assert(math.floor(3.9) == 3)
            assert(table.concat({"a", "b"}, "-") == "a-b")
            assert(string.lower("AB") == "ab")
            assert(bit32.band(6, 3) == 2)
            assert(utf8.len(item.name) > 0)
            return item.category == "material" or item.food or item.tool
        end
    "#;
    assert_eq!(
        select(source, sample_items().into_iter()),
        Ok(vec![2, 5, 7, 10])
    );
}

#[test]
fn item_table_fields_match_facts_and_are_readonly() {
    let source = r#"
        function accept(item)
            if item.key == "iron_ingot" then
                return item.name == "铁锭"
                    and item.category == "material"
                    and item.stack == 64
                    and item.food == false
                    and item.tool == false
            end
            if item.key == "apple" then
                return item.food == true and item.tool == false and item.stack == 16
            end
            if item.key == "stone_pickaxe" then
                return item.tool == true and item.food == false and item.stack == 1
            end
            return false
        end
    "#;
    assert_eq!(
        select(source, sample_items().into_iter()),
        Ok(vec![2, 7, 10])
    );

    for mutation in [
        "item.key = 'x'",
        "item.name = 'y'",
        "item.stack = 999",
        "item.extra = true",
    ] {
        let bad = format!("function accept(item) {mutation} return true end");
        assert!(
            matches!(
                select(&bad, sample_items().into_iter()),
                Err(ScriptError::Runtime { .. })
            ),
            "expected readonly error for: {mutation}"
        );
    }
}

#[test]
fn runtime_error_on_later_item_discards_earlier_matches() {
    let source = r#"
        function accept(item)
            if item.key == "wood_plank" then
                error("later boom")
            end
            return true
        end
    "#;
    assert!(matches!(
        select(source, sample_items().into_iter()),
        Err(ScriptError::Runtime {
            line: Some(4),
            message,
        }) if message.contains("later boom")
    ));
}

#[test]
fn error_without_source_prefix_leaves_line_none() {
    let source = "function accept(item) error('bare error', 0) end";
    assert!(matches!(
        select(source, sample_items().into_iter()),
        Err(ScriptError::Runtime {
            line: None,
            message,
        }) if message.contains("bare error")
    ));
}

#[test]
fn per_item_budget_resets_across_items() {
    // Each item performs 8_000 iterations (< ITEM_BUDGET = 100_000).
    // Across 20 items, total exceeds ITEM_BUDGET (160_000 > 100_000)
    // while staying well below TOTAL_BUDGET.
    const { assert!(ITEM_BUDGET < TOTAL_BUDGET) };
    let items: Vec<(u32, ItemFacts<'static>)> = (0..20_u32)
        .map(|i| (i, item("iron_ingot", "铁锭", "material", 64)))
        .collect();
    let source = r#"
        function accept(item)
            local s = 0
            for i = 1, 8000 do
                s = s + 1
            end
            return s == 8000
        end
    "#;
    let out = select(source, items.into_iter()).expect("per-item budget should reset");
    assert_eq!(out, (0..20_u32).collect::<Vec<_>>());
}

#[test]
fn repeated_select_calls_are_deterministic_and_isolated() {
    let source = r#"
        seen = seen or 0
        function accept(item)
            seen = seen + 1
            return seen <= 2
        end
    "#;
    // Evaluates in caller order: (10, 2, 7, 5) -> accepts first two (10, 2) -> sorted [2, 10].
    let first = select(source, sample_items().into_iter());
    let second = select(source, sample_items().into_iter());
    assert_eq!(first, Ok(vec![2, 10]));
    assert_eq!(second, Ok(vec![2, 10]));
}

#[test]
fn script_error_display_and_error_trait_cover_all_variants() {
    let syntax = |line, msg: &str| ScriptError::Syntax {
        line,
        message: msg.to_owned(),
    };
    let runtime = |line, msg: &str| ScriptError::Runtime {
        line,
        message: msg.to_owned(),
    };
    let cases = [
        (ScriptError::TooLong, MAX_SOURCE.to_string()),
        (syntax(Some(3), "bad"), "第 3 行：语法错误：bad".to_owned()),
        (syntax(None, "eof"), "语法错误：eof".to_owned()),
        (ScriptError::NoAccept, "function accept(item)".to_owned()),
        (runtime(Some(5), "nil"), "第 5 行：nil".to_owned()),
        (runtime(None, "plain"), "plain".to_owned()),
        (ScriptError::Budget, "死循环".to_owned()),
        (ScriptError::Memory, "内存超限".to_owned()),
    ];
    for (err, substr) in cases {
        let msg = err.to_string();
        assert!(msg.contains(&substr), "'{msg}' missing '{substr}'");
        assert!(Error::source(&err).is_none());
    }
    const { assert!(MEMORY_LIMIT > 0) };
}
