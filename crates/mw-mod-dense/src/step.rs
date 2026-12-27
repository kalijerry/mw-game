//! 一台设备走一秒：取料开工、按规则推进、把成品或收回的粉放出来。

use crate::ids::DenseIds;
use crate::row::{Event, Row, Work};
use mw_endgame::dense_works::{PressEvent, Sinter, SinterEvent, MATERIALS};

impl Row {
    /// 走一整秒。
    pub fn second(&mut self, ids: &DenseIds) -> Option<Event> {
        if self.wait(ids).is_some() {
            return None;
        }
        let (press_rig, sinter_rig) = (self.press_rig(), self.sinter_rig());
        match self.work {
            Work::Press { set, job } => {
                let mut job = match job {
                    Some(job) => job,
                    None => {
                        let parts = ids.parts[usize::from(set.material)];
                        let powder = [parts.clean, parts.ordinary][usize::from(set.ordinary)];
                        self.with(|m| {
                            m.input.extract(powder, set.powder());
                            m.input.extract(ids.sleeve, 1);
                        });
                        set.start()
                    }
                };
                let event = job.second(&press_rig);
                let kept = event.is_none().then_some(job);
                self.work = Work::Press { set, job: kept };
                let event = event?;
                let parts = ids.parts[usize::from(job.material)];
                match event {
                    PressEvent::Pressed => {
                        self.made += 1;
                        self.owed.push((parts.blank, 1));
                    }
                    PressEvent::Cracked => {
                        let scrap = MATERIALS[usize::from(job.material)].scrap();
                        self.owed.extend([(parts.ordinary, scrap), (ids.sleeve, 1)]);
                    }
                }
                self.deliver();
                Some(Event::Press(job, event))
            }
            Work::Furnace { aim, last, job } => {
                let mut job = match job {
                    Some(job) => job,
                    None => {
                        let material = self.next_blank(ids, aim).ok()?;
                        let blank = ids.parts[usize::from(material)].blank;
                        self.with(|m| m.input.extract(blank, 1));
                        Sinter::new(material, aim, last)
                    }
                };
                let event = job.second(&sinter_rig);
                let ended = matches!(
                    event,
                    Some(SinterEvent::Done { .. } | SinterEvent::Scrapped)
                );
                self.work = Work::Furnace {
                    aim,
                    last: Some(job.aim),
                    job: (!ended).then_some(job),
                };
                if ended {
                    let parts = ids.parts[usize::from(job.material)];
                    let core = parts.cores[job.aim as usize];
                    match (event, core) {
                        (Some(SinterEvent::Done { .. }), Some(core)) => {
                            self.made += 1;
                            self.owed.push((core, 1));
                        }
                        _ => {
                            let scrap = MATERIALS[usize::from(job.material)].scrap();
                            self.owed.push((parts.ordinary, scrap));
                        }
                    }
                    self.owed.push((ids.hot_sleeve, 1));
                    self.deliver();
                }
                Some(Event::Sinter(job.aim, event?))
            }
        }
    }

    /// 把欠着的东西放进出料口。
    pub fn deliver(&mut self) {
        let mut owed = std::mem::take(&mut self.owed);
        owed.retain_mut(|(item, n)| {
            *n -= self.with(|m| m.output.insert(*item, *n)).unwrap_or(0);
            *n > 0
        });
        self.owed = owed;
    }
}
