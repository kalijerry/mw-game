//! 站点脚本共用：向服务端下机器命令、读站点页、按页面按钮。
use mw_net_glue::Stepper;
use mw_play::{SitePage, SiteValue};
use mw_world::BlockPos;

pub const INSERT: u8 = 0;
pub const FUEL: u8 = 1;
pub const TAKE: u8 = 2;
const CONFIGURE: u8 = 6;

/// 要 `n` 个 `item` 进背包。
pub fn give(b: &mut Stepper, item: &str, n: u32) {
    let want = b.count(item) + n;
    b.command(format!("/give {item} {n}"), |b| b.count(item) >= want)
        .unwrap();
}

/// 发一条机器命令，服务端须执行成功。
pub fn act(b: &mut Stepper, pos: BlockPos, kind: u8, item: &str, n: u32) {
    b.settle().unwrap();
    let key = b
        .net
        .factory([pos.x, pos.y, pos.z], kind, item, n)
        .expect("命令没发出去");
    b.settle().unwrap();
    let outcome = b.net.outcomes.remove(&key).expect("有结论");
    assert_eq!(outcome, Ok(()), "{item} x{n}");
}

/// 服务端此刻给出的站点页。
pub fn page(b: &mut Stepper, pos: BlockPos) -> SitePage {
    let data = b.machine(pos).unwrap().expect("应有页面");
    SitePage::decode(&data).expect("应是站点页")
}

/// 页面里一行的值。
pub fn row(b: &mut Stepper, pos: BlockPos, key: &str) -> Option<String> {
    page(b, pos)
        .rows
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| match v {
            SiteValue::Key(k) => k.to_string(),
            SiteValue::Text(t) | SiteValue::Item(t) | SiteValue::Fluid(t) => t.clone(),
        })
}

/// 按页面按钮；页面上须有这个按钮。
pub fn press(b: &mut Stepper, pos: BlockPos, key: &str) {
    let found = page(b, pos).actions.iter().any(|a| a.key == key);
    assert!(found, "页面上没有按钮 {key}");
    act(b, pos, CONFIGURE, &format!("site:{key}"), 1);
}

/// 把相对出生点的一块长方体逐格改成 `block`。
pub fn fill_box(b: &mut Stepper, x: [i32; 2], y: [i32; 2], z: [i32; 2], block: &str) {
    for dx in x[0]..=x[1] {
        for dy in y[0]..=y[1] {
            for dz in z[0]..=z[1] {
                b.set([dx, dy, dz], block).unwrap();
            }
        }
    }
}
