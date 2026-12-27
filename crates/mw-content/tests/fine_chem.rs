//! 精细化工第一批：苯经硝化、分离、还原、磺化、偶合到染料。期望由规则独立写出。
//! 苯来自原油裂解，塔上的配方不进本包的可达性，这里核对链条前后接得上。

/// 每一步的主产物都是下一步的进料，四种颜色各有一步偶合。
#[test]
fn benzene_reaches_four_dyes_step_by_step() {
    let book = mw_content::station_book().unwrap();
    let makes = |input: &str, out: &str| {
        book.fluids().iter().any(|r| {
            r.fluids_in.iter().any(|(f, _)| f == input)
                && (r.fluids_out.iter().any(|(f, _)| f == out)
                    || r.items_out.iter().any(|(k, _)| k == out))
        })
    };
    for (from, to) in [
        ("benzene", "nitration_mix"),
        ("nitration_mix", "nitrobenzene"),
        ("nitrobenzene", "aniline"),
        ("aniline", "sulfonated_liquor"),
        ("aniline", "dye_yellow"),
        ("sulfonated_liquor", "dye_red"),
        ("sulfonated_liquor", "dye_orange"),
        ("aniline", "dye_blue"),
        ("solvent", "paint_base"),
        ("paint_base", "paint_white"),
        ("paint_base", "paint_red"),
    ] {
        assert!(makes(from, to), "{from} 做不出 {to}");
    }
}

/// 分离硝化液时废酸一并出来，得有地方接。
#[test]
fn splitting_the_nitration_mix_returns_spent_acid() {
    let book = mw_content::station_book().unwrap();
    let split = (book.fluids().iter())
        .find(|r| r.fluids_out.iter().any(|(f, _)| f == "nitrobenzene"))
        .unwrap();
    assert!(split.fluids_out.iter().any(|(f, _)| f == "spent_acid"));
}

/// 染料偶合和涂料调色会在釜里留残料：表里写了清洗时间，且是主步骤的两倍。
#[test]
fn dye_coupling_asks_for_a_wash_between_colors() {
    let text = include_str!("../data/topics/fine_chem.json");
    let data: serde_json::Value = serde_json::from_str(text).unwrap();
    let washed: Vec<(&str, u64, u64)> = data["fluid_recipes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["flush_ms"].is_u64())
        .map(|r| {
            let ms = |k: &str| r[k].as_u64().unwrap();
            (r["key"].as_str().unwrap(), ms("time_ms"), ms("flush_ms"))
        })
        .collect();
    assert_eq!(washed.len(), 10, "四种染料加六色涂料");
    for (key, time, flush) in washed {
        assert_eq!(flush, time * 2, "{key}");
    }
}

/// 清洗表确实装到了化工控制器上。
#[test]
fn chem_controllers_get_the_wash_table() {
    use mw_world::{BlockDef, BlockRegistry, Registry};
    let mut reg = Registry::new();
    let mut stone = BlockDef::solid("base:stone", 1);
    stone.textures = [1, 1, 2, 3, 1, 1];
    reg.register(stone).unwrap();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    let (items, recipes) = mw_content::default_items().unwrap();
    let content = mw_content::Content::load_shell_chem(&items, &recipes, &reg).unwrap();
    let kettle = reg.lookup("base:chem_controller_t3").unwrap();
    assert_eq!(content.flush_for(kettle).map(|f| f.len()), Some(10));
}
