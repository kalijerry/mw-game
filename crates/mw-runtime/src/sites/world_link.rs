//! 站点与世界之间的“请求—答复”接口：站点不碰世界，只把想读写的格子排成请求，宿主取走执行，再用普通站点命令答复。
//! 单机与服务端共用同一套文本命令，服务端把写请求走自己的授权与交接日志，站点代码不变。
//!
//! 流程：站点在 `edit` 或 `advance` 里往自己的 [`Outbox`] 排请求，视图实现 [`WorldRequests`] 把它们露出来；
//! 宿主按站点位置升序、编号升序逐条执行：
//! - [`WorldRequest::Read`]：读取相对站点位置的若干格，答复命令 `world 编号 方块名…`（读不到写 `?`）；
//! - [`WorldRequest::Write`]：把相对位置的格子换成指定方块，答复命令 `done 编号 0|1`；
//!   带 `expect` 时原方块必须与之相同才写（防止别人已改过），不符答复 `0`。
//!
//! 站点用 [`Outbox::take_read`] 与 [`Outbox::take_write`] 认领答复，编号不对或重复答复都报错、不改状态。请求随站点存档
//! （[`Outbox::encode_into`] / [`Outbox::decode_from`]），读档后宿主会再次看到未答复的请求；写请求可能已执行而答复丢失，
//! 所以必须带 `expect`：重复执行时原方块不符，答复失败，不会写两次。

mod stocked;
use crate::sites::{parse, SiteViews};
use crate::BlockPos;
pub use stocked::Stocked;
mod encode_into;

/// 一条世界请求。位置都是相对站点所在格的偏移。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorldRequest {
    /// 读取若干格的方块名。
    Read {
        /// 站点内唯一的编号。
        id: u32,
        /// 相对偏移，至多 [`MAX_READ`] 个。
        offsets: Vec<[i32; 3]>,
    },
    /// 把一格换成指定方块。
    Write {
        /// 站点内唯一的编号。
        id: u32,
        /// 相对偏移。
        offset: [i32; 3],
        /// 新方块名。
        block: String,
        /// 要求的原方块名；不符就不写。
        expect: Option<String>,
    },
}

/// 一条读请求最多读的格数。
pub const MAX_READ: usize = 64;
/// 站点同时挂着的请求数上限。
pub const MAX_PENDING: usize = 16;

/// 视图实现它，宿主据此取请求。
pub trait WorldRequests {
    /// 当前未答复的请求，按编号升序。
    fn world_requests(&self) -> Vec<WorldRequest>;
}

/// 从运行时世界里取出某个站点系统挂着的请求，按站点位置升序。
pub type CollectRequests = fn(&crate::World) -> Vec<(BlockPos, Vec<WorldRequest>)>;

/// [`CollectRequests`] 的通用实现：`V` 是该站点的视图类型。
pub fn collect<V: WorldRequests + Send + Sync + 'static>(
    world: &crate::World,
) -> Vec<(BlockPos, Vec<WorldRequest>)> {
    let Some((_, views)) = world.snapshot::<SiteViews<V>>() else {
        return Vec::new();
    };
    views
        .iter()
        .map(|(p, v)| (*p, v.world_requests()))
        .filter(|(_, r)| !r.is_empty())
        .collect()
}

/// 视图实现它，宿主据此把当前是否下雨告诉关心天气的站点（只读，命令 `rain 0|1`）。
pub trait RainAware {
    /// 站点上次听到的下雨状态；不关心天气返回 `None`。
    fn rain_seen(&self) -> Option<bool>;
}

/// 视图实现它，宿主据此把站点所在地的气候告诉它（命令 `climate 温度档 湿度档`）。
pub trait ClimateAware {
    /// 站点现在按什么气候算。
    fn climate_seen(&self) -> (u8, u8);
}

/// 站点自己的请求箱：排请求、认领答复、随存档。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outbox {
    next: u32,
    pending: Vec<WorldRequest>,
}

impl Outbox {
    fn room(&self) -> Result<u32, String> {
        if self.pending.len() >= MAX_PENDING {
            return Err("世界请求太多，等宿主处理".into());
        }
        Ok(self.next)
    }

    /// 排一条读请求，返回编号。
    pub fn read(&mut self, offsets: Vec<[i32; 3]>) -> Result<u32, String> {
        let id = self.room()?;
        if offsets.is_empty() || offsets.len() > MAX_READ {
            return Err("读请求的格数应在 1 至 64 之间".into());
        }
        self.next += 1;
        self.pending.push(WorldRequest::Read { id, offsets });
        Ok(id)
    }

    /// 排一条写请求，返回编号。方块名必须是合法标识。
    pub fn write(
        &mut self,
        offset: [i32; 3],
        block: &str,
        expect: Option<&str>,
    ) -> Result<u32, String> {
        let id = self.room()?;
        if !crate::valid_id(block) || expect.is_some_and(|e| !crate::valid_id(e)) {
            return Err("方块标识无效".into());
        }
        self.next += 1;
        self.pending.push(WorldRequest::Write {
            id,
            offset,
            block: block.to_owned(),
            expect: expect.map(str::to_owned),
        });
        Ok(id)
    }

    /// 未答复的请求。
    pub fn pending(&self) -> &[WorldRequest] {
        &self.pending
    }

    /// 认领 `world 编号 方块名…` 答复：返回该读请求的偏移与方块名。编号不是读请求或名字个数不符报错，不动请求。
    pub fn take_read(&mut self, args: &[&str]) -> Result<(Vec<[i32; 3]>, Vec<String>), String> {
        let [id, names @ ..] = args else {
            return Err("答复缺少编号".into());
        };
        let id: u32 = parse(id)?;
        let at = self
            .pending
            .iter()
            .position(|r| matches!(r, WorldRequest::Read { id: i, .. } if *i == id))
            .ok_or("没有这条读请求")?;
        let WorldRequest::Read { offsets, .. } = &self.pending[at] else {
            unreachable!("上面已按读请求查找");
        };
        if offsets.len() != names.len() {
            return Err("答复的方块个数与请求不符".into());
        }
        let out = (
            offsets.clone(),
            names.iter().map(|s| (*s).to_owned()).collect(),
        );
        self.pending.remove(at);
        Ok(out)
    }

    /// 认领 `done 编号 0|1` 答复：返回该写请求与是否成功。
    pub fn take_write(&mut self, args: &[&str]) -> Result<(WorldRequest, bool), String> {
        let [id, ok] = args else {
            return Err("答复应为 编号 0|1".into());
        };
        let id: u32 = parse(id)?;
        let ok = match *ok {
            "0" => false,
            "1" => true,
            _ => return Err("答复结果应为 0 或 1".into()),
        };
        let at = self
            .pending
            .iter()
            .position(|r| matches!(r, WorldRequest::Write { id: i, .. } if *i == id))
            .ok_or("没有这条写请求")?;
        Ok((self.pending.remove(at), ok))
    }
}
