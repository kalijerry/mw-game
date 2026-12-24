//! 并入管理器规则后的功能：维度、启用、颜色、图标、死亡点、队伍可见与家的回退存储。
use mw_items::tools_map_waypoints_later::WpColor;
use mw_mod_waypoints::{WaypointsSnapshot, BOOK_MAX, DEFAULT_DIM, HOME_MAX};

fn id_of(out: Vec<u8>) -> u32 {
    u32::from_le_bytes(out.try_into().unwrap())
}

fn names(s: &WaypointsSnapshot, player: u64, dim: &str) -> Vec<String> {
    s.entries(player, dim)
        .iter()
        .map(|e| e.wp.name.clone())
        .collect()
}

#[test]
fn names_are_unique_per_dimension_and_lists_are_filtered_by_it() {
    let mut s = WaypointsSnapshot::default();
    assert_eq!(id_of(s.apply(1, "@base-nether add 1 2 3 base").unwrap()), 1);
    assert_eq!(id_of(s.apply(1, "add 4 5 6 base").unwrap()), 2);
    // 同维度同名覆盖，另一个维度的同名不动。
    assert_eq!(id_of(s.apply(1, "@base-nether add 7 8 9 BASE").unwrap()), 3);
    assert_eq!(names(&s, 1, "base-nether"), ["BASE"]);
    assert_eq!(s.find(1, "base-nether", "base").unwrap().wp.pos, (7, 8, 9));
    assert_eq!(s.find(1, DEFAULT_DIM, "base").unwrap().wp.id, 2);
    assert!(s.find(1, "base-end", "base").is_none());
    // 按名删除只认当前维度。
    assert!(s.apply(1, "@base-end remove_name base").is_err());
    s.apply(1, "remove_name base").unwrap();
    assert_eq!(names(&s, 1, DEFAULT_DIM), Vec::<String>::new());
    assert_eq!(names(&s, 1, "base-nether"), ["BASE"]);
    assert!(s.apply(1, "@ add 0 0 0 x").is_err(), "空维度标识");
}

#[test]
fn death_marks_keep_the_latest_three_per_dimension_and_can_be_cleared() {
    let mut s = WaypointsSnapshot::default();
    s.apply(1, "add 0 0 0 家").unwrap();
    for i in 1..=4 {
        s.apply(1, &format!("death {i} 64 {i}")).unwrap();
    }
    s.apply(1, "@base-nether death 9 9 9").unwrap();
    // 第四次时先删最旧的“死亡点 1”，序号接着数。
    assert_eq!(
        names(&s, 1, DEFAULT_DIM),
        ["家", "死亡点 2", "死亡点 3", "死亡点 4"]
    );
    assert_eq!(names(&s, 1, "base-nether"), ["死亡点 1"]);
    let last = s.entries(1, DEFAULT_DIM)[3];
    assert_eq!(
        (last.wp.id, last.wp.pos, last.meta.death),
        (5, (4, 64, 4), true)
    );
    let cleared = s.apply(1, "clear_deaths").unwrap();
    assert_eq!(u32::from_le_bytes(cleared.try_into().unwrap()), 3);
    assert_eq!(names(&s, 1, DEFAULT_DIM), ["家"]);
    assert_eq!(names(&s, 1, "base-nether"), ["死亡点 1"]);
}

#[test]
fn enable_color_and_icon_are_validated_and_stored() {
    let mut s = WaypointsSnapshot::default();
    s.apply(1, "add 0 0 0 甲").unwrap();
    s.apply(1, "color 1 3").unwrap();
    s.apply(1, "icon 1 65535").unwrap();
    s.apply(1, "enable 1 0").unwrap();
    let m = s.entries(1, DEFAULT_DIM)[0].meta.clone();
    assert_eq!((m.color, m.icon, m.enabled), (WpColor::Green, 65535, false));
    assert!(s.apply(1, "color 1 8").is_err());
    assert!(s.apply(1, "icon 1 65536").is_err());
    assert!(s.apply(1, "enable 1 2").is_err());
    assert!(s.apply(1, "color 9 1").is_err(), "不存在的编号");
    assert!(s.apply(2, "color 1 1").is_err(), "别人的编号");
}

#[test]
fn team_entries_list_only_enabled_team_waypoints_of_the_given_mates() {
    let mut s = WaypointsSnapshot::default();
    for (p, name) in [(1, "a"), (2, "b"), (3, "c"), (3, "d")] {
        s.apply(p, &format!("add 0 0 0 {name}")).unwrap();
    }
    s.apply(1, "team 1 1").unwrap();
    s.apply(3, "team 1 1").unwrap();
    s.apply(3, "team 2 1").unwrap();
    s.apply(3, "enable 2 0").unwrap();
    let got: Vec<_> = s
        .team_entries(&[3, 1, 2], DEFAULT_DIM)
        .iter()
        .map(|(p, e)| (*p, e.wp.name.clone()))
        .collect();
    assert_eq!(got, [(1, "a".to_string()), (3, "c".to_string())]);
    assert!(s.team_entries(&[2], DEFAULT_DIM).is_empty());
    assert!(s.team_entries(&[1], "base-nether").is_empty());
}

