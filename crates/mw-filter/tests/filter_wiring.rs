use mw_filter::{
    Card, Cond, ItemFacts, Join, Mode, ParseError, Rule, MAX_CARDS, MAX_TEXT, SCRIPT_PREFIX,
};

fn fact<'a>(
    key: &'a str,
    name: &'a str,
    category: &'a str,
    stack: u32,
    food: bool,
    tool: bool,
) -> ItemFacts<'a> {
    ItemFacts {
        key,
        name,
        category,
        stack,
        food,
        tool,
    }
}

fn catalog() -> Vec<(u32, ItemFacts<'static>)> {
    vec![
        (40, fact("copper_pick", "铜镐", "tool", 1, false, true)),
        (10, fact("berry_pie", "浆果派", "other", 16, true, false)),
        (30, fact("iron", "铁块", "block", 64, false, false)),
        (
            20,
            fact("iron_ingot", "铁锭;特%3B", "material", 64, false, false),
        ),
        (50, fact("hopper_box", "料箱", "device", 8, false, false)),
        (60, fact("edge_zero", "零叠件", "other", 0, false, false)),
        (
            70,
            fact("edge_max", "满叠件", "other", u32::MAX, false, false),
        ),
    ]
}

fn negate(card: &Card) -> Card {
    Card {
        not: !card.not,
        cond: card.cond.clone(),
    }
}

