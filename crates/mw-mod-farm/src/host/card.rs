//! 准星信息卡要的一块耕地读数，和它在线上的编码：联机时客户端本机没有农田状态，向服务端问。

use super::{FarmHost, FieldCrop, FIELD_CROPS};
use crate::CellView;
use mw_crops::{Block, PlotState, Traits};
use mw_world::BlockPos;

const MAGIC: &[u8; 4] = b"MWFC";

/// 一块耕地此刻的读数。
#[derive(Clone, Debug)]
pub struct FarmCard {
    /// 养分和植株状态。解码回来的缺水缺肥等原因只保留种类。
    pub cell: CellView,
    /// 种着的作物。
    pub crop: Option<&'static FieldCrop>,
    /// 植株性状。
    pub traits: Option<Traits>,
}

impl FarmHost {
    /// `pos` 这块地的读数；`pos` 是耕地上方那株时读下面那格。
    pub fn card(&self, pos: BlockPos) -> Option<FarmCard> {
        let (at, cell) = [pos, pos.offset([0, -1, 0])]
            .into_iter()
            .find_map(|at| Some((at, self.cell(at)?)))?;
        Some(FarmCard {
            cell,
            crop: self.crop_at(at),
            traits: self.traits_at(at),
        })
    }
}

impl FarmCard {
    /// 这段查询回复是不是耕地读数。
    pub fn is_farm_card(bytes: &[u8]) -> bool {
        bytes.starts_with(MAGIC)
    }

    /// 编码：标记、养分、阶段、状态、作物序号、性状，最后是基质名。
    pub fn encode(&self) -> Vec<u8> {
        let mut substrate = "";
        let (state, stage) = match &self.cell.state {
            None => (0, 0),
            Some(PlotState::Mature) => (1, 0),
            Some(PlotState::Growing { stage, .. }) => (2, *stage),
            Some(PlotState::Blocked(Block::Dry)) => (3, 0),
            Some(PlotState::Blocked(Block::Dark)) => (4, 0),
            Some(PlotState::Blocked(Block::Climate(_))) => (5, 0),
            Some(PlotState::Blocked(Block::Nutrient { .. })) => (6, 0),
            Some(PlotState::Blocked(Block::Substrate(name))) => {
                substrate = name;
                (7, 0)
            }
        };
        let crop = self.crop.and_then(|c| {
            let at = FIELD_CROPS.iter().position(|f| f.id == c.id)?;
            u8::try_from(at).ok()
        });
        let t = self.traits;
        let mut out = MAGIC.to_vec();
        out.extend_from_slice(&self.cell.nutrient.to_le_bytes());
        out.extend([self.cell.stage, state, stage, crop.unwrap_or(u8::MAX)]);
        out.push(u8::from(t.is_some()));
        out.extend(t.map_or([0; 3], |t| [t.growth, t.fruit, t.resist]));
        out.extend_from_slice(substrate.as_bytes());
        out
    }

    /// 解码；标记、长度或状态不对时为 `None`。
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let rest = bytes.strip_prefix(MAGIC)?;
        let (nutrient, rest) = rest.split_first_chunk::<4>()?;
        let (head, substrate) = rest.split_first_chunk::<8>()?;
        let [shown, state, stage, crop, has_traits, growth, fruit, resist] = *head;
        let blocked = |b| Some(PlotState::Blocked(b));
        let state = match state {
            0 => None,
            1 => Some(PlotState::Mature),
            2 => Some(PlotState::Growing { stage, due_ms: 0 }),
            3 => blocked(Block::Dry),
            4 => blocked(Block::Dark),
            5 => blocked(Block::Climate(Vec::new())),
            6 => blocked(Block::Nutrient { need: 0, have: 0 }),
            7 => blocked(Block::Substrate(
                std::str::from_utf8(substrate).ok()?.into(),
            )),
            _ => return None,
        };
        Some(Self {
            cell: CellView {
                nutrient: u32::from_le_bytes(*nutrient),
                state,
                stage: shown,
            },
            crop: FIELD_CROPS.get(usize::from(crop)),
            traits: (has_traits == 1).then_some(Traits {
                growth,
                fruit,
                resist,
            }),
        })
    }
}
