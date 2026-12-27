//! 刚放的方块压住了服务端记着的人：放置命令比位置上报先到，跳起来垫脚、边退边放箱子时常见。
//! 只放行往上脱身和平着退出来，否则之后的每一步都撞，人永远被拉回原处。

use super::motion::clear_with_height;
use super::AuthorityState;

/// 水平方向最多挪这么多。
const ASIDE: f64 = 0.5;
/// 往上最多这么多，也就是一格。
const UP: f64 = 1.0;
/// 出来以后允许带着的起跳余量。
const SLACK: f64 = 0.5;

/// `from` 站不下时，这一步是不是在脱身。
pub(super) fn gets_out(
    st: &AuthorityState,
    ticket: &[u8; 32],
    from: [f64; 3],
    to: [f64; 3],
    height: f64,
) -> bool {
    climbs_out(st, ticket, from, to, height) || backs_off(st, ticket, from, to, height)
}

/// 这一步平着走，顺着同一方向挪出 [`ASIDE`] 就站得下。压得深过这个距离的不放行，免得穿墙。
fn backs_off(
    st: &AuthorityState,
    ticket: &[u8; 32],
    from: [f64; 3],
    to: [f64; 3],
    height: f64,
) -> bool {
    let (dx, dz) = (to[0] - from[0], to[2] - from[2]);
    let far = dx.hypot(dz);
    far > 0.0
        && far <= ASIDE
        && to[1] == from[1]
        && !clear_with_height(st, ticket, from, from, height)
        && stands(
            st,
            ticket,
            [
                from[0] + dx / far * ASIDE,
                from[1],
                from[2] + dz / far * ASIDE,
            ],
            height,
        )
}

/// `from` 站不下，这一步只往上走，且再高一格就站得下。一次上报未必能走出整格，中途仍埋着也放行。
fn climbs_out(
    st: &AuthorityState,
    ticket: &[u8; 32],
    from: [f64; 3],
    to: [f64; 3],
    height: f64,
) -> bool {
    let up = to[1] - from[1];
    up > 0.0
        && up <= UP
        && to[1] <= from[1].floor() + UP + SLACK
        && (to[0] - from[0]).abs() <= ASIDE
        && (to[2] - from[2]).abs() <= ASIDE
        && !clear_with_height(st, ticket, from, from, height)
        && stands(st, ticket, [to[0], from[1].floor() + UP, to[2]], height)
}

fn stands(st: &AuthorityState, ticket: &[u8; 32], at: [f64; 3], height: f64) -> bool {
    clear_with_height(st, ticket, at, at, height)
}
