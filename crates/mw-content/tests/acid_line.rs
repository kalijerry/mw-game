//! 酸、碱、氨与硝酸：从世界里的原料走得到每一种成品，早期工序不依赖酸。

use mw_content::survival::{reachable_with_fluids, RAW};

#[test]
fn every_acid_chain_product_is_reachable_from_world_materials() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let raw = RAW.split_whitespace();
    let (have, fluids) = reachable_with_fluids(&items, &recipes, raw, |_| true).unwrap();
    for f in [
        "sulfur_dioxide",
        "sulfuric_acid",
        "ammonia",
        "nitric_acid",
        "spent_acid",
        "hydrochloric_acid",
        "syngas",
        "shifted_gas",
        "ammonium_liquor",
        "lime_milk",
        "converter_gas",
        "persulfate_liquor",
    ] {
        assert!(fluids.contains(f), "做不出 {f}");
    }
    for k in [
        "fertilizer",
        "nitro_compound",
        "tnt",
        "soda_ash",
        "oxidizer",
        "lye",
    ] {
        assert!(have.contains(k), "做不出 {k}");
    }
}

#[test]
fn without_the_chemical_reactor_there_is_no_acid() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let raw = RAW.split_whitespace();
    let not_reactor = |s: &str| s != "chem_controller";
    let (have, fluids) = reachable_with_fluids(&items, &recipes, raw, not_reactor).unwrap();
    for f in ["sulfuric_acid", "ammonia", "nitric_acid"] {
        assert!(!fluids.contains(f), "{f} 不该有别的来路");
    }
    assert!(!have.contains("nitro_compound"));
}

/// 电气时代（四档）以前不通电也得能走，三档及以下的工序不许吃酸，免得和供电互相卡住。
/// 制酸用的化工控制器本身除外；只进不出的废料处理工序不算吃酸。
#[test]
fn no_machine_before_tier_four_drinks_acid() {
    let book = mw_content::station_book().unwrap();
    for r in book.fluids() {
        let acid = r.fluids_in.iter().any(|(f, _)| f.ends_with("_acid"));
        let disposal = r.fluids_out.is_empty() && r.items_out.is_empty();
        if !acid || disposal || r.station == "chem_controller" {
            continue;
        }
        let tier = r
            .station
            .rsplit_once("_t")
            .and_then(|(_, t)| t.parse::<u8>().ok());
        assert!(tier.is_some_and(|t| t >= 4), "{} 在四档以前吃酸", r.station);
    }
}

/// 升压回路不吃催化剂，但要四档控制器，耗电总量也更高。
#[test]
fn the_pressure_loop_trades_catalyst_for_tier_and_power() {
    let book = mw_content::station_book().unwrap();
    let ammonia: Vec<_> = (book.fluids().iter())
        .filter(|r| r.fluids_out.iter().any(|(f, _)| f == "ammonia"))
        // 母液回收是把循环里的氨要回来，不算新合成。
        .filter(|r| r.fluids_in.iter().all(|(f, _)| f != "ammonium_liquor"))
        // 焦炉煤气洗涤只是顺带回收一点氨，不算合成做法。
        .filter(|r| r.station != "gas_scrubber")
        .collect();
    let [plain, looped] = ammonia[..] else {
        panic!("氨应有催化与升压两种做法");
    };
    assert!(!plain.items_in.is_empty() && looped.items_in.is_empty());
    assert_eq!(looped.min_tier, 4);
    assert!(looped.energy > plain.energy);
}

/// 吸收塔用更少的氨出同样多的硝酸，代价是多耗氧，且要四档控制器。
#[test]
fn the_absorption_tower_saves_ammonia_and_spends_oxygen() {
    let book = mw_content::station_book().unwrap();
    let nitric: Vec<_> = (book.fluids().iter())
        .filter(|r| r.fluids_out.iter().any(|(f, _)| f == "nitric_acid"))
        .collect();
    let [plain, tower] = nitric[..] else {
        panic!("硝酸应有直接氧化与吸收塔两种做法");
    };
    let ml = |r: &mw_items::FluidRecipe, key: &str| {
        r.fluids_in
            .iter()
            .find(|(f, _)| f == key)
            .map_or(0, |i| i.1)
    };
    assert_eq!(tower.min_tier, 4);
    assert!(ml(tower, "ammonia") < ml(plain, "ammonia"));
    assert!(ml(tower, "oxygen") >= ml(plain, "oxygen"));
    assert_eq!(tower.fluids_out, plain.fluids_out);
}

/// 硫化精矿在化工控制器里焙烧，焙砂和烟气一起出，烟气就是制酸要的二氧化硫。
#[test]
fn roasting_concentrate_in_the_reactor_captures_the_flue_gas() {
    let book = mw_content::station_book().unwrap();
    let flue: Vec<_> = (book.fluids().iter())
        .filter(|r| r.items_out.iter().any(|(k, _)| k.starts_with("roasted_")))
        .collect();
    assert_eq!(flue.len(), 4);
    for r in flue {
        assert_eq!(r.station, "chem_controller");
        assert_eq!(r.fluids_out, [("sulfur_dioxide".to_owned(), 1000)]);
    }
}

