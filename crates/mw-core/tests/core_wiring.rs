//! Cross-module wiring integration tests for `mw_core`:
//! canonical `names`, `i18n` localization, and root production data types.
#![forbid(unsafe_code)]

use std::collections::BTreeSet;

use mw_core::i18n::{LangTable, Locale, Localizer, TextMsg, DEFAULT_LOCALE};
use mw_core::names::{bare_name, closest, find, search, standard_name, Named, DEFAULT_NAMESPACE};
use mw_core::{Delivery, Order, PowerCommand, Recipe, Snapshot};

fn sample_localizer() -> (Locale, Locale, Localizer) {
    let zh = Locale::parse(DEFAULT_LOCALE).expect("default locale");
    let en = Locale::parse("en_us").expect("en_us locale");
    let zh_table = LangTable::from_text(
        "item.gear = 齿轮\nitem.plate = 铁板\nitem.bolt = 螺栓\n\
         msg.order = 订单 {units} 件，每批 {batch} 件，耗时 {ms} 毫秒\n\
         msg.power = 供电#{seq} @{at_ms}: {powered}\n\
         msg.delivery_at = 预计交付 @{at_ms}（已交 {delivered}/{pressed}）\n\
         msg.delivery_off = 压机断电（已交 {delivered}/{pressed}）\n",
    )
    .expect("valid zh table");
    let en_table = LangTable::from_text(
        "item.gear = Cogwheel\nitem.plate = Plate\n\
         msg.order = Order {units} units, batch {batch}, press {ms} ms\n\
         msg.power = Power#{seq} @{at_ms}: {powered}\n\
         msg.delivery_at = ETA @{at_ms} ({delivered}/{pressed})\n\
         msg.delivery_off = Press off ({delivered}/{pressed})\n",
    )
    .expect("valid en table");
    let mut loc = Localizer::new(en.clone(), zh.clone());
    loc.load_layer(&zh, &zh_table);
    loc.load_layer(&en, &en_table);
    (zh, en, loc)
}

fn build_named(loc: &Localizer) -> Vec<Named> {
    vec![
        Named::new("gear", loc.tr_peek("item.gear")),
        Named::new("Base:Plate", loc.tr_peek("item.plate")),
        Named::new("bolt", loc.tr_peek("item.bolt")),
    ]
}

fn ids(found: Vec<&Named>) -> Vec<&str> {
    found.into_iter().map(|n| n.id.as_str()).collect()
}

#[test]
fn names_and_localizer_wire_across_locale_switch() {
    let (zh, en, mut loc) = sample_localizer();
    assert_eq!(loc.locale(), &en);

    let en_items = build_named(&loc);
    assert_eq!(find(&en_items, "GEAR").unwrap().id, "base:gear");
    assert_eq!(find(&en_items, "base:plate").unwrap().label, "Plate");
    assert_eq!(find(&en_items, "Cogwheel").unwrap().id, "base:gear");
    // Missing from en_us falls back to zh_cn label without recording a miss.
    assert_eq!(find(&en_items, "螺栓").unwrap().id, "base:bolt");
    assert!(loc.missing_keys().is_empty());

    loc.set_locale(zh);
    let zh_items = build_named(&loc);
    assert_eq!(find(&zh_items, "齿轮").unwrap().id, "base:gear");
    assert!(find(&zh_items, "Cogwheel").is_none());
    assert_eq!(find(&zh_items, "GEAR").unwrap().id, "base:gear");
    assert_eq!(ids(search(&zh_items, "铁", 5)), ["base:plate"]);
    assert!(loc.missing_keys().is_empty());
}

#[test]
fn names_namespace_normalization_and_idempotence() {
    assert_eq!(DEFAULT_NAMESPACE, "base");
    for raw in ["gear", "GEAR", "  Base:Gear  ", "base:gear"] {
        assert_eq!(bare_name(raw), "gear", "{raw}");
        let std_name = standard_name(raw);
        assert_eq!(std_name, "base:gear", "{raw}");
        assert_eq!(standard_name(&std_name), std_name, "idempotent: {raw}");
    }
    assert_eq!(bare_name("  Mod_A:Gear_Box "), "mod_a:gear_box");
    assert_eq!(standard_name("  Mod_A:Gear_Box "), "mod_a:gear_box");
    assert_eq!(bare_name("   "), "");
    assert_eq!(bare_name("base:"), "");

    let items = [Named::new("gear", "Gear")];
    assert!(find(&items, "mod_a:gear").is_none());
    for blank in ["", "   ", "base:"] {
        assert!(search(&items, blank, 5).is_empty(), "{blank:?}");
    }
}

