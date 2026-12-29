//! 房主临时房间邀请码管理：有界生成、有效期、限次使用、即时吊销与防枚举节流。
//!
//! 仅在宿主内存中维护临时邀请码，不修改 `mw-accounts` 底层加盐慢哈希认证机制，
//! 也不依赖外部中心账号平台；局域网关闭时自动全部清空。

use aws_lc_rs::{constant_time, rand};
use std::collections::BTreeMap;

/// 同一时间最多保留的活跃临时邀请码数量。
pub const MAX_ACTIVE_INVITES: usize = 8;
/// 默认临时邀请码有效期（10 分钟，毫秒）。
pub const DEFAULT_INVITE_TTL_MS: u64 = 10 * 60 * 1000;
/// 允许的最短有效期（60 秒，毫秒）。
pub const MIN_INVITE_TTL_MS: u64 = 60 * 1000;
/// 允许的最长有效期（24 小时，毫秒）。
pub const MAX_INVITE_TTL_MS: u64 = 24 * 60 * 60 * 1000;
/// 默认单个邀请码可用次数。
pub const DEFAULT_INVITE_USES: u16 = 4;
/// 单个邀请码可用次数上限。
pub const MAX_INVITE_USES: u16 = 16;
/// 规范化后的邀请码字符数（`XXXX-XXXX`）。
pub const INVITE_CODE_LEN: usize = 8;

/// 易区分的 32 字符表（不含 `0`/`1`/`I`/`O`）。
const ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// 单个活跃邀请码的只读快照。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InviteRecord {
    /// 格式化为 `XXXX-XXXX` 的临时邀请码。
    pub code: String,
    /// 创建时刻（调用方单调时钟毫秒）。
    pub created_ms: u64,
    /// 过期时刻（调用方单调时钟毫秒）。
    pub expires_ms: u64,
    /// 剩余可用次数。
    pub uses_left: u16,
}

/// 内存中一条受管邀请码记录。
struct Entry {
    raw: [u8; INVITE_CODE_LEN],
    created_ms: u64,
    expires_ms: u64,
    uses_left: u16,
    revoked: bool,
}

/// 有界临时邀请码账本（零墙钟依赖，全部时刻由宿主传入）。
#[derive(Default)]
pub struct InviteBook {
    entries: Vec<Entry>,
}

/// 将 40 位熵编码为 8 位无歧义邀请码。
fn encode_entropy(bytes: [u8; 5]) -> [u8; INVITE_CODE_LEN] {
    let bits: u64 = (u64::from(bytes[0]) << 32)
        | (u64::from(bytes[1]) << 24)
        | (u64::from(bytes[2]) << 16)
        | (u64::from(bytes[3]) << 8)
        | u64::from(bytes[4]);
    let mut out = [0u8; INVITE_CODE_LEN];
    for (i, ch) in out.iter_mut().enumerate() {
        let idx = ((bits >> (35 - i * 5)) & 0x1f) as usize;
        *ch = ALPHABET[idx];
    }
    out
}

/// 格式化 `XXXX-XXXX` 字符串。
fn format_code(raw: &[u8; INVITE_CODE_LEN]) -> String {
    let head = std::str::from_utf8(&raw[..4]).unwrap_or("????");
    let tail = std::str::from_utf8(&raw[4..]).unwrap_or("????");
    format!("{head}-{tail}")
}

/// 规范化玩家输入的邀请码（忽略空白、`-` 与 `_`，转大写并校验字符集）。
pub fn parse_invite_code(input: &str) -> Option<[u8; INVITE_CODE_LEN]> {
    let mut out = [0u8; INVITE_CODE_LEN];
    let mut len = 0;
    for ch in input.chars() {
        if ch.is_whitespace() || ch == '-' || ch == '_' {
            continue;
        }
        if !ch.is_ascii() || len >= INVITE_CODE_LEN {
            return None;
        }
        let upper = ch.to_ascii_uppercase() as u8;
        if !ALPHABET.contains(&upper) {
            return None;
        }
        out[len] = upper;
        len += 1;
    }
    (len == INVITE_CODE_LEN).then_some(out)
}

impl InviteBook {
    /// 清理已过期、已吊销或次数耗尽的条目。
    pub fn prune(&mut self, now_ms: u64) {
        self.entries
            .retain(|e| !e.revoked && e.uses_left > 0 && now_ms < e.expires_ms);
    }

    /// 使用系统安全随机源生成一条临时邀请码。
    pub fn generate(
        &mut self,
        now_ms: u64,
        ttl_ms: u64,
        max_uses: u16,
    ) -> Result<InviteRecord, String> {
        let mut entropy = [0u8; 5];
        rand::fill(&mut entropy).map_err(|_| "random generator failed".to_owned())?;
        self.generate_with_entropy(entropy, now_ms, ttl_ms, max_uses)
    }

