//! 服务端内部系统向世界提交命令时用的写者编号，集中登记。
//!
//! 世界按“写者 + 操作号”识别重复命令，每个写者只留最近一段回执，更早的操作号一律退役。
//! 两个系统共用一个编号时，操作号走得快的一方会让另一方的命令全部被当成过期而拒收，
//! 所以每个系统占一个编号。玩家编号从 1 往上分配，这里从最大值往下排。

/// 物理、爆炸、载具与工程单位成批写地形。四者共用 `land_bulk`，操作号取地形修订，不会互相抢先。
pub(super) const WORLD: u64 = u64::MAX;
/// 机器外观写回地形。
pub(super) const FACTORY: u64 = u64::MAX - 1;
/// 吸物箱收走掉落物。
pub(super) const VACUUM: u64 = u64::MAX - 2;
/// 工厂退回的物品落地。
pub(super) const RETURNS: u64 = u64::MAX - 3;
/// 漏斗搬运。
pub(super) const HOPPER: u64 = u64::MAX - 4;
/// 农田生长。
pub(super) const FARM: u64 = u64::MAX - 5;
/// 死亡散落。
pub(super) const DEATH: u64 = u64::MAX - 6;
/// 信号电路给开关件的读数，只进交接日志。
pub(super) const CIRCUIT: u64 = u64::MAX - 7;
/// 爆炸留下的掉落。
pub(super) const BLAST: u64 = u64::MAX - 8;
/// 载具撞碎的掉落。
pub(super) const FLEET: u64 = u64::MAX - 9;
/// 外域货运的发射与到货。
pub(super) const VOYAGE: u64 = u64::MAX - 10;
/// 树叶自然枯萎与失去支撑植物产生的掉落。
pub(super) const LEAVES: u64 = u64::MAX - 11;
/// 畜牧散养家禽产蛋掉落。
pub(super) const HUSBANDRY: u64 = u64::MAX - 12;
/// 砂床的改动与浇铸。
pub(super) const CASTING: u64 = u64::MAX - 13;
/// 底座主线（炽隙安全返程门与晶柱掩码同步）。
pub(super) const MAINLINE: u64 = u64::MAX - 14;
/// 万象仪的核心与复制。
pub(super) const OMNI: u64 = u64::MAX - 15;
/// 库网之间的物料胶囊。
pub(super) const SUPPLY: u64 = u64::MAX - 16;
/// 发射器与投掷器动作。
pub(super) const EMITTER: u64 = u64::MAX - 17;
/// 制图台、编号地图与展示框墙面。
pub(super) const CARTOGRAPHY: u64 = u64::MAX - 18;
/// 漏斗矿车吸物与站台卸货。
pub(super) const CARTS: u64 = u64::MAX - 19;
/// 掉落物穿过维度门。
pub(super) const PORTAL_DROPS: u64 = u64::MAX - 20;
/// 门网络命令。
pub(super) const GATES: u64 = u64::MAX - 21;
/// 纯底座生物生态战利品掉落。
pub(super) const ECOLOGY: u64 = u64::MAX - 22;
/// 唱片机播放与箱体联动轮播。
pub(super) const JUKEBOX: u64 = u64::MAX - 23;
/// 钓鱼空挥提竿钩拉掉落物。
pub(super) const FISHING: u64 = u64::MAX - 24;
/// 铜质自动分拣傀儡取放物品、氧化凝固与互动。
pub(super) const COPPER_GOLEM: u64 = u64::MAX - 25;
/// 击沉敌舰的打捞物料落地。
pub(super) const NAVAL_SALVAGE: u64 = u64::MAX - 26;
/// 海战玩法包自身域（开局箱完成标记与沉舰计数）。
pub(super) const NAVAL_PACK: u64 = u64::MAX - 27;
/// 海战玩法包开局船厂补给箱的地形放置。
pub(super) const NAVAL_STARTER_TERRAIN: u64 = u64::MAX - 28;

#[cfg(test)]
mod tests {
    #[test]
    fn every_system_has_its_own_writer() {
        let all = [
            super::WORLD,
            super::FACTORY,
            super::VACUUM,
            super::RETURNS,
            super::HOPPER,
            super::FARM,
            super::DEATH,
            super::CIRCUIT,
            super::BLAST,
            super::FLEET,
            super::VOYAGE,
            super::LEAVES,
            super::HUSBANDRY,
            super::CASTING,
            super::MAINLINE,
            super::OMNI,
            super::SUPPLY,
            super::EMITTER,
            super::CARTOGRAPHY,
            super::CARTS,
            super::PORTAL_DROPS,
            super::JUKEBOX,
            super::FISHING,
            super::GATES,
            super::ECOLOGY,
            super::COPPER_GOLEM,
            super::NAVAL_SALVAGE,
            super::NAVAL_PACK,
            super::NAVAL_STARTER_TERRAIN,
        ];
        let unique: std::collections::BTreeSet<u64> = all.into_iter().collect();
        assert_eq!(unique.len(), all.len());
    }
}