#[test]
fn names_find_prefers_id_over_label_and_search_ranks_deterministically() {
    let mut list_a = vec![
        Named::new("x_iron_block", "Iron Block"),
        Named::new("iron", "Metal"),
        Named::new("other", "iron"),
        Named::new("iron_rod", "Rod"),
        Named::new("iron_bar", "Bar"),
    ];
    let expected = [
        "base:iron",
        "base:other",
        "base:iron_bar",
        "base:iron_rod",
        "base:x_iron_block",
    ];
    assert_eq!(find(&list_a, "iron").unwrap().id, "base:iron");
    assert_eq!(ids(search(&list_a, "iron", 10)), expected);
    list_a.reverse();
    assert_eq!(find(&list_a, "iron").unwrap().id, "base:iron");
    assert_eq!(ids(search(&list_a, "iron", 10)), expected);
    assert_eq!(ids(search(&list_a, "iron", 2)), &expected[..2]);
    assert!(search(&list_a, "iron", 0).is_empty());
}

#[test]
fn names_closest_handles_typos_empty_labels_and_bounds() {
    let mut list_a = vec![
        Named::new("gear", "Gear"),
        Named::new("plate", ""),
        Named::new("bolt", "Bolt"),
        Named::new("coil", "Coil"),
    ];
    assert_eq!(ids(closest(&list_a, "gea", 5)), ["base:gear"]);
    assert_eq!(ids(closest(&list_a, "geer", 5)), ["base:gear"]);
    list_a.reverse();
    assert_eq!(ids(closest(&list_a, "geer", 5)), ["base:gear"]);
    // 4-char transposition needs 2 edits (exceeds allowed=1); 5-char allows 2 edits.
    assert!(closest(&list_a, "grea", 5).is_empty());
    assert_eq!(ids(closest(&list_a, "base:pltae", 5)), ["base:plate"]);
    assert!(closest(&list_a, "geer", 0).is_empty());
    for miss in ["q", "zzzzzz", "", "base:"] {
        assert!(closest(&list_a, miss, 5).is_empty(), "{miss:?}");
    }
    assert!(closest(&[], "gear", 5).is_empty());
}

#[test]
fn lang_table_merge_crlf_line_errors_and_allowed_key_chars() {
    let src =
        "# comment\r\n\r\na_b.c:d-0 = value=with=eq\r\nk.empty = \r\nk.esc = a\\nb\\tc\\r\\\\\r\n";
    let mut base = LangTable::from_text(src).expect("valid crlf table");
    assert_eq!(base.len(), 3);
    assert_eq!(base.get("a_b.c:d-0"), Some("value=with=eq"));
    assert_eq!(base.get("k.empty"), Some(""));
    assert_eq!(base.get("k.esc"), Some("a\nb\tc\r\\"));
    base.merge(&LangTable::new());
    assert_eq!(base.len(), 3);
    let overlay = LangTable::from_text("k.empty = filled\nk.new = added\n").expect("overlay");
    base.merge(&overlay);
    assert_eq!(base.len(), 4);
    assert_eq!(base.get("k.empty"), Some("filled"));
    assert_eq!(base.get("k.new"), Some("added"));
    assert_eq!(base.get("a_b.c:d-0"), Some("value=with=eq"));
    for bad in [
        "ok = 1\nno_equals",
        "ok = 1\nBAD = 2",
        "ok = 1\nok = 2",
        "ok = 1\nbad = \\x",
        "ok = 1\nbad = \\",
    ] {
        let err = LangTable::from_text(bad).expect_err(bad);
        assert!(err.contains("line 2"), "err={err}");
    }
}

#[test]
fn locale_ordering_and_localizer_missing_tracking_invariants() {
    let a = Locale::parse(" EN_US ").unwrap();
    let b = Locale::parse("en_us").unwrap();
    let c = Locale::parse("zh_cn").unwrap();
    assert_eq!(a, b);
    assert!(a < c);
    let set: BTreeSet<Locale> = [c, a.clone(), b].into_iter().collect();
    assert_eq!(set.len(), 2);

    let mut loc = Localizer::new(a.clone(), a.clone());
    loc.load_layer(&a, &LangTable::from_text("k.ok = yes").unwrap());
    assert_eq!(loc.tr("k.ok"), "yes");
    assert_eq!(loc.tr_peek("k.miss"), "k.miss");
    assert_eq!(loc.tr_args("k.miss", &[("x", "1")]), "k.miss");
    assert!(loc.missing_keys().is_empty());
    assert_eq!(loc.tr("k.miss"), "k.miss");
    assert_eq!(loc.tr("k.miss"), "k.miss");
    assert_eq!(loc.missing_keys().len(), 1);
    assert!(loc.missing_keys().contains("k.miss"));
    loc.clear_missing();
    assert!(loc.missing_keys().is_empty());
}

