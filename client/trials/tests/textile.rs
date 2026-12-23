//! 织物装备场景进场后：缝纫台放布缝出外套；富集台从析谐炉取刚出矿晶。

mod served;

use served::{at, Served};

#[test]
fn cloth_becomes_a_jacket_and_ore_becomes_a_cluster() {
    let trial = Served::trial("textile");
    let sewing = at(3, 1, -4);
    let enrich = at(0, 1, -4);
    trial.feed(sewing, "cloth", 8);
    trial.command("base:sewing_site", "sew", sewing, "jacket 1");
    trial.feed(enrich, "iron_ore", 1);
    let ready = |p, item: &str| {
        let page = trial.page(p);
        page.actions
            .iter()
            .any(|a| mw_play::parse_take(&a.key).is_some_and(|t| t.0 == item))
    };
    for _ in 0..120 {
        trial.frames(5);
        if ready(sewing, "work_jacket_t1") && ready(enrich, "ore_cluster_iron") {
            break;
        }
    }
    let rows = |p| {
        let page = trial.page(p);
        format!("{:?}", (page.rows, page.actions))
    };
    assert!(ready(sewing, "work_jacket_t1"), "{}", rows(sewing));
    assert!(ready(enrich, "ore_cluster_iron"), "{}", rows(enrich));
}
