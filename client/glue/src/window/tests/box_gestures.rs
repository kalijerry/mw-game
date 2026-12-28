//! 箱子窗口的双击凑堆和整理要发给服务端。

use super::*;

#[test]
fn chest_double_click_and_sort_reach_the_server() {
    let ops = [
        op(Region::Machine, KIND_CLICK, 3, 2, 0),
        op(Region::Machine, mw_ui::slot_ops::KIND_SORT, 0, 0, 0),
    ];
    let got = translate(&ops, Window::Container(POS)).unwrap();
    let boxed = |kind, slot| Action::Container {
        pos: POS,
        op: ContainerOp {
            kind,
            slot,
            count: 0,
        },
    };
    assert_eq!(got, [boxed(7, 3), boxed(8, 0)]);
}

#[test]
fn only_ops_sent_another_way_are_skipped_quietly() {
    let empty = op(Region::Player, KIND_QUICK, 3, 0, 0);
    let machine = op(Region::Machine, KIND_CLICK, 1, 0, 0);
    assert!(translate_each(&[empty], Window::Container(POS)).is_empty());
    assert!(translate_each(&[machine], Window::Machine).is_empty());
}
