//! 大件运出通道：旗舰工程的成套件出厂，办事处至少要有一面是一条够宽够高的直路。

use mw_contract::Pos;

/// 通道宽（格，暂定）。
pub const WIDTH: i64 = 5;
/// 通道高。
pub const HEIGHT: i64 = 4;
/// 通道长。
pub const LENGTH: i64 = 12;

/// `desk` 四面里有没有一条畅通的通道；`blocked` 回答某格是否挡路。
/// 通道从台子外一格算起，底面和台子同高。
pub fn exit_clear(desk: Pos, blocked: impl Fn(Pos) -> bool) -> bool {
    let [x, y, z] = desk;
    let side = WIDTH / 2;
    [(1, 0), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .any(|(dx, dz)| {
            (1..=LENGTH).all(|far| {
                (-side..=side).all(|off| {
                    (0..HEIGHT).all(|up| {
                        let cell = [x + dx * far + dz * off, y + up, z + dz * far + dx * off];
                        !blocked(cell)
                    })
                })
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_desk_walled_in_by_benches_cannot_ship_but_an_open_side_can() {
        // 四面三格外各摆一圈东西：哪边都出不去。
        let ring = |p: Pos| p[0].abs().max(p[2].abs()) == 3 && p[1] == 0;
        assert!(!exit_clear([0, 0, 0], ring));
        // 东面让出五格宽的口子就行；只让三格不够。
        let gap = |half: i64| move |p: Pos| ring(p) && !(p[0] == 3 && p[2].abs() <= half);
        assert!(exit_clear([0, 0, 0], gap(2)));
        assert!(!exit_clear([0, 0, 0], gap(1)));
    }
}
