//! 默认逐条读取。重复测量先解码一次，复用设备与材质，重新投递相同的增量和姿态。
use mw_scene::delivery::{
    materials::TileSet,
    tape::{self, Draw, Entry},
    Batch,
};
use std::{env, fs::File, io::BufReader, path::Path};

enum Record {
    Set(u64, TileSet),
    Resources(Box<Batch>),
    Frame(Box<Draw>),
}

fn advance(id: &mut u64, by: u64) -> Result<(), String> {
    *id = id.checked_add(by).ok_or("回放代次溢出")?;
    Ok(())
}

pub(super) fn read(
    input: &Path,
    mut send: impl FnMut(Entry<'_>) -> Result<(), String>,
) -> Result<(), String> {
    let passes = env::var("MW_REPLAY_PASSES")
        .unwrap_or_else(|_| "1".into())
        .parse::<u32>()
        .ok()
        .filter(|p| *p > 0)
        .ok_or("MW_REPLAY_PASSES 需要正整数")?;
    let src = File::open(input).map_err(|e| e.to_string())?;
    let mut records = Vec::new();
    let mut status = Ok(());
    let (mut sets, mut worlds, mut frames) = (0, 0, 0);
    tape::replay(BufReader::new(src), |event| {
        if passes == 1 {
            if status.is_ok() {
                status = send(event);
            }
            return;
        }
        records.push(match event {
            Entry::Materials(id, t) => {
                sets += 1;
                Record::Set(id, t.clone())
            }
            Entry::Resources(b) => {
                worlds = worlds.max(b.stamp.world);
                Record::Resources(Box::new(b.clone()))
            }
            Entry::Frame(d) => {
                frames = frames.max(d.moment.frame);
                Record::Frame(Box::new(d.clone()))
            }
        });
    })
    .map_err(|e| e.to_string())?;
    status?;
    for pass in 0..passes {
        for record in &mut records {
            match record {
                Record::Set(id, tiles) => {
                    if pass == 0 || sets > 1 {
                        send(Entry::Materials(*id, tiles))?;
                    }
                }
                Record::Resources(b) => {
                    if pass > 0 {
                        advance(&mut b.stamp.world, worlds)?;
                    }
                    send(Entry::Resources(b))?;
                }
                Record::Frame(d) => {
                    if pass > 0 {
                        advance(&mut d.moment.resources.world, worlds)?;
                        advance(&mut d.moment.frame, frames)?;
                        d.receipt.resources = d.moment.resources;
                        d.receipt.frame = d.moment.frame;
                    }
                    send(Entry::Frame(d))?;
                }
            }
        }
    }
    Ok(())
}
