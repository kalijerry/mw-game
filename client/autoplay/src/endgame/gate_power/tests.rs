//! 跃迁门周围的升压引线、占格与跨档接触校验。

use super::*;

#[test]
fn leads_leave_gate_tools_and_other_gate_faces_free() {
    let gate = BlockPos::new(10_000_000_000, 70, -10_000_000_000);
    for dir @ [x, _, z] in FLAT {
        for side in [[z, 0, -x], [-z, 0, x]] {
            let cells = lead(gate, dir, side);
            assert_eq!(cells.first().copied(), Some(gate.offset(dir)));
            assert_eq!(
                cells.last().copied(),
                Some(along(gate.offset(side), dir, EXIT))
            );
            assert_eq!(neighbors(gate).filter(|p| cells.contains(p)).count(), 1);
            assert!(cells
                .windows(2)
                .all(|pair| neighbors(pair[0]).any(|p| p == pair[1])));
            assert!(cells.into_iter().all(|p| !tool_column(gate, p)));
        }
    }
    assert!(tool_column(gate, gate.offset([2, 4, 0])));
    assert!(tool_column(gate, gate.offset([2, 1, 2])));
}

#[test]
fn detects_missing_contact_and_cable_shortcut_around_transformer() {
    let high = BlockPos::new(0, 70, 0);
    let xf = high.offset([1, 0, 0]);
    let xf_tail = xf.offset([1, 0, 0]);
    let low = high.offset([3, 0, 0]);
    let part = |item: &'static str, at| Part {
        item,
        at,
        cells: vec![at],
    };
    let mut line = [
        part("cable_t5", high),
        part("transformer_t5", xf),
        part("cable_t4", low),
    ];
    assert!(!continuous_line(&line));

    line[1].cells.push(xf_tail);
    assert!(continuous_line(&line));

    // 低压缆与变压器仍有接触，但通过垂直邻格碰到了高压缆。
    line[1].cells.push(xf.offset([0, 1, 0]));
    line[2] = part("cable_t4", high.offset([0, 1, 0]));
    assert!(!continuous_line(&line));
    assert!(!continuous_line(&[
        part("cable_t5", high),
        part("cable_t4", high.offset([0, 1, 0])),
    ]));
}

#[test]
fn recognizes_registered_cables_with_their_ratings() {
    assert_eq!(cable_tier("base:cable_t2"), Some(2));
    assert_eq!(cable_tier("base:sc_cable_ln2_t6"), Some(6));
    assert_eq!(cable_tier("base:energy_port_t5_w2:north"), Some(5));
    assert_eq!(cable_tier("base:grid_switch"), Some(7));
    assert_eq!(cable_tier("base:cable_t6_holder"), None);
    assert_eq!(cable_tier("base:generator_t2"), None);
    assert_eq!(cable_tier("base:energy_port_t5_w3"), None);
}
