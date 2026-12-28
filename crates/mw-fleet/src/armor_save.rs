//! 载具稀疏装甲损伤扩展存档域 `mw:armor\0`：版本化读写、升级入口与未知版本原样保留。
//!
//! - 蓝图模板（`mw-vehicle-plan`）永不存储损伤状态；损伤仅保存在载具实例扩展区；
//! - 完好载具编码后仅含极简 `MWAS` 15 字节头部（外加 2 字节域版本）；
//! - 遇到未知域版本或未知内部 `MWAS` 编解码版本时返回 [`ArmorDomain::Unknown`]，
//!   并在再次存档时原样保留字节，绝不静默丢弃或崩溃。
use crate::armor_sync::ArmorRecord;
use crate::fleet::{Fleet, State};
use crate::note::VehicleNote;
use mw_armor::codec::{decode_state, encode_state, ARMOR_CODEC_VERSION};
use mw_armor::config::ArmorBudgetConfig;
use mw_armor::state::ArmorState;
use mw_armor::types::ArmorError;
use mw_space_store::SpaceKey;

/// 写在载具 `VehicleNote::extensions` 中的装甲稀疏损伤域标签。
pub(crate) const ARMOR_TAG: &[u8] = b"mw:armor\0";

/// 当前装甲存档域封装格式版本号。
pub const ARMOR_DOMAIN_VERSION: u16 = 1;

/// `MWAS` 魔数（与 `mw-armor::codec` 保持一致，用于预判未知内部版本）。
const STATE_MAGIC: [u8; 4] = *b"MWAS";

/// 极简编码头长度（2 字节域版本 + 15 字节完好 `MWAS` 头）。
pub const MINIMAL_ARMOR_DOMAIN_BYTES: usize = 2 + 15;

/// 解析后的载具稀疏装甲存档域结果。
#[derive(Clone, Debug, PartialEq)]
pub enum ArmorDomain {
    /// 存档中不包含 `mw:armor\0` 域（旧档或从未写入过装甲域）。
    Absent,
    /// 已识别版本并成功解码的稀疏装甲状态。
    Known(Box<ArmorState>),
    /// 未知域版本或未知内部 `MWAS` 版本，原样保留原始域负载以便回写。
    Unknown {
        /// 读到的未知版本号。
        version: u16,
        /// 未经改动的原始域负载字节。
        raw: Vec<u8>,
    },
}

/// 将运行期稀疏 [`ArmorState`] 编码为带域版本号的紧凑字节流。
///
/// 完好无损状态仅生成 [`MINIMAL_ARMOR_DOMAIN_BYTES`]（17 字节）极简头信息。
#[must_use]
pub fn encode_armor_domain(state: &ArmorState) -> Vec<u8> {
    let inner = encode_state(state);
    let mut out = Vec::with_capacity(2 + inner.len());
    out.extend_from_slice(&ARMOR_DOMAIN_VERSION.to_le_bytes());
    out.extend_from_slice(&inner);
    out
}

/// 从带域版本号的字节流解码 [`ArmorDomain`]。
///
/// 未知域版本或未知内部 `MWAS` 版本返回 `Ok(ArmorDomain::Unknown { .. })`；
/// 截断、坏魔数、非有限浮点或超限等损坏输入返回 [`ArmorError::Codec`]。
///
/// # Errors
///
/// 负载截断或内容非法时返回 [`ArmorError::Codec`]。
pub fn decode_armor_domain(
    bytes: &[u8],
    budget: &ArmorBudgetConfig,
) -> Result<ArmorDomain, ArmorError> {
    let Some((ver_bytes, payload)) = bytes.split_first_chunk::<2>() else {
        return Err(ArmorError::Codec("装甲存档域版本字段截断".into()));
    };
    let domain_ver = u16::from_le_bytes(*ver_bytes);
    if domain_ver != ARMOR_DOMAIN_VERSION {
        return Ok(ArmorDomain::Unknown {
            version: domain_ver,
            raw: bytes.to_vec(),
        });
    }
    let upgraded = upgrade_armor_domain(domain_ver, payload);
    if let Some(unknown_codec_ver) = peek_unknown_codec_version(&upgraded) {
        return Ok(ArmorDomain::Unknown {
            version: unknown_codec_ver,
            raw: bytes.to_vec(),
        });
    }
    decode_state(&upgraded, budget).map(|st| ArmorDomain::Known(Box::new(st)))
}

/// 从扩展字节区提取并解码 `mw:armor\0` 域。
///
/// # Errors
///
/// 找到标签但外层长度截断或负载损坏时返回 [`ArmorError::Codec`]。
pub fn extract_armor(ext: &[u8], budget: &ArmorBudgetConfig) -> Result<ArmorDomain, ArmorError> {
    let Some((pos, body_len)) = find_armor_span(ext)? else {
        return Ok(ArmorDomain::Absent);
    };
    let start = pos + ARMOR_TAG.len() + 4;
    decode_armor_domain(&ext[start..start + body_len], budget)
}

/// 查询扩展区中 `mw:armor\0` 原始域负载字节数（不存在返回 `None`）。
#[must_use]
pub fn armor_domain_raw_size(ext: &[u8]) -> Option<usize> {
    find_armor_span(ext).ok().flatten().map(|(_, len)| len)
}

/// 写入或原地替换扩展区中的 `mw:armor\0` 块；若既有块为未知版本则原样保留。
pub(crate) fn embed_armor(ext: &mut Vec<u8>, state: &ArmorState) {
    if has_unknown_domain(ext) {
        return;
    }
    let body = encode_armor_domain(state);
    write_raw_domain(ext, &body);
}

