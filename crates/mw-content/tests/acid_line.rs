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
    ] {
        assert!(fluids.contains(f), "做不出 {f}");
    }
    for k in [
        "fertilizer",
        "nitro_compound",
        "tnt",
        "soda_ash",
        "oxidizer",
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