#[test]
fn home_fallback_is_per_dimension_with_a_cap() {
    let mut s = WaypointsSnapshot::default();
    s.apply(1, "home 1 2 3").unwrap();
    s.apply(1, "@base-nether home 4 5 6").unwrap();
    assert_eq!(s.home(1, DEFAULT_DIM), Some((1, 2, 3)));
    assert_eq!(s.home(1, "base-nether"), Some((4, 5, 6)));
    assert_eq!(s.home(2, DEFAULT_DIM), None);
    s.apply(1, "home_clear").unwrap();
    assert_eq!(s.home(1, DEFAULT_DIM), None);
    // 已有 1 个（下界），再补到 HOME_MAX 个，第 HOME_MAX+1 个被拒，覆盖已有的不算新增。
    for i in 1..HOME_MAX {
        s.apply(1, &format!("@d{i} home 0 0 0")).unwrap();
    }
    assert!(s.apply(1, "@one-more home 0 0 0").is_err());
    s.apply(1, "@d1 home 7 7 7").unwrap();
    assert_eq!(s.home(1, "d1"), Some((7, 7, 7)));
}

#[test]
fn death_marks_count_against_the_cap_and_the_state_round_trips() {
    let mut s = WaypointsSnapshot::default();
    for i in 0..BOOK_MAX {
        s.apply(1, &format!("add {i} 0 0 p{i}")).unwrap();
    }
    assert!(s.apply(1, "death 0 0 0").is_err());
    s.apply(1, "remove 1").unwrap();
    s.apply(1, "death 5 6 7").unwrap();
    s.apply(1, "color 2 5").unwrap();
    s.apply(1, "team 2 1").unwrap();
    s.apply(1, "select 2").unwrap();
    s.apply(1, "home -1 -2 -3").unwrap();
    let bytes = s.save();
    let back = WaypointsSnapshot::open(Some(&bytes)).unwrap();
    assert_eq!(back.save(), bytes);
    assert_eq!(back.selected[&1], 2);
    assert_eq!(back.home(1, DEFAULT_DIM), Some((-1, -2, -3)));
    let e = back.entries(1, DEFAULT_DIM);
    assert_eq!((e[0].meta.color, e[0].wp.team), (WpColor::Blue, true));
    assert!(e.last().unwrap().meta.death);
    assert!(WaypointsSnapshot::open(Some(&bytes[..bytes.len() - 1])).is_err());
    let mut extra = bytes.clone();
    extra.push(0);
    assert!(WaypointsSnapshot::open(Some(&extra)).is_err());
    assert!(WaypointsSnapshot::open(None).unwrap().books.is_empty());
}

#[test]
fn worst_case_full_book_fits_inside_wire_limit() {
    use mw_mod_waypoints::{DIM_MAX, NAME_MAX};
    let mut s = WaypointsSnapshot::default();
    let long_name = "字".repeat(NAME_MAX - 4);
    let long_dim = "界".repeat(DIM_MAX);
    for i in 0..BOOK_MAX {
        s.apply(1, &format!("@{long_dim} add {i} 64 {i} {long_name}{i:04}"))
            .unwrap();
    }
    for i in 0..HOME_MAX {
        let hd = format!("{i:02}{}", "家".repeat(DIM_MAX - 2));
        s.apply(1, &format!("@{hd} home {i} 64 {i}")).unwrap();
    }
    let bytes = s.save();
    assert!(
        bytes.len() <= 256 * 1024,
        "worst-case book {} bytes exceeded 256 KiB wire cap",
        bytes.len()
    );
    assert_eq!(WaypointsSnapshot::open(Some(&bytes)).unwrap().save(), bytes);
}

#[test]
fn global_scope_round_trips_and_old_flags_default_to_global() {
    let mut s = WaypointsSnapshot::default();
    s.apply(1, "add 10 64 20 远点").unwrap();
    s.apply(1, "add 1 64 2 近点").unwrap();
    // 旧格式（flags 无 bit 4）默认全局，且重新保存字节不变。
    let old_bytes = s.save();
    let old_loaded = WaypointsSnapshot::open(Some(&old_bytes)).unwrap();
    assert!(old_loaded
        .entries(1, DEFAULT_DIM)
        .iter()
        .all(|e| e.meta.global));
    assert_eq!(old_loaded.save(), old_bytes);

    s.apply(1, "global 2 0").unwrap();
    s.apply(1, "global_name 0 远点").unwrap();
    assert!(s.entries(1, DEFAULT_DIM).iter().all(|e| !e.meta.global));
    s.apply(1, "global_name 1 远点").unwrap();
    let back = WaypointsSnapshot::open(Some(&s.save())).unwrap();
    let rows = back.entries(1, DEFAULT_DIM);
    assert!(rows[0].meta.global);
    assert!(!rows[1].meta.global);
}