/// 原样写入或替换 `mw:armor\0` 原始负载字节（用于保存已保留的未知版本域）。
pub(crate) fn write_raw_domain(ext: &mut Vec<u8>, raw_body: &[u8]) {
    remove_armor_block(ext);
    ext.extend_from_slice(ARMOR_TAG);
    ext.extend_from_slice(&(raw_body.len() as u32).to_le_bytes());
    ext.extend_from_slice(raw_body);
}

/// 存档前把指定载具的装甲侧车或未知版本域写入扩展区。
///
/// 完好且从未带未知版本的载具仅写入极简 17 字节头（`2 + 15`）。
pub(crate) fn embed_from_fleet(fleet: &Fleet, key: SpaceKey, ext: &mut Vec<u8>) {
    if let Some(record) = fleet.armor.get(&key) {
        if let Some(raw) = record.unknown_raw() {
            write_raw_domain(ext, raw);
            return;
        }
        embed_armor(ext, record.state());
        return;
    }
    if let Some(berth) = fleet.berths.get(&key) {
        if let State::Live(id) = berth.state {
            if let Some(live_state) = fleet.physics.armor_state(id) {
                embed_armor(ext, live_state);
                return;
            }
        }
    }
    if has_unknown_domain(ext) {
        return;
    }
    embed_armor(ext, &ArmorState::new());
}

impl VehicleNote {
    /// 解析扩展区中的 `mw:armor\0` 稀疏损伤存档域。
    ///
    /// # Errors
    ///
    /// 找到标签但负载损坏、截断或超限时返回 [`ArmorError::Codec`]。
    pub fn armor(&self, budget: &ArmorBudgetConfig) -> Result<ArmorDomain, ArmorError> {
        extract_armor(&self.extensions, budget)
    }
}

impl Fleet {
    /// 读档后把扩展区中的 `mw:armor\0` 稀疏损伤域或未知版本原始字节挂回载具侧车。
    pub(crate) fn restore_armor(&mut self, key: SpaceKey, ext: &[u8]) {
        let budget = crate::armor_fit::decode_budget();
        match extract_armor(ext, &budget) {
            Ok(ArmorDomain::Absent) => {}
            Ok(ArmorDomain::Known(state)) => {
                if !state.is_clean() || state.rev() > 0 {
                    self.armor.insert(key, ArmorRecord::from_restored(*state));
                }
            }
            Ok(ArmorDomain::Unknown { raw, .. }) => {
                self.armor.insert(key, ArmorRecord::from_unknown(raw));
            }
            Err(_) => {
                if let Ok(Some((pos, body_len))) = find_armor_span(ext) {
                    let start = pos + ARMOR_TAG.len() + 4;
                    let raw = ext[start..start + body_len].to_vec();
                    self.armor.insert(key, ArmorRecord::from_unknown(raw));
                }
            }
        }
    }

    /// 返回指定载具保留的未知版本原始装甲存档域字节（若有）。
    #[must_use]
    pub fn armor_unknown_domain(&self, key: SpaceKey) -> Option<&[u8]> {
        self.armor.get(&key).and_then(ArmorRecord::unknown_raw)
    }
}

/// 域版本升级钩子（当前仅 v1，后续引入 v2 时在此无损迁移）。
fn upgrade_armor_domain(_version: u16, payload: &[u8]) -> Vec<u8> {
    payload.to_vec()
}

fn peek_unknown_codec_version(payload: &[u8]) -> Option<u16> {
    if payload.len() < 6 || payload[0..4] != STATE_MAGIC {
        return None;
    }
    let ver = u16::from_le_bytes([payload[4], payload[5]]);
    (ver != ARMOR_CODEC_VERSION).then_some(ver)
}

fn has_unknown_domain(ext: &[u8]) -> bool {
    let Ok(Some((pos, body_len))) = find_armor_span(ext) else {
        return false;
    };
    let start = pos + ARMOR_TAG.len() + 4;
    let body = &ext[start..start + body_len];
    let Some((ver_bytes, payload)) = body.split_first_chunk::<2>() else {
        return false;
    };
    let domain_ver = u16::from_le_bytes(*ver_bytes);
    domain_ver != ARMOR_DOMAIN_VERSION || peek_unknown_codec_version(payload).is_some()
}

fn find_armor_span(ext: &[u8]) -> Result<Option<(usize, usize)>, ArmorError> {
    let Some(pos) = ext.windows(ARMOR_TAG.len()).position(|w| w == ARMOR_TAG) else {
        return Ok(None);
    };
    let len_start = pos + ARMOR_TAG.len();
    let len_end = len_start
        .checked_add(4)
        .filter(|&e| e <= ext.len())
        .ok_or_else(|| ArmorError::Codec("装甲存档域长度字段截断".into()))?;
    let body_len = u32::from_le_bytes(
        ext[len_start..len_end]
            .try_into()
            .map_err(|_| ArmorError::Codec("装甲存档域长度字段截断".into()))?,
    ) as usize;
    let total_end = len_end
        .checked_add(body_len)
        .filter(|&e| e <= ext.len())
        .ok_or_else(|| ArmorError::Codec("装甲存档域负载截断".into()))?;
    debug_assert!(total_end <= ext.len());
    Ok(Some((pos, body_len)))
}

fn remove_armor_block(ext: &mut Vec<u8>) {
    if let Ok(Some((pos, body_len))) = find_armor_span(ext) {
        let end = pos + ARMOR_TAG.len() + 4 + body_len;
        ext.drain(pos..end);
    }
}
