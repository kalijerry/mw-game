//! 重核热线四种设备的页面：在做什么、差什么、下一台有多远，和选时长、选核素的按钮。

use super::{page as blank, text};
use crate::site_page::{SiteAction, SitePage, SiteValue};
use mw_decay::{Batch, Kind, Nuclide, Run, Thickness, PER_ITEM, UNIT};
use mw_mod_decay::{HotReading, HotWait, DEVICES, HOT_ITEMS, TARGET_ITEMS};

pub(in crate::site_page) fn is_block(block: &str) -> bool {
    DEVICES.iter().any(|(name, _)| *name == block)
}

fn kind(kind: Kind) -> &'static str {
    match kind {
        Kind::Target => "heavy_target_station",
        Kind::Splitter => "nuclide_splitter",
        Kind::Latch => "nuclide_latch",
        Kind::Fixer => "nuclide_fixer",
    }
}

fn state(wait: Option<HotWait>) -> &'static str {
    match wait {
        None => "running",
        Some(HotWait::OutputFull) => "hot_output_full",
        Some(HotWait::Beam) => "hot_beam",
        Some(HotWait::Target) => "hot_target",
        Some(HotWait::Ions) => "hot_ions",
        Some(HotWait::Neutrons) => "hot_neutrons",
        Some(HotWait::Power) => "hot_power",
        Some(HotWait::NoRoom) => "hot_no_room",
        Some(HotWait::Idle) => "idle",
    }
}

fn nuclide(n: Nuclide) -> &'static str {
    ["hot_fresh", "hot_passing", "hot_near"][n as usize]
}

/// 三种核素各剩几份；都没有就不列。
fn live(p: &mut SitePage, batch: &Batch) {
    for n in Nuclide::ALL {
        let left = batch.live[n as usize].div_ceil(UNIT);
        if left > 0 {
            text(p, nuclide(n), left.to_string());
        }
    }
}

fn button(key: String) -> SiteAction {
    SiteAction {
        key: key.into(),
        target: "".into(),
        op: "".into(),
        args: "".into(),
    }
}

