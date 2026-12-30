//! [`ProcessWindow`] 的规范小端编码与解码。

use super::put_str;
use super::reader::Reader;
use crate::machine_window::{ProcessIssueRow, ProcessPortRow, ProcessWindow};
use mw_mod_structure::MAX_PARTICLE_ARRAY_CELLS;
use mw_world::{put_pos, take_pos, BlockPos};

const MAX_ISSUES: usize = 64;
const MAX_PORTS: usize = 64;
const MAX_CONTENTS: usize = 64;

pub(super) fn put_process(out: &mut Vec<u8>, process: Option<&ProcessWindow>) {
    let Some(p) = process else {
        out.push(0);
        return;
    };
    // 标记 2 在原有工艺窗口内容末尾附带微粒阵列的当前读数。
    let running_cells = p
        .particle_array_running_cells
        .filter(|&cells| cells <= MAX_PARTICLE_ARRAY_CELLS && u32::from(cells) <= p.slots);
    out.push(if running_cells.is_some() { 2 } else { 1 });
    out.push(u8::from(p.formed));
    out.extend(p.segments.to_le_bytes());
    out.extend(p.slots.to_le_bytes());
    out.push(p.stall);
    out.extend(p.supply_buf.to_le_bytes());
    let issue_n = p.issues.len().min(MAX_ISSUES);
    out.push(issue_n as u8);
    for issue in p.issues.iter().take(issue_n) {
        let [x, y, z] = issue.pos;
        put_pos(out, BlockPos::new(x, y, z));
        put_str(out, &issue.expected);
        put_str(out, &issue.found);
    }
    let port_n = p.ports.len().min(MAX_PORTS);
    out.push(port_n as u8);
    for port in p.ports.iter().take(port_n) {
        out.push(port.kind);
        out.push(port.index);
        let [x, y, z] = port.pos;
        put_pos(out, BlockPos::new(x, y, z));
        let content_n = port.contents.len().min(MAX_CONTENTS);
        out.push(content_n as u8);
        for (key, n, is_fluid) in port.contents.iter().take(content_n) {
            put_str(out, key);
            out.extend(n.to_le_bytes());
            out.push(u8::from(*is_fluid));
        }
    }
    if let Some(cells) = running_cells {
        out.push(cells);
    }
}

impl Reader<'_> {
    pub(super) fn process(&mut self) -> Result<Option<ProcessWindow>, String> {
        let has_running_cells = match self.u8()? {
            0 => return Ok(None),
            1 => false,
            2 => true,
            _ => return Err("工艺结构标记不对".into()),
        };
        let formed = match self.u8()? {
            0 => false,
            1 => true,
            _ => return Err("工艺结构成形标记不对".into()),
        };
        let segments = self.u32()?;
        let slots = self.u32()?;
        let stall = self.u8()?;
        if !ProcessWindow::valid_stall(stall, formed, segments) {
            return Err("工艺结构停工原因无效".into());
        }
        let supply_buf = self.u32()?;
        let issue_n = usize::from(self.u8()?);
        if issue_n > MAX_ISSUES {
            return Err("工艺结构缺块数过多".into());
        }
        let mut issues = Vec::with_capacity(issue_n);
        for _ in 0..issue_n {
            let pos = take_pos(&mut self.0).map_err(|_| "长度")?;
            let expected = self.str()?;
            let found = self.str()?;
            issues.push(ProcessIssueRow {
                pos: [pos.x, pos.y, pos.z],
                expected,
                found,
            });
        }
        let port_n = usize::from(self.u8()?);
        if port_n > MAX_PORTS {
            return Err("工艺结构口位数过多".into());
        }
        let mut ports = Vec::with_capacity(port_n);
        for _ in 0..port_n {
            let kind = self.u8()?;
            if kind > 6 {
                return Err("工艺结构口位种类无效".into());
            }
            let index = self.u8()?;
            let pos = take_pos(&mut self.0).map_err(|_| "长度")?;
            let content_n = usize::from(self.u8()?);
            if content_n > MAX_CONTENTS {
                return Err("工艺结构口位内容过多".into());
            }
            let mut contents = Vec::with_capacity(content_n);
            for _ in 0..content_n {
                let key = self.str()?;
                let n = self.u32()?;
                let is_fluid = match self.u8()? {
                    0 => false,
                    1 => true,
                    _ => return Err("工艺结构流体标记不对".into()),
                };
                contents.push((key, n, is_fluid));
            }
            ports.push(ProcessPortRow {
                kind,
                index,
                pos: [pos.x, pos.y, pos.z],
                contents,
            });
        }
        let particle_array_running_cells = if has_running_cells {
            let cells = self.u8()?;
            if cells > MAX_PARTICLE_ARRAY_CELLS || u32::from(cells) > slots {
                return Err("微粒阵列运行单元数超出上限".into());
            }
            Some(cells)
        } else {
            None
        };
        Ok(Some(ProcessWindow {
            formed,
            segments,
            slots,
            particle_array_running_cells,
            stall,
            issues,
            ports,
            supply_buf,
        }))
    }
}
