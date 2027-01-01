//! 显式开启的本地场景采集。每行一个事件，顺序读取，无需游戏、存档或图形设备。
use super::{materials::TileSet, Batch, Catalog, Moment, Picture, Receipt, Stamp, VERSION};
use crate::{
    scene::{Cube, Frame},
    voxel::actors::ActorRenderInstance,
};
use serde::{Deserialize, Serialize};
use std::io::{self, BufRead, Write};

#[derive(Serialize, Deserialize)]
struct Header {
    scene_version: u32,
}

/// 读取后即可通过 picture 借用与在线路径相同的画面输入。
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Draw {
    pub moment: Moment,
    pub actors: Vec<ActorRenderInstance>,
    pub moving: Vec<Cube>,
    pub structures: Vec<Cube>,
    pub landscape: Vec<Cube>,
    pub revision: u64,
    pub receipt: Receipt,
}

impl Draw {
    pub fn picture<T>(&self, consume: impl FnOnce(Picture<'_>) -> T) -> T {
        let m = &self.moment;
        let frame = Frame {
            eye: m.view.eye.into(),
            forward: m.view.forward.into(),
            up: m.view.up.into(),
            seconds: m.seconds,
            landscape: &self.landscape,
            structures: &self.structures,
            moving: &self.moving,
            revision: self.revision,
            fov: m.view.fov_degrees,
            far: m.view.far,
        };
        consume(Picture {
            moment: m,
            actors: &self.actors,
            scene: &frame,
        })
    }
}

#[derive(Serialize)]
struct DrawRef<'a> {
    moment: &'a Moment,
    actors: &'a [ActorRenderInstance],
    moving: &'a [Cube],
    structures: &'a [Cube],
    landscape: &'a [Cube],
    revision: u64,
    receipt: Receipt,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum Output<'a> {
    Materials { source: u64, tiles: &'a TileSet },
    Resources(&'a Batch),
    Frame(DrawRef<'a>),
    End { resources: Stamp, frames: u64 },
}

/// 安装材质后再消费该世界的网格。多次安装按出现顺序替换。
#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Event {
    Materials { source: u64, tiles: TileSet },
    Resources(Batch),
    Frame(Box<Draw>),
    End { resources: Stamp, frames: u64 },
}

/// 回放时只在回调期间借用资源，网格随后移入清单。
pub enum Entry<'a> {
    Materials(u64, &'a TileSet),
    Resources(&'a Batch),
    Frame(&'a Draw),
}

pub struct Recorder<W: Write> {
    sink: W,
    stamp: Stamp,
    frames: u64,
}

fn write<W: Write, T: Serialize>(sink: &mut W, value: &T) -> io::Result<()> {
    serde_json::to_writer(&mut *sink, value)?;
    sink.write_all(b"\n")
}

impl<W: Write> Recorder<W> {
    pub fn new(mut sink: W) -> io::Result<Self> {
        write(
            &mut sink,
            &Header {
                scene_version: VERSION,
            },
        )?;
        Ok(Self {
            sink,
            stamp: Stamp::default(),
            frames: 0,
        })
    }
    pub fn materials(&mut self, source: u64, tiles: &TileSet) -> io::Result<()> {
        write(&mut self.sink, &Output::Materials { source, tiles })
    }
    pub fn resources(&mut self, batch: &Batch) -> io::Result<()> {
        write(&mut self.sink, &Output::Resources(batch))?;
        self.stamp = batch.stamp;
        Ok(())
    }
    pub fn frame(&mut self, p: &Picture<'_>, receipt: Receipt) -> io::Result<()> {
        let f = p.scene;
        let row = DrawRef {
            moment: p.moment,
            actors: p.actors,
            moving: f.moving,
            structures: f.structures,
            landscape: f.landscape,
            revision: f.revision,
            receipt,
        };
        write(&mut self.sink, &Output::Frame(row))?;
        self.frames += 1;
        Ok(())
    }
    pub fn finish(mut self) -> io::Result<W> {
        write(
            &mut self.sink,
            &Output::End {
                resources: self.stamp,
                frames: self.frames,
            },
        )?;
        self.sink.flush()?;
        Ok(self.sink)
    }
}

fn invalid(error: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error.to_string())
}

/// 返回最终清单。只在每批成功判旧后通知调用者，格式错误、截断和乱序会报错。
pub fn replay(input: impl BufRead, mut consume: impl FnMut(Entry<'_>)) -> io::Result<Catalog> {
    let mut lines = input.lines();
    let header: Header =
        serde_json::from_str(&lines.next().ok_or_else(|| invalid("missing header"))??)?;
    if header.scene_version != VERSION {
        return Err(invalid("unsupported scene version"));
    }
    let mut state = Catalog::default();
    let mut frames = 0;
    let mut last_frame = 0;
    let mut last = None;
    let mut end = false;
    for line in lines {
        let event: Event = serde_json::from_str(&line?)?;
        if end {
            return Err(invalid("unexpected trailing record"));
        }
        match event {
            Event::Resources(b) => {
                if b.full {
                    last = None;
                }
                state
                    .receive(b, |batch| consume(Entry::Resources(batch)))
                    .map_err(|e| invalid(format!("batch rejected: {e:?}")))?;
                continue;
            }
            Event::Frame(ref f) => {
                let m = &f.moment;
                if m.frame <= last_frame
                    || m.resources.world == 0
                    || m.resources != state.stamp()
                    || f.receipt.resources != m.resources
                    || f.receipt.frame != m.frame
                    || m.previous.is_some() && m.previous != last
                {
                    return Err(invalid("picture references a different scene"));
                }
                frames += 1;
                last_frame = m.frame;
                last = Some(m.view);
                consume(Entry::Frame(f));
            }
            Event::Materials { source, ref tiles } => {
                if !tiles.is_valid() {
                    return Err(invalid("invalid tiles"));
                }
                consume(Entry::Materials(source, tiles));
            }
            Event::End {
                resources,
                frames: n,
            } => {
                if resources != state.stamp() || n != frames {
                    return Err(invalid("incomplete scene"));
                }
                end = true;
            }
        }
    }
    if !end {
        return Err(invalid("truncated scene"));
    }
    Ok(state)
}
