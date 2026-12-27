//! 工厂类场景：单座样板厂房和整座厂区，进场时都在生产。

use anyhow::Result;
use mw_network::authority::Scene;

/// 铝厂区：站在厂前路上，前面是整排电解槽的大铝厂房，东边是铝车间。
pub(crate) fn alum_campus(scene: &mut Scene<'_>) -> Result<()> {
    campus(scene, "alum")
}

/// 铜厂区：站在厂前路上，前面是电解槽成排的大铜厂房，东边是铜车间。
pub(crate) fn copper_campus(scene: &mut Scene<'_>) -> Result<()> {
    campus(scene, "copper")
}

/// 玻璃厂区：站在厂前路上，前面是浮法线的大厂房，东边是小窑车间。
pub(crate) fn glass_campus(scene: &mut Scene<'_>) -> Result<()> {
    campus(scene, "glass")
}

/// 整座汽车厂区：五栋车间互相供料，正在出整车。进场站在停车场北边的路上，面朝总装车间的玻璃南墙。
pub(crate) fn car_campus(scene: &mut Scene<'_>) -> Result<()> {
    campus(scene, "car")
}

/// 造船厂区：厂房正在出整船。进场站在厂房南边的路上，朝东南看得到船坞的龙门吊和码头。
pub(crate) fn ship_campus(scene: &mut Scene<'_>) -> Result<()> {
    campus(scene, "ship")
}

/// 港口：两座码头隔水相望，货轮正装着箱子开回来。进场站在岸桥西边的码头上，朝东南看得到水面和岸桥。
pub(crate) fn port(scene: &mut Scene<'_>) -> Result<()> {
    campus(scene, "port")
}

/// 净水厂区：站在厂前路上，前面是玻璃墙的净水厂房，身后是露天水池。
pub(crate) fn water(scene: &mut Scene<'_>) -> Result<()> {
    campus(scene, "water")
}

/// 光伏厂区：站在厂前路上，前面是玻璃墙的光伏厂房，身后是地面电站。
pub(crate) fn solar(scene: &mut Scene<'_>) -> Result<()> {
    campus(scene, "solar")
}

/// 半导体厂区：站在水院里，前面是晶圆厂房的参观廊，东边是封装厂房。
pub(crate) fn silicon(scene: &mut Scene<'_>) -> Result<()> {
    campus(scene, "silicon")
}

/// 面板厂区：站在厂前路上，前面是面板厂房的玻璃墙和横幅大屏，身后是弧形巨幕。
pub(crate) fn display(scene: &mut Scene<'_>) -> Result<()> {
    campus(scene, "display")
}

/// 机器人厂区：站在指挥亭里，面前是指挥台和工程仓，路对面是机器人厂房的玻璃墙，身后是施工练习场。
pub(crate) fn robot_campus(scene: &mut Scene<'_>) -> Result<()> {
    campus(scene, "robot")
}

/// 火箭厂区：站在厂前路上，台上那枚火箭刚开始倒计时，十秒后升空。
pub(crate) fn rocket(scene: &mut Scene<'_>) -> Result<()> {
    campus(scene, "rocket")
}

/// 飞机厂区：站在滑行道上，西北是停机坪和两栋拱顶机库，身后几步就是停在跑道南头的飞机。
pub(crate) fn air_campus(scene: &mut Scene<'_>) -> Result<()> {
    campus(scene, "air")
}

/// 封装厂区：站在厂前路上，面前是四边出金色引脚的黑色塑封测试车间，东西北分别是贴片键合、引线框冲压和先进封装。
pub(crate) fn package_campus(scene: &mut Scene<'_>) -> Result<()> {
    campus(scene, "package")
}

/// 搭好一整座厂区并开工。进场位置写在场景清单里。
fn campus(scene: &mut Scene<'_>, slug: &str) -> Result<()> {
    mw_showcase::campus::stage_at(scene, slug, crate::hosted::origin()).map(drop)
}