/// 氨碱法出碱不带氯：母液回收要不回全部的氨，循环里得不断补一点。
#[test]
fn the_soda_route_makes_no_chlorine_and_loses_some_ammonia() {
    let book = mw_content::station_book().unwrap();
    let ml =
        |list: &[(String, u32)], key: &str| list.iter().find(|(f, _)| f == key).map_or(0, |i| i.1);
    let with_input = |key: &str| {
        (book.fluids().iter())
            .find(|r| r.station == "chem_controller" && ml(&r.fluids_in, key) > 0)
            .unwrap()
    };
    let carbonate = with_input("brine");
    let recover = with_input("ammonium_liquor");
    assert_eq!(ml(&carbonate.fluids_out, "chlorine"), 0);
    assert!(ml(&recover.fluids_out, "ammonia") < ml(&carbonate.fluids_in, "ammonia"));
}

/// 两转两吸：第一道少投二氧化硫，吸收塔把没转化的部分送回去，酸一样多。
#[test]
fn double_absorption_returns_sulfur_dioxide_from_the_tower() {
    let book = mw_content::station_book().unwrap();
    let find = |input: &str| {
        (book.fluids().iter())
            .find(|r| !r.fluids_out.is_empty() && r.fluids_in.iter().any(|(f, _)| f == input))
            .unwrap()
    };
    let tower = find("converter_gas");
    let outs: Vec<_> = tower
        .fluids_out
        .iter()
        .map(|(f, a)| (f.as_str(), *a))
        .collect();
    assert_eq!(outs, [("sulfuric_acid", 4000), ("sulfur_dioxide", 400)]);
}

/// 氯乙烯路线的乙烯来自油井的原油，本包的可达性不算油井；从有原油起，一路要能到塑料板。
#[test]
fn chlorine_ends_up_in_plastic_and_half_comes_back_as_hydrogen_chloride() {
    let book = mw_content::station_book().unwrap();
    let takes = |key: &str| {
        (book.fluids().iter())
            .find(|r| r.fluids_in.iter().any(|(f, _)| f == key) && !r.station.contains("flare"))
            .filter(|r| !r.fluids_out.is_empty() || !r.items_out.is_empty())
    };
    let crack = takes("dichloroethane").unwrap();
    assert!(crack
        .fluids_out
        .iter()
        .any(|(f, _)| f == "hydrogen_chloride"));
    let cast = takes("vinyl_chloride").unwrap();
    assert!(cast.items_out.iter().any(|(k, _)| k == "plate_plastic"));
}

/// 锌焙砂酸浸再电积比直接熔炼多一锭，酸回八成；镍阳极电解另得铂族线要的阳极泥。
#[test]
fn electrowinning_and_refining_close_their_loops() {
    let book = mw_content::station_book().unwrap();
    let making = |key: &str| {
        (book.fluids().iter())
            .find(|r| r.items_out.iter().any(|(k, _)| k == key))
            .unwrap()
    };
    let win = (book.fluids().iter())
        .find(|r| r.fluids_in.iter().any(|(f, _)| f == "zinc_sulfate"))
        .unwrap();
    assert_eq!(win.station, "electrolyzer_t3");
    assert_eq!(win.items_out, [("ingot_zinc".to_owned(), 6)]);
    assert_eq!(win.fluids_out, [("sulfuric_acid".to_owned(), 800)]);
    assert!(making("lead_slime")
        .items_out
        .contains(&("ingot_lead".to_owned(), 10)));
    assert_eq!(making("powder_gold").station, "chem_controller");
}

/// 塔的工位名和控制器物品名不同，本包的可达性不跑塔上的配方；这里核对过硫酸液做得出、塔造得出。
/// 双氧水绕一圈：电解硫酸出过硫酸液，水解塔出双氧水并把大部分硫酸送回去，回不全要补。
#[test]
fn the_peroxide_loop_returns_most_of_the_acid() {
    let book = mw_content::station_book().unwrap();
    let find = |input: &str| {
        (book.fluids().iter())
            .find(|r| r.fluids_in.iter().any(|(f, _)| f == input) && r.fluids_out.len() == 2)
            .unwrap()
    };
    let (items, recipes) = mw_content::default_items().unwrap();
    let raw = RAW.split_whitespace();
    let (have, fluids) = reachable_with_fluids(&items, &recipes, raw, |_| true).unwrap();
    assert!(fluids.contains("persulfate_liquor") && have.contains("tower_controller_t3"));
    let cell = find("sulfuric_acid");
    let tower = find("persulfate_liquor");
    let ml =
        |list: &[(String, u32)], key: &str| list.iter().find(|(f, _)| f == key).map_or(0, |i| i.1);
    let back = ml(&tower.fluids_out, "sulfuric_acid");
    assert!(back > 0 && back < ml(&cell.fluids_in, "sulfuric_acid"));
}

/// 制磷酸用骨粉，骨头来自动物掉落，本包的原料名单没有它；给上骨头后整条磷肥线走得通。
#[test]
fn bones_open_the_phosphate_line() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let raw = RAW.split_whitespace().chain(["bone"]);
    let (have, fluids) = reachable_with_fluids(&items, &recipes, raw, |_| true).unwrap();
    assert!(fluids.contains("phosphoric_acid"));
    for k in ["gypsum", "fertilizer_rich", "lime_plaster_wall"] {
        assert!(have.contains(k), "做不出 {k}");
    }
}
