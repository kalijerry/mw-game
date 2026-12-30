//! 分格罐附加在机器窗口里的指定状态与可选流体。

use mw_runtime::{Reader, Writer};

const MAGIC: &[u8] = b"MWCT1";

/// 一级分格罐窗口附加信息，与机器窗口的液槽按格号对齐。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompartmentTankSettings {
    /// 服务端登记的流体键。
    pub fluids: Vec<String>,
    /// 逐格的指定键（空串为自动）及预留毫升。
    pub cells: Vec<(String, u32)>,
}

impl CompartmentTankSettings {
    /// 编码进机器窗口已有的附加载荷。
    pub(super) fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u32(self.fluids.len() as u32);
        for key in &self.fluids {
            w.str(key);
        }
        w.u8(self.cells.len() as u8);
        for (key, reserved) in &self.cells {
            w.str(key).u32(*reserved);
        }
        let mut bytes = MAGIC.to_vec();
        bytes.extend(w.finish());
        bytes
    }

    /// 读取分格设置。不是分格罐的载荷时返回 `Ok(None)`。
    pub fn decode(bytes: &[u8]) -> Result<Option<Self>, String> {
        let Some(bytes) = bytes.strip_prefix(MAGIC) else {
            return Ok(None);
        };
        let mut r = Reader::new(bytes);
        let count = r.u32()? as usize;
        if count > bytes.len() / 4 {
            return Err("分格储罐流体登记表长度无效".into());
        }
        let mut fluids = Vec::new();
        for _ in 0..count {
            fluids.push(r.str()?.to_owned());
        }
        let mut cells = Vec::new();
        for _ in 0..r.u8()? {
            cells.push((r.str()?.to_owned(), r.u32()?));
        }
        if !r.is_empty() {
            return Err("分格储罐窗口有多余数据".into());
        }
        Ok(Some(Self { fluids, cells }))
    }
}
