//! 蜂箱站点页：两种蜂箱各自的状态行与按钮，按钮对应的命令能被站点接受。
use mw_packs::{describe_site, pack_sites, site_action};
use mw_runtime::{RawCmd, World, WorldConfig};

fn world() -> World {
    pack_sites().modules.build(WorldConfig::default()).unwrap()
}

fn run(w: &mut World, op: u64, text: &str) {
    let target = mw_mod_husbandry::APIARY_SITES_ID;
    w.submit(RawCmd {
        player: 1,
        op,
        expected_revision: w.revision(target).unwrap(),
        target: target.into(),
        payload: text.as_bytes().to_vec(),
    })
    .unwrap();
}

#[test]
fn both_hives_show_their_page_and_every_toggle_runs() {
    let mut w = world();
    run(&mut w, 1, "place 1 2 3 wood");
    run(&mut w, 2, "place 4 2 3 industrial");
    let mut op = 2;
    for (pos, kind, keys) in [
        (
            [1, 2, 3],
            "apiary_wood",
            ["hive_add_frame_life", "hive_remove_frame_life"],
        ),
        (
            [4, 2, 3],
            "apiary_industrial",
            ["hive_add_module_sieve", "hive_remove_module_sieve"],
        ),
    ] {
        assert_eq!(describe_site(&w, pos).unwrap().kind, kind);
        for key in keys {
            let a = site_action(&w, pos, key).unwrap_or_else(|| panic!("{kind} 缺按钮 {key}"));
            op += 1;
            let [x, y, z] = pos;
            run(
                &mut w,
                op,
                format!("{} {x} {y} {z} {}", a.op, a.args).trim_end(),
            );
        }
        assert!(
            site_action(&w, pos, keys[0]).is_some(),
            "装卸一轮后回到可装"
        );
    }
    assert!(describe_site(&w, [9, 9, 9]).is_none());
}
