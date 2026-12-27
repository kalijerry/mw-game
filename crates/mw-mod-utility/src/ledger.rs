//! 全园的用能账：每种流体送到了多少、路上损失多少、放空多少。

use crate::coal_value;
use std::collections::BTreeMap;

/// 一块煤的能量。
const COAL: u64 = 1_100;

/// 一种流体累计的账，毫升。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Account {
    /// 送到出口站。
    pub delivered: u64,
    /// 路上损失。
    pub lost: u64,
    /// 气柜放空。
    pub vented: u64,
}

/// 按流体键记的账。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ledger {
    /// 流体键到账目。
    pub accounts: BTreeMap<String, Account>,
}

impl Ledger {
    /// 送到的能量约合多少块煤（估算）。
    pub fn coal(&self) -> u64 {
        let energy: u64 = self
            .accounts
            .iter()
            .map(|(fluid, a)| a.delivered.saturating_mul(coal_value(fluid)) / 1_000)
            .sum();
        energy / COAL
    }

    pub(crate) fn account(&mut self, fluid: &str) -> &mut Account {
        self.accounts.entry(fluid.to_owned()).or_default()
    }
}