#[test]
fn interpolation_edge_cases_and_text_msg_order() {
    let en = Locale::parse("en_us").unwrap();
    let table = LangTable::from_text(
        "m.mix = {0}:{name}:{1}:{9}:{missing}:{}:{open\n\
         m.nest = {{0}}:{pre{name}}\n\
         m.nodup = {a}|{b}\n",
    )
    .unwrap();
    let mut loc = Localizer::new(en.clone(), en.clone());
    loc.load_layer(&en, &table);

    let msg = TextMsg::new("m.mix")
        .with_arg("first", "zero")
        .with_arg("name", "alice");
    assert_eq!(
        loc.format_msg(&msg),
        "zero:alice:alice:{9}:{missing}:{}:{open"
    );
    assert_eq!(loc.tr_args("m.nest", &[("name", "ok")]), "{ok}:{preok}");
    assert_eq!(
        loc.tr_args("m.nodup", &[("a", "{b}"), ("b", "END")]),
        "{b}|END"
    );
}

#[test]
fn core_order_recipe_snapshot_and_i18n_formatting_wiring() {
    let recipe = Recipe {
        press_batch_ms: 1_200,
        transport_ms: 500,
        assembly_batch_ms: 800,
    };
    let order = Order {
        units: u64::MAX,
        batch_units: 10,
    };
    let cmd = PowerCommand {
        at_ms: 1_000,
        seq: 0,
        powered: false,
    };
    let snap_at = Snapshot {
        at_ms: 2_500,
        pressing: 10,
        press_progress_ms: 300,
        press_powered: true,
        pressed: 40,
        in_transit: 10,
        waiting: 5,
        assembling: 5,
        delivered: 20,
        delivery: Delivery::At(9_900),
    };
    let snap_off = Snapshot {
        press_powered: false,
        delivery: Delivery::PressPowerOff,
        ..snap_at
    };
    assert_eq!(
        snap_at.pressed,
        snap_at.in_transit + snap_at.waiting + snap_at.assembling + snap_at.delivered
    );
    assert_eq!(snap_at, snap_at);
    assert_ne!(snap_at.delivery, snap_off.delivery);

    let (zh, _en, mut loc) = sample_localizer();
    let order_msg = TextMsg::new("msg.order")
        .with_arg("units", order.units.to_string())
        .with_arg("batch", order.batch_units.to_string())
        .with_arg("ms", recipe.press_batch_ms.to_string());
    let power_msg = TextMsg::new("msg.power")
        .with_arg("seq", cmd.seq.to_string())
        .with_arg("at_ms", cmd.at_ms.to_string())
        .with_arg("powered", cmd.powered.to_string());
    let dmsg = |s: Snapshot| {
        let key = match s.delivery {
            Delivery::At(_) => "msg.delivery_at",
            Delivery::PressPowerOff => "msg.delivery_off",
        };
        let mut m = TextMsg::new(key)
            .with_arg("delivered", s.delivered.to_string())
            .with_arg("pressed", s.pressed.to_string());
        if let Delivery::At(at_ms) = s.delivery {
            m = m.with_arg("at_ms", at_ms.to_string());
        }
        m
    };

    let max = u64::MAX.to_string();
    assert_eq!(
        loc.format_msg(&order_msg),
        format!("Order {max} units, batch 10, press 1200 ms")
    );
    assert_eq!(loc.format_msg(&power_msg), "Power#0 @1000: false");
    assert_eq!(loc.format_msg(&dmsg(snap_at)), "ETA @9900 (20/40)");
    assert_eq!(loc.format_msg(&dmsg(snap_off)), "Press off (20/40)");

    loc.set_locale(zh);
    assert_eq!(
        loc.format_msg(&order_msg),
        format!("订单 {max} 件，每批 10 件，耗时 1200 毫秒")
    );
    assert_eq!(
        loc.format_msg(&dmsg(snap_at)),
        "预计交付 @9900（已交 20/40）"
    );
    assert_eq!(loc.format_msg(&dmsg(snap_off)), "压机断电（已交 20/40）");
}