/// 热线设备的页面。
pub fn hot_line_page(r: &HotReading) -> SitePage {
    let cell = &r.cell;
    let mut p = blank(kind(cell.kind), state(r.wait));
    if cell.left > 0 {
        text(&mut p, "hot_left", cell.left.to_string());
    }
    let mut all = cell.batch;
    all.add(cell.ready);
    all.add(cell.tray);
    live(&mut p, &all);
    match cell.kind {
        Kind::Target => {
            text(&mut p, "hot_run_secs", cell.run.secs().to_string());
            let need = cell.target.map(Thickness::coolers);
            let need = need.unwrap_or(Thickness::Thick.coolers());
            text(&mut p, "hot_coolers", format!("{} / {need}", r.coolers));
        }
        Kind::Splitter => p.rows.push((
            "hot_picking".into(),
            SiteValue::Key(nuclide(cell.pick).into()),
        )),
        Kind::Latch => {}
        Kind::Fixer => {
            let done = cell.island / UNIT;
            text(&mut p, "hot_island", format!("{done} / {PER_ITEM}"));
        }
    }
    for &(to, secs) in &r.next {
        let key = match to {
            Kind::Target | Kind::Splitter => "hot_to_splitter",
            Kind::Latch => "hot_to_latch",
            Kind::Fixer => "hot_to_fixer",
        };
        text(&mut p, key, secs.to_string());
    }
    if cell.kind != Kind::Fixer && r.next.is_empty() {
        p.rows
            .push(("hot_route".into(), SiteValue::Key("hot_unlinked".into())));
    }
    text(&mut p, "endgame_batches", cell.made.to_string());
    match cell.kind {
        Kind::Target => {
            let runs = Run::ALL.into_iter().enumerate();
            let others = runs.filter(|(_, run)| *run != cell.run);
            p.actions
                .extend(others.map(|(i, _)| button(format!("hot_run:{i}"))));
            for item in TARGET_ITEMS.iter().chain(&HOT_ITEMS[..1]) {
                p.add_put(item, 1);
            }
        }
        Kind::Splitter => {
            let picks = Nuclide::ALL.into_iter().enumerate();
            let others = picks.filter(|(_, n)| *n != cell.pick);
            p.actions
                .extend(others.map(|(i, _)| button(format!("hot_pick:{i}"))));
        }
        Kind::Latch => {}
        Kind::Fixer => p.add_put(HOT_ITEMS[1], 1),
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_decay::Cell;

    fn reading(kind: Kind, wait: Option<HotWait>) -> HotReading {
        HotReading {
            cell: Cell::new(kind),
            wait,
            beam: true,
            coolers: 4,
            next: Vec::new(),
        }
    }

    #[test]
    fn a_splitter_shows_its_charge_its_pick_and_the_way_on() {
        let mut r = reading(Kind::Splitter, None);
        r.cell.batch.live = [120 * UNIT, 0, 1];
        r.cell.left = 3;
        r.next = vec![(Kind::Fixer, 2), (Kind::Latch, 5)];
        let p = hot_line_page(&r);
        let of = |k: &str| p.rows.iter().find(|r| r.0 == k).map(|r| r.1.clone());
        let words = |s: &str| Some(SiteValue::Text(s.into()));
        assert_eq!(of("hot_left"), words("3"));
        assert_eq!(of("hot_fresh"), words("120"));
        assert_eq!(of("hot_passing"), None);
        assert_eq!(of("hot_near"), words("1"));
        assert_eq!(of("hot_picking"), Some(SiteValue::Key("hot_fresh".into())));
        assert_eq!(of("hot_to_fixer"), words("2"));
        assert_eq!(of("hot_to_latch"), words("5"));
        assert_eq!(of("hot_route"), None);
        let keys: Vec<_> = p.actions.iter().map(|a| a.key.as_ref()).collect();
        assert_eq!(keys, ["hot_pick:1", "hot_pick:2"]);
    }

    /// 手持右键和窗口都按页面上的投料按钮认料，少一样就放不进去。
    #[test]
    fn everything_a_device_eats_has_a_button() {
        let puts = |kind| {
            let p = hot_line_page(&reading(kind, None));
            let keys = p.actions.iter();
            let puts = keys.filter_map(|a| crate::parse_put(&a.key));
            puts.map(|(k, _)| k.to_owned()).collect::<Vec<_>>()
        };
        let [thin, medium, thick] = TARGET_ITEMS;
        assert_eq!(
            puts(Kind::Target),
            [thin, medium, thick, "light_ion_ampoule"]
        );
        assert_eq!(puts(Kind::Fixer), ["neutron_capsule"]);
        assert!(puts(Kind::Splitter).is_empty() && puts(Kind::Latch).is_empty());
    }

    /// 每种状态、行和按钮在两份语言表里都有字，否则窗口只显示键名。
    #[test]
    fn every_state_row_and_button_has_words() {
        let waits = [
            HotWait::OutputFull,
            HotWait::Beam,
            HotWait::Target,
            HotWait::Ions,
            HotWait::Neutrons,
            HotWait::Power,
            HotWait::NoRoom,
            HotWait::Idle,
        ];
        let mut all: Vec<_> = waits.map(|w| reading(Kind::Target, Some(w))).into();
        for (_, kind) in DEVICES {
            let mut r = reading(kind, None);
            all.push(r.clone());
            r.cell.left = 1;
            r.cell.batch.live = [UNIT; 3];
            r.next = vec![(Kind::Splitter, 1), (Kind::Latch, 1), (Kind::Fixer, 1)];
            all.push(r);
        }
        for lang in [
            include_str!("../../../../../assets/packs/default/lang/zh_cn.txt"),
            include_str!("../../../../../assets/packs/default/lang/en_us.txt"),
        ] {
            let has = |key: String| {
                let line = format!("{key} = ");
                assert!(lang.lines().any(|l| l.starts_with(&line)), "缺 {line}");
            };
            (0..3).for_each(|n| has(format!("ui.site.act.hot_run:{n}")));
            (0..3).for_each(|n| has(format!("ui.site.act.hot_pick:{n}")));
            for p in all.iter().map(hot_line_page) {
                has(format!("ui.site.title.{}", p.kind));
                for (key, value) in &p.rows {
                    has(format!("ui.site.row.{key}"));
                    if let SiteValue::Key(word) = value {
                        has(format!("ui.site.value.{word}"));
                    }
                }
            }
        }
    }
}