#[test]
fn death_hist_demotes_old_deaths_and_respects_keep_flag() {
    let mut s = WaypointsSnapshot::default();
    s.apply(1, "add 0 64 0 家").unwrap();
    for i in 1..=4 {
        s.apply(1, &format!("death_hist {i} 64 {i} 1")).unwrap();
    }
    let rows = s.entries(1, DEFAULT_DIM);
    assert_eq!(rows.len(), 5);
    assert!(!rows[1].meta.death && rows[1].wp.name == "死亡点 1");
    assert!(!rows[2].meta.death && rows[2].wp.name == "死亡点 2");
    assert!(!rows[3].meta.death && rows[3].wp.name == "死亡点 3");
    assert!(rows[4].meta.death && rows[4].wp.name == "死亡点 4");

    // 改名后的旧死亡点已成为普通路标，关闭历史保留后不会被清理。
    s.apply(1, "rename_name 2 死亡点 1 旧战利品").unwrap();
    s.apply(1, "death_hist 9 64 9 0").unwrap();
    let names: Vec<_> = s
        .entries(1, DEFAULT_DIM)
        .iter()
        .map(|e| (e.wp.name.clone(), e.meta.death))
        .collect();
    assert_eq!(
        names,
        [
            ("家".to_owned(), false),
            ("旧战利品".to_owned(), false),
            ("死亡点 3".to_owned(), false),
            ("死亡点 4".to_owned(), false),
            ("死亡点 5".to_owned(), true),
        ]
    );
}

#[test]
fn group_trailer_is_backward_compatible_and_validates_entries() {
    let mut s = WaypointsSnapshot::default();
    s.apply(1, "add 10 64 20 铁矿").unwrap();
    s.apply(1, "add 1 64 2 主城").unwrap();
    // 未设置任何分组时，保存字节与旧格式完全一致，不含分组尾段。
    let ungrouped_bytes = s.save();
    assert!(!ungrouped_bytes.windows(4).any(|w| w == b"WPG1"));

    s.apply(1, "group 1 矿洞").unwrap();
    s.apply(1, "group_name 基地 主城").unwrap();
    assert!(s.apply(1, "group 1 太长".to_owned().as_str()).is_ok());
    assert!(s.apply(1, "group 1 矿洞").is_ok());
    assert!(s.apply(1, &format!("group 1 {}", "组".repeat(17))).is_err());

    let grouped_bytes = s.save();
    assert!(grouped_bytes.windows(4).any(|w| w == b"WPG1"));
    let back = WaypointsSnapshot::open(Some(&grouped_bytes)).unwrap();
    let rows = back.entries(1, DEFAULT_DIM);
    assert_eq!(rows[0].meta.group, "矿洞");
    assert_eq!(rows[1].meta.group, "基地");
    assert_eq!(back.save(), grouped_bytes);

    // 用 "-" 清除分组后，尾段自动消失并回到旧格式字节。
    s.apply(1, "group 1 -").unwrap();
    s.apply(1, "group_name - 主城").unwrap();
    assert_eq!(s.save(), ungrouped_bytes);

    // 非法尾段会被拒绝。
    let mut bad = grouped_bytes.clone();
    bad.push(0);
    assert!(WaypointsSnapshot::open(Some(&bad)).is_err());
    let mut bad_magic = ungrouped_bytes.clone();
    bad_magic.extend_from_slice(b"BAD1");
    assert!(WaypointsSnapshot::open(Some(&bad_magic)).is_err());
}

#[test]
fn worst_case_grouped_full_book_fits_inside_wire_limit() {
    use mw_mod_waypoints::{DIM_MAX, GROUP_MAX, NAME_MAX};
    let mut s = WaypointsSnapshot::default();
    let long_name = "字".repeat(NAME_MAX - 4);
    let long_dim = "界".repeat(DIM_MAX);
    let long_group = "组".repeat(GROUP_MAX);
    for i in 0..BOOK_MAX {
        s.apply(1, &format!("@{long_dim} add {i} 64 {i} {long_name}{i:04}"))
            .unwrap();
        s.apply(1, &format!("group {} {long_group}", i + 1))
            .unwrap();
    }
    for i in 0..HOME_MAX {
        let hd = format!("{i:02}{}", "家".repeat(DIM_MAX - 2));
        s.apply(1, &format!("@{hd} home {i} 64 {i}")).unwrap();
    }
    let bytes = s.save();
    assert!(
        bytes.len() <= 256 * 1024,
        "worst-case grouped book {} bytes exceeded 256 KiB wire cap",
        bytes.len()
    );
    assert_eq!(WaypointsSnapshot::open(Some(&bytes)).unwrap().save(), bytes);
}
