//! 阻塞模式与库存水位维持器配置的确定性二进制编解码与校验。
//!
//! 复用 [`crate::codec`] 的整数与名称表编码，物品和流体按稳定名称落盘，
//! 跨增删资源不会错位。单机与独立服务端共用同一套编解码与校验规则。

use crate::blocking::BlockingPolicy;
use crate::codec::{In, Names, Out};
use crate::level_keeper::{LevelKeeper, LevelRule, LevelState};
use crate::media::Medium;
use crate::Key;
use std::collections::BTreeSet;

const VERSION: u8 = 1;
const FLAG_BLOCKING: u8 = 0x01;
const FLAG_ISOLATE_BY_RECIPE: u8 = 0x02;
const FLAG_MASK: u8 = FLAG_BLOCKING | FLAG_ISOLATE_BY_RECIPE;

/// 校验一条水位维持规则是否合法。
pub fn validate_level_rule(rule: &LevelRule) -> Result<(), String> {
    if rule.high == 0 {
        return Err("水位上限必须大于零".into());
    }
    if rule.low > rule.high {
        return Err("水位下限不能高于上限".into());
    }
    Ok(())
}

/// 将阻塞与隔离策略编码为确定性字节序列。
pub fn encode_blocking_policy(policy: &BlockingPolicy) -> Vec<u8> {
    let mut o = Out::default();
    o.u8(VERSION);
    let mut flags = 0u8;
    if policy.blocking {
        flags |= FLAG_BLOCKING;
    }
    if policy.isolate_by_recipe {
        flags |= FLAG_ISOLATE_BY_RECIPE;
    }
    o.u8(flags);
    o.u32(policy.max_in_flight);
    o.0
}

/// 从字节序列解码并校验阻塞与隔离策略。
pub fn decode_blocking_policy(bytes: &[u8]) -> Result<BlockingPolicy, String> {
    let mut i = In(bytes);
    check_version(&mut i, "阻塞策略")?;
    let flags = i.u8()?;
    if flags & !FLAG_MASK != 0 {
        return Err("阻塞策略包含未知标志位".into());
    }
    let max_in_flight = i.u32()?;
    check_eof(&i, "阻塞策略")?;
    Ok(BlockingPolicy {
        blocking: flags & FLAG_BLOCKING != 0,
        isolate_by_recipe: flags & FLAG_ISOLATE_BY_RECIPE != 0,
        max_in_flight,
    })
}

/// 将单条水位维持规则编码为确定性字节序列。
pub fn encode_level_rule(rule: &LevelRule, names: &dyn Names) -> Result<Vec<u8>, String> {
    validate_level_rule(rule)?;
    let mut o = Out::default();
    o.u8(VERSION);
    write_rule_body(&mut o, rule, names)?;
    Ok(o.0)
}

/// 从字节序列解码并校验单条水位维持规则。
pub fn decode_level_rule(bytes: &[u8], names: &dyn Names) -> Result<LevelRule, String> {
    let mut i = In(bytes);
    check_version(&mut i, "水位规则")?;
    let rule = read_rule_body(&mut i, names)?;
    check_eof(&i, "水位规则")?;
    Ok(rule)
}

/// 将完整水位维持器（按 `(Medium, Key)` 升序）编码为确定性字节序列。
pub fn encode_level_keeper(keeper: &LevelKeeper, names: &dyn Names) -> Result<Vec<u8>, String> {
    let mut o = Out::default();
    o.u8(VERSION);
    o.len(keeper.len());
    for (rule, state) in keeper.iter() {
        validate_level_rule(rule)?;
        write_rule_body(&mut o, rule, names)?;
        let tag = match state {
            LevelState::Idle => 0u8,
            LevelState::Restocking => 1u8,
        };
        o.u8(tag);
    }
    Ok(o.0)
}

/// 从字节序列解码并校验完整水位维持器，拒绝重复资源条目和未知迟滞状态。
pub fn decode_level_keeper(bytes: &[u8], names: &dyn Names) -> Result<LevelKeeper, String> {
    let mut i = In(bytes);
    check_version(&mut i, "水位维持器")?;
    let count = i.len()?;
    let mut keeper = LevelKeeper::new();
    let mut seen: BTreeSet<(Medium, Key)> = BTreeSet::new();
    for _ in 0..count {
        let rule = read_rule_body(&mut i, names)?;
        let state = match i.u8()? {
            0 => LevelState::Idle,
            1 => LevelState::Restocking,
            _ => return Err("水位迟滞状态不认识".into()),
        };
        if !seen.insert((rule.medium, rule.key)) {
            return Err("水位维持器包含重复资源规则".into());
        }
        if !keeper.restore(rule, state) {
            return Err("水位规则不合法".into());
        }
    }
    check_eof(&i, "水位维持器")?;
    Ok(keeper)
}

fn check_version(i: &mut In<'_>, label: &str) -> Result<(), String> {
    if i.u8()? != VERSION {
        return Err(format!("{label}版本不认识"));
    }
    Ok(())
}

fn check_eof(i: &In<'_>, label: &str) -> Result<(), String> {
    if !i.0.is_empty() {
        return Err(format!("{label}末尾有多余数据"));
    }
    Ok(())
}

fn write_rule_body(o: &mut Out, rule: &LevelRule, names: &dyn Names) -> Result<(), String> {
    o.res(rule.medium, rule.key, names)?;
    o.u64(rule.low);
    o.u64(rule.high);
    o.u64(rule.max_batch);
    Ok(())
}

fn read_rule_body(i: &mut In<'_>, names: &dyn Names) -> Result<LevelRule, String> {
    let (medium, key) = i.res(names)?;
    let low = i.u64()?;
    let high = i.u64()?;
    let max_batch = i.u64()?;
    let rule = LevelRule {
        medium,
        key,
        low,
        high,
        max_batch,
    };
    validate_level_rule(&rule)?;
    Ok(rule)
}