fn unique_ids(items: &[(u32, ItemFacts<'_>)]) -> Vec<u32> {
    let mut ids: Vec<u32> = items.iter().map(|(id, _)| *id).collect();
    ids.sort_unstable();
    ids.dedup();
    ids
}

#[test]
fn white_and_black_partition_conserves_every_item() {
    let items = catalog();
    let universe = unique_ids(&items);
    let specs = [
        "all",
        "any",
        "all;cat=material;stack<65",
        "any;food;tool",
        "all;!cat=other;stack<64",
        "any;key=iron;!name=块",
    ];
    for spec in specs {
        let white = Rule::parse(&format!("white;{spec}")).unwrap();
        let black = Rule::parse(&format!("black;{spec}")).unwrap();
        let w = white.select(items.iter().copied());
        let b = black.select(items.iter().copied());

        assert!(w.iter().all(|id| !b.contains(id)), "overlap for {spec}");
        let mut union = w;
        union.extend(b);
        union.sort_unstable();
        assert_eq!(union, universe, "missing or extra item for {spec}");
    }
}

#[test]
fn demorgan_duality_holds_after_codec_round_trip() {
    let items = catalog();
    let pairs = [
        (Mode::White, Join::All, Mode::Black, Join::Any),
        (Mode::White, Join::Any, Mode::Black, Join::All),
    ];
    let cards = vec![
        Card {
            not: false,
            cond: Cond::Key("iron".into()),
        },
        Card {
            not: true,
            cond: Cond::Food,
        },
        Card {
            not: false,
            cond: Cond::StackBelow(65),
        },
    ];
    for (m1, j1, m2, j2) in pairs {
        let r1 = Rule {
            mode: m1,
            join: j1,
            cards: cards.clone(),
        };
        let r2 = Rule {
            mode: m2,
            join: j2,
            cards: cards.iter().map(negate).collect(),
        };
        let p1 = Rule::parse(&r1.encode()).unwrap();
        let p2 = Rule::parse(&r2.encode()).unwrap();
        assert_eq!(p1, r1);
        assert_eq!(p2, r2);
        assert_eq!(
            p1.select(items.iter().copied()),
            p2.select(items.iter().copied())
        );
    }
}

#[test]
fn all_empty_rule_combinations_behave_consistently() {
    let items = catalog();
    let universe = unique_ids(&items);
    for text in ["white;all", "white;any"] {
        let rule = Rule::parse(text).unwrap();
        assert!(rule.select(items.iter().copied()).is_empty(), "{text}");
    }
    for text in ["black;all", "black;any"] {
        let rule = Rule::parse(text).unwrap();
        assert_eq!(rule.select(items.iter().copied()), universe, "{text}");
        assert!(rule.select(std::iter::empty()).is_empty(), "{text}");
    }
}

#[test]
fn condition_matching_and_stack_boundaries() {
    let items = catalog();
    let run = |text: &str| Rule::parse(text).unwrap().select(items.iter().copied());

    // Exact item match must not behave as substring match.
    assert_eq!(run("white;all;item=iron"), [30]);
    assert_eq!(run("white;all;key=iron"), [20, 30]);
    assert_eq!(run("white;all;tool"), [40]);
    assert_eq!(run("white;all;!tool;cat=tool"), Vec::<u32>::new());
    assert_eq!(run("white;all;food"), [10]);
    assert_eq!(run("white;all;cat=device"), [50]);

    // StackBelow is strictly less than the threshold.
    assert_eq!(run("white;all;stack<0"), Vec::<u32>::new());
    assert_eq!(run("white;all;stack<1"), [60]);
    assert_eq!(run("white;all;stack<8"), [40, 60]);
    assert_eq!(run("white;all;stack<9"), [40, 50, 60]);
    assert_eq!(run("white;all;stack<16"), [40, 50, 60]);
    assert_eq!(run("white;all;stack<17"), [10, 40, 50, 60]);
    assert_eq!(
        run(&format!("white;all;stack<{}", u32::MAX)),
        [10, 20, 30, 40, 50, 60]
    );
}

#[test]
fn select_sorts_deduplicates_and_is_order_independent() {
    let rule = Rule::parse("white;any;cat=material;cat=tool;food").unwrap();
    let base = catalog();
    let mut with_dups = base.clone();
    with_dups.push(base[0]);
    with_dups.push(base[1]);
    with_dups.push(base[3]);

    let mut reversed = with_dups.clone();
    reversed.reverse();

    let out_base = rule.select(base.into_iter());
    let out_dups = rule.select(with_dups.into_iter());
    let out_rev = rule.select(reversed.into_iter());

    assert_eq!(out_base, [10, 20, 40]);
    assert_eq!(out_dups, out_base);
    assert_eq!(out_rev, out_base);
}

#[test]
fn escaping_round_trips_literal_escape_sequences_and_matches() {
    let items = catalog();
    let rule = Rule {
        mode: Mode::White,
        join: Join::All,
        cards: vec![Card {
            not: false,
            cond: Cond::Name("铁锭;特%3B".into()),
        }],
    };
    let encoded = rule.encode();
    assert_eq!(encoded, "white;all;name=铁锭%3B特%253B");
    let decoded = Rule::parse(&encoded).unwrap();
    assert_eq!(decoded, rule);
    assert_eq!(decoded.encode(), encoded);
    assert_eq!(decoded.select(items.into_iter()), [20]);
}

#[test]
fn max_cards_and_max_text_exact_boundaries() {
    let exact_cards = format!("white;all{}", ";food".repeat(MAX_CARDS));
    let parsed_cards = Rule::parse(&exact_cards).unwrap();
    assert_eq!(parsed_cards.cards.len(), MAX_CARDS);
    assert_eq!(parsed_cards.encode(), exact_cards);

    let too_many_cards = format!("white;all{}", ";food".repeat(MAX_CARDS + 1));
    assert_eq!(Rule::parse(&too_many_cards), Err(ParseError::TooLong));

    let prefix = "white;all;name=";
    let exact_text = format!("{prefix}{}", "a".repeat(MAX_TEXT - prefix.len()));
    assert_eq!(exact_text.len(), MAX_TEXT);
    let parsed_text = Rule::parse(&exact_text).unwrap();
    assert_eq!(parsed_text.encode(), exact_text);

    let too_long_text = format!("{exact_text}a");
    assert_eq!(too_long_text.len(), MAX_TEXT + 1);
    assert_eq!(Rule::parse(&too_long_text), Err(ParseError::TooLong));
}

#[test]
fn invalid_inputs_and_script_prefix_are_rejected() {
    assert_eq!(SCRIPT_PREFIX, "lua:");
    assert_eq!(
        Rule::parse(&format!("{SCRIPT_PREFIX}return true")),
        Err(ParseError::BadHead)
    );
    for bad_head in [
        "",
        "white",
        "WHITE;all",
        "white;ALL",
        "invalid;all",
        "black;xor",
    ] {
        assert_eq!(
            Rule::parse(bad_head),
            Err(ParseError::BadHead),
            "{bad_head}"
        );
    }
    let bad_cards = [
        ("white;all;", 0),
        ("white;all;food;", 1),
        ("white;all;item=", 0),
        ("white;all;key=", 0),
        ("white;all;cat=", 0),
        ("white;all;name=", 0),
        ("white;all;stack<", 0),
        ("white;all;stack<-1", 0),
        ("white;all;stack<4294967296", 0),
        ("white;all;Food", 0),
        ("white;all;Tool", 0),
        ("white;all;food=1", 0),
        ("white;all;!tool=true", 0),
        ("white;all;!", 0),
        ("white;all;food;cat=ok;unknown", 2),
    ];
    for (text, idx) in bad_cards {
        assert_eq!(Rule::parse(text), Err(ParseError::BadCard(idx)), "{text}");
    }
}

#[test]
fn repeated_parse_encode_select_is_deterministic() {
    let items = catalog();
    let text = "black;any;item=edge_max;stack<1;name=特%253B;tool";
    let first = Rule::parse(text).unwrap();
    let first_sel = first.select(items.iter().copied());
    for _ in 0..8 {
        let again = Rule::parse(&first.encode()).unwrap();
        assert_eq!(again, first);
        assert_eq!(again.encode(), text);
        assert_eq!(again.select(items.iter().copied()), first_sel);
    }
    assert_eq!(first_sel, [10, 30, 50]);
}