    /// 使用给定熵值生成临时邀请码（方便确定性测试）。
    pub fn generate_with_entropy(
        &mut self,
        entropy: [u8; 5],
        now_ms: u64,
        ttl_ms: u64,
        max_uses: u16,
    ) -> Result<InviteRecord, String> {
        self.prune(now_ms);
        if self.entries.len() >= MAX_ACTIVE_INVITES {
            return Err("active invite limit reached".to_owned());
        }
        let ttl = ttl_ms.clamp(MIN_INVITE_TTL_MS, MAX_INVITE_TTL_MS);
        let uses = max_uses.clamp(1, MAX_INVITE_USES);
        let raw = encode_entropy(entropy);
        if self.entries.iter().any(|e| e.raw == raw) {
            return Err("invite code collision".to_owned());
        }
        let expires_ms = now_ms.saturating_add(ttl);
        self.entries.push(Entry {
            raw,
            created_ms: now_ms,
            expires_ms,
            uses_left: uses,
            revoked: false,
        });
        Ok(InviteRecord {
            code: format_code(&raw),
            created_ms: now_ms,
            expires_ms,
            uses_left: uses,
        })
    }

    /// 返回当前全部有效邀请码快照。
    pub fn active(&mut self, now_ms: u64) -> Vec<InviteRecord> {
        self.prune(now_ms);
        self.entries
            .iter()
            .map(|e| InviteRecord {
                code: format_code(&e.raw),
                created_ms: e.created_ms,
                expires_ms: e.expires_ms,
                uses_left: e.uses_left,
            })
            .collect()
    }

    /// 校验并消费一次邀请码；常量时间遍历比对，防时序探测与重放。
    pub fn redeem(&mut self, input: &str, now_ms: u64) -> bool {
        self.prune(now_ms);
        let Some(candidate) = parse_invite_code(input) else {
            return false;
        };
        let mut matched: Option<usize> = None;
        for (idx, entry) in self.entries.iter().enumerate() {
            if constant_time::verify_slices_are_equal(&entry.raw, &candidate).is_ok() {
                matched = Some(idx);
            }
        }
        let Some(idx) = matched else {
            return false;
        };
        let entry = &mut self.entries[idx];
        if entry.revoked || entry.uses_left == 0 || now_ms >= entry.expires_ms {
            return false;
        }
        entry.uses_left -= 1;
        if entry.uses_left == 0 {
            entry.revoked = true;
        }
        true
    }

    /// 即时吊销指定邀请码。
    pub fn revoke(&mut self, input: &str) -> bool {
        let Some(target) = parse_invite_code(input) else {
            return false;
        };
        let mut hit = false;
        for entry in &mut self.entries {
            if !entry.revoked && constant_time::verify_slices_are_equal(&entry.raw, &target).is_ok()
            {
                entry.revoked = true;
                hit = true;
            }
        }
        self.entries.retain(|e| !e.revoked);
        hit
    }

    /// 吊销全部邀请码。
    pub fn revoke_all(&mut self) {
        self.entries.clear();
    }
}

/// 邀请码核验防爆破限流器（按来源键有界记录连续失败次数与冷却期）。
#[derive(Default)]
pub struct RedeemLimiter {
    failures: BTreeMap<String, (u32, u64)>,
}

const MAX_TRACKED_PEERS: usize = 256;
const MAX_FAILURES: u32 = 5;
const COOLDOWN_MS: u64 = 30_000;

impl RedeemLimiter {
    /// 判断来源当前是否处于失败冷却期。
    pub fn is_blocked(&self, peer: &str, now_ms: u64) -> bool {
        self.failures
            .get(peer)
            .is_some_and(|&(count, until)| count >= MAX_FAILURES && now_ms < until)
    }

    /// 记录一次失败尝试；达到阈值后进入 30 秒冷却。
    pub fn record_failure(&mut self, peer: &str, now_ms: u64) {
        if self.failures.len() >= MAX_TRACKED_PEERS && !self.failures.contains_key(peer) {
            self.failures.retain(|_, &mut (_, until)| now_ms < until);
            if self.failures.len() >= MAX_TRACKED_PEERS {
                if let Some(first) = self.failures.keys().next().cloned() {
                    self.failures.remove(&first);
                }
            }
        }
        let slot = self.failures.entry(peer.to_owned()).or_insert((0, 0));
        if now_ms >= slot.1 && slot.0 >= MAX_FAILURES {
            *slot = (0, 0);
        }
        slot.0 = slot.0.saturating_add(1);
        if slot.0 >= MAX_FAILURES {
            slot.1 = now_ms.saturating_add(COOLDOWN_MS);
        }
    }

    /// 成功后清除该来源的失败计数。
    pub fn clear(&mut self, peer: &str) {
        self.failures.remove(peer);
    }
}
