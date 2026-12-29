//! 玩家行为统计有界编解码与纯整数格式化辅助函数。

use crate::stats::{valid_stat_key, PlayerStats, MAX_STAT_KEYS};

/// 编码字节上限，防畸形输入放大内存。
pub const MAX_STATS_BYTES: usize = 512 * 1024;
const WIRE_MAGIC: &[u8; 4] = b"MWST";
const WIRE_VERSION: u32 = 1;

impl PlayerStats {
    /// 编码为带魔数与版本号的紧凑字节；全空返回空切片以保持旧分片兼容。
    /// 序列化失败或超过 [`MAX_STATS_BYTES`] 时返回错误，严禁静默覆盖为空字节。
    pub fn encode_bytes(&self) -> Result<Vec<u8>, String> {
        if self.is_empty() {
            return Ok(Vec::new());
        }
        let body = serde_json::to_vec(self).map_err(|e| format!("玩家统计序列化失败：{e}"))?;
        if body.len() + 8 > MAX_STATS_BYTES {
            return Err("玩家统计编码字节超过上限".into());
        }
        let mut out = Vec::with_capacity(body.len() + 8);
        out.extend_from_slice(WIRE_MAGIC);
        out.extend_from_slice(&WIRE_VERSION.to_le_bytes());
        out.extend_from_slice(&body);
        Ok(out)
    }

    /// 解码并严格校验字节长度、魔数、版本、键名与表项上限。
    pub fn decode_bytes(bytes: &[u8]) -> Result<Self, String> {
        if bytes.is_empty() {
            return Ok(Self::default());
        }
        if bytes.len() > MAX_STATS_BYTES || bytes.len() < 8 {
            return Err("玩家统计字节长度越界".into());
        }
        if &bytes[..4] != WIRE_MAGIC {
            return Err("玩家统计魔数无效".into());
        }
        let ver = u32::from_le_bytes(bytes[4..8].try_into().map_err(|_| "版本头损坏")?);
        if ver != WIRE_VERSION {
            return Err("玩家统计版本不受支持".into());
        }
        let parsed: Self =
            serde_json::from_slice(&bytes[8..]).map_err(|e| format!("玩家统计解码失败：{e}"))?;
        if parsed.blocks.len() > MAX_STAT_KEYS || parsed.mobs.len() > MAX_STAT_KEYS {
            return Err("玩家统计条目数超限".into());
        }
        if parsed
            .blocks
            .keys()
            .chain(parsed.mobs.keys())
            .any(|k| !valid_stat_key(k))
        {
            return Err("玩家统计包含非法键名".into());
        }
        Ok(parsed)
    }
}

/// 纯整数格式化游戏时长为 `HH:MM:SS`。
pub fn format_duration_ms(ms: u64) -> String {
    let total_sec = ms / 1000;
    let h = total_sec / 3600;
    let m = (total_sec % 3600) / 60;
    let s = total_sec % 60;
    format!("{h:02}:{m:02}:{s:02}")
}

/// 纯整数格式化距离毫米数为米或千米字符串（无浮点漂移）。
pub fn format_distance_mm(mm: u64) -> String {
    if mm >= 1_000_000 {
        let km_int = mm / 1_000_000;
        let km_frac = (mm % 1_000_000) / 10_000;
        format!("{km_int}.{km_frac:02} km")
    } else {
        let m_int = mm / 1000;
        let m_frac = (mm % 1000) / 10;
        if m_frac == 0 {
            format!("{m_int} m")
        } else {
            format!("{m_int}.{m_frac:02} m")
        }
    }
}
