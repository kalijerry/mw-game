//! 熬釜站点的契约。期望值手算：基料 2 点、延时 1 点、增强与扩散各 2 点，容量 6 点；延时每个 ×2，增强每个 +1。

use mw_mod_magic::BrewCauldron;
use mw_runtime::sites::Site;

fn say(out: Vec<u8>) -> String {
    String::from_utf8(out).unwrap()
}

#[test]
fn recipe_points_and_potion_numbers() {
    let mut c = BrewCauldron::place(&[]).unwrap();
    assert!(c.edit("add", &["delay"]).is_err()); // 先放基料
    c.edit("base", &["swift"]).unwrap();
    assert!(c.edit("base", &["keen"]).is_err()); // 一锅一个
                                                 // 基料 2 + 延时 1 + 延时 1 + 增强 2 = 6，满。
    for m in ["delay", "delay", "boost"] {
        c.edit("add", &[m]).unwrap();
    }
    assert_eq!(c.view().used, 6);
    let before = c.clone();
    assert!(c.edit("add", &["delay"]).is_err());
    assert_eq!(c, before); // 超容量不改釜内状态
                           // 延时和增强混在一锅就熬坏了，只出一份浊液。
    assert_eq!(
        say(c.edit("finish", &[]).unwrap()),
        "base:brew_dregs 4 1 0 1"
    );
    assert_eq!(c.view().used, 0); // 出药清釜
    assert!(c.edit("finish", &[]).is_err()); // 没有基料不能出
}

#[test]
fn spread_makes_area_and_save_replays_the_same() {
    let mut c = BrewCauldron::place(&[]).unwrap();
    c.edit("base", &["deft"]).unwrap();
    c.edit("add", &["spread"]).unwrap();
    let back = BrewCauldron::decode(&c.encode()).unwrap();
    assert_eq!(back, c);
    assert_eq!(back.view().used, 4);
    assert_eq!(
        say(c.edit("finish", &[]).unwrap()),
        "base:potion_deft 1 0 1 1"
    );
    let bytes = back.encode();
    assert!(BrewCauldron::decode(&bytes[..bytes.len() - 1]).is_err());
    assert!(BrewCauldron::decode(&[1, 9, 0]).is_err()); // 基料编号无效
                                                        // 基料 2 点加 5 个延时 5 点超过容量 6：存档损坏，拒收。
    assert!(BrewCauldron::decode(&[1, 0, 5, 0, 0, 0, 0, 0]).is_err());
}

#[test]
fn dismantle_returns_what_was_put_in() {
    let mut c = BrewCauldron::place(&[]).unwrap();
    c.edit("base", &["hardy"]).unwrap();
    c.edit("add", &["boost"]).unwrap();
    c.edit("add", &["delay"]).unwrap();
    assert_eq!(
        say(c.dismantle(None).unwrap()),
        "items:base:brew_base_hardy,base:brew_mod_amplify,base:brew_mod_extend"
    );
}

#[test]
fn concentrate_gives_two_bottles_of_forage() {
    let mut c = BrewCauldron::place(&[]).unwrap();
    c.edit("base", &["forage"]).unwrap();
    c.edit("add", &["concentrate"]).unwrap();
    assert!(c.edit("add", &["concentrate"]).is_err()); // 只能加一份
    assert_eq!(c.view().fits, [2, 1, 1, 0]);
    assert_eq!(
        say(c.edit("finish", &[]).unwrap()),
        "base:potion_forage 1 0 0 2"
    );
    assert_eq!(c.view().ready, Some(("base:potion_forage", 2)));
}

/// 熬一锅并返回产物和瓶数。
fn brew(base: &str, mods: &[&str]) -> (String, u32) {
    let mut c = BrewCauldron::place(&[]).unwrap();
    c.edit("base", &[base]).unwrap();
    for m in mods {
        c.edit("add", &[m]).unwrap();
    }
    c.edit("finish", &[]).unwrap();
    let (id, n) = c.view().ready.unwrap();
    assert_eq!(BrewCauldron::decode(&c.encode()).unwrap(), c);
    (id.to_owned(), n)
}

#[test]
fn modifiers_pick_the_bottle_and_order_matters() {
    let is = |base, mods: &[&str], id: &str, n| assert_eq!(brew(base, mods), (id.into(), n));
    is("light", &["delay"], "base:potion_light_long", 1);
    is("light", &["delay", "delay"], "base:potion_light_long", 1);
    is("hardy", &["spread"], "base:potion_hardy_splash", 1);
    is("forage", &["boost"], "base:potion_forage_strong", 1);
    is(
        "swift",
        &["delay", "concentrate"],
        "base:potion_swift_long",
        2,
    );
    // 浓缩之后再加修饰、混两种、给水息加增强，都熬坏。
    is("swift", &["concentrate", "delay"], "base:brew_dregs", 1);
    is("light", &["delay", "spread"], "base:brew_dregs", 1);
    is("breath", &["boost"], "base:brew_dregs", 1);
    is("keen", &["delay"], "base:potion_keen", 1);
}
