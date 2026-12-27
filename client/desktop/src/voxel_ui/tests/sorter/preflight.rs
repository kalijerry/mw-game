//! 真实窗口传回多行规则。旧档能放下的脚本不一定能原样重新发给宿主。

use super::*;
use mw_play::rule_item;

fn script(size: usize) -> String {
    let mut source = "function accept(item) return true end\n-- 铜".to_owned();
    source.push_str(&" ".repeat(size - source.len()));
    assert_eq!(source.len(), size);
    format!("lua:{source}")
}

#[test]
fn old_scripts_can_be_opened_without_resubmitting_them() {
    let mut game = crate::test_world::standing();
    let at = t_junction(&mut game);
    let mut vui = VoxelUi::new(&game).unwrap();
    vui.local.online = true;
    let coal = vui.ui.items().id("coal").unwrap();
    let entry = script(4096);
    let exit = script(4046);
    let window = PipeWindow {
        rev: 4,
        lines: vec![
            "filter:".to_owned(),
            rule_item(None, &entry),
            rule_item(Some(0), &exit),
        ],
    }
    .encode();
    for (row, original) in [(0, &entry), (1, &exit)] {
        vui.adopt_remote_machine(&game, at, &window, true).unwrap();
        let choice = ListChoice {
            rows: vec![vec![], vec![], vec![coal]],
            rules: vec![Some(entry.clone()), Some(exit.clone()), None],
            code: Some(row),
        };
        vui.apply_lists(&mut game, choice);
        let cmds = vui.take_machine_cmds();
        assert_eq!(cmds.len(), 1);
        assert_eq!(cmds[0].item, "list:1:coal");
        assert_eq!(vui.script.text, original.strip_prefix("lua:").unwrap());
        assert_eq!(
            vui.script.target,
            Some((at, if row == 0 { None } else { Some(0) }))
        );

        // 纠正旧文后只送当前一行，不重复应用另一行。
        vui.script.text = "function accept(item) return true end".to_owned();
        assert!(vui.script.save(vui.ui.items()));
        vui.apply_script();
        let cmds = vui.take_machine_cmds();
        assert_eq!(cmds.len(), 1);
        let prefix = if row == 0 { "rule:in:" } else { "rule:0:" };
        assert_eq!(cmds[0].item, format!("{prefix}lua:{}", vui.script.text));
    }
}

#[test]
fn full_commands_are_checked_before_the_first_row_is_queued() {
    let mut game = crate::test_world::standing();
    let at = t_junction(&mut game);
    let mut vui = VoxelUi::new(&game).unwrap();
    vui.local.online = true;
    for (entry, exit, invalid) in [
        (4044, 4046, Some("3")),
        (4045, 4045, Some("1")),
        (4044, 4045, None),
    ] {
        vui.show_sorter(&game, at, &[]);
        let choice = ListChoice {
            rows: vec![vec![]; 3],
            rules: vec![Some(script(entry)), None, Some(script(exit))],
            code: None,
        };
        let note = vui.apply_lists(&mut game, choice);
        let cmds = vui.take_machine_cmds();
        if let Some(row) = invalid {
            assert!(cmds.is_empty());
            assert_eq!(
                note,
                mw_ui::i18n::tr_args("desk.vui.sorter_invalid_row", &[("row", row)])
            );
        } else {
            assert_eq!(cmds.len(), 3);
            assert_eq!(cmds[0].item.len(), 4056);
            assert_eq!(cmds[1].item, "list:0:");
            assert_eq!(cmds[2].item.len(), 4056);
        }
    }
}
