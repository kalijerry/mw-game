//! 站点与工厂脚本共用：读站点页、发工厂命令、在脚边摆东西。
use mw_net_glue::Stepper;
use mw_play::{SitePage, SiteValue};
use mw_world::BlockPos;

/// 工厂命令种类（线上编码）：放入、加燃料、取走、设置。
pub const INSERT: u8 = 0;
pub const TAKE: u8 = 2;
pub const CONFIGURE: u8 = 6;

/// 向服务端要 `at` 处的站点页；那里没有页面为 `None`。
pub fn page(b: &mut Stepper, at: BlockPos) -> Option<SitePage> {
    let data = b.machine(at).unwrap()?;
    Some(SitePage::decode(&data).expect("应是站点页"))
}

/// 页面上 `key` 行的值。
pub fn value(b: &mut Stepper, at: BlockPos, key: &str) -> Option<SiteValue> {
    let page = page(b, at)?;
    page.rows.into_iter().find(|r| r.0 == key).map(|r| r.1)
}

/// 同 [`value`]，只要文字。页面必须存在。
pub fn row(b: &mut Stepper, at: BlockPos, key: &str) -> Option<String> {
    let page = page(b, at).expect("应有页面");
    page.rows
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| match v {
            SiteValue::Key(k) => k.to_string(),
            SiteValue::Text(t) | SiteValue::Item(t) | SiteValue::Fluid(t) => t.clone(),
        })
}

/// 发一条工厂命令，被拒绝就失败。
pub fn act(b: &mut Stepper, at: BlockPos, kind: u8, item: &str, n: u32) {
    let sent = b.net.factory([at.x, at.y, at.z], kind, item, n);
    let key = sent.expect("命令没有发出");
    b.settle().unwrap();
    if let Some(Err(e)) = b.net.outcomes.remove(&key) {
        panic!("{item} ×{n} 被拒：{e}");
    }
}

/// 按页面上键为 `key` 的按钮。
pub fn press(b: &mut Stepper, at: BlockPos, key: &str) {
    let page = page(b, at).expect("应有页面");
    assert!(page.actions.iter().any(|a| a.key == key), "缺按钮 {key}");
    act(b, at, CONFIGURE, &format!("site:{key}"), 1);
}

/// 用指令要 `n` 个 `item` 放进背包。
pub fn give(b: &mut Stepper, item: &str, n: u32) {
    let want = b.count(item) + n;
    b.command(format!("/give {item} {n}"), |b| b.count(item) >= want)
        .unwrap();
}

/// 把一个长方体范围（各轴含两端）填成 `name`。
pub fn fill_box(b: &mut Stepper, x: [i32; 2], y: [i32; 2], z: [i32; 2], name: &str) {
    for x in x[0]..=x[1] {
        for y in y[0]..=y[1] {
            for z in z[0]..=z[1] {
                b.set([x, y, z], name).unwrap();
            }
        }
    }
}
