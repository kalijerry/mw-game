//! 装备与背包状态的版本化 JSON 字节编解码与有效性校验接口。
use serde::{de::DeserializeOwned, Serialize};
/// 支持版本化字节序列化、反序列化与不变量校验的装备状态。
pub trait WearState: Serialize + DeserializeOwned + Sized {
    /// 校验状态内部不变量是否合法；默认返回 `true`。
    fn valid(&self) -> bool {
        true
    }
    /// 将状态编码为带版本号前缀的字节序列。
    fn encode(&self) -> Vec<u8> {
        let mut bytes = vec![1];
        serde_json::to_writer(&mut bytes, self).expect("integer wear data");
        bytes
    }
    /// 校验版本前缀并从字节序列解码状态，同时执行 [`WearState::valid`] 校验。
    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let Some((&1, data)) = bytes.split_first() else {
            return Err("存档版本不匹配".into());
        };
        let state: Self = serde_json::from_slice(data).map_err(|e| e.to_string())?;
        if !state.valid() {
            return Err("装备数据无效".into());
        }
        Ok(state)
    }
}
