//! 从 `host` 拆出：`save`、`settled`、`server_command` 等。

use super::*;

impl Host {
    pub(crate) fn save(&self, dir: &Path) -> Result<(), String> {
        match &self.link {
            Link::Local(l) => l.save(dir),
            Link::Remote(_) => Err("远端联机模式由服务端负责存档".to_owned()),
        }
    }

    pub(crate) fn settled(&self) -> bool {
        match &self.link {
            Link::Local(l) => self.opening.is_none() && l.pending.is_empty() && l.chest_wait == 0,
            Link::Remote(r) => r.settled(),
        }
    }

    pub(crate) fn server_command(&self, line: String) {
        match &self.link {
            Link::Local(l) => l.server_command(line),
            Link::Remote(r) => r.server_command(line),
        }
    }

    pub(crate) fn clear_replies(&mut self) {
        match &mut self.link {
            Link::Local(l) => l.replies.clear(),
            Link::Remote(r) => r.replies.clear(),
        }
    }

    pub(crate) fn pop_reply(&mut self) -> Option<(bool, String)> {
        match &mut self.link {
            Link::Local(l) => l.replies.pop(),
            Link::Remote(r) => r.replies.pop(),
        }
    }

    pub(crate) fn has_reply(&self) -> bool {
        match &self.link {
            Link::Local(l) => !l.replies.is_empty(),
            Link::Remote(r) => !r.replies.is_empty(),
        }
    }

    pub(crate) fn command(&mut self, cmd: RemoteCmd) -> Option<PredictionId> {
        match &mut self.link {
            Link::Local(l) => l.command(cmd),
            Link::Remote(r) => r.command(cmd),
        }
    }

    pub(crate) fn has_outcome(&self, key: &PredictionId) -> bool {
        match &self.link {
            Link::Local(l) => l.outcomes.contains_key(key),
            Link::Remote(r) => r.outcomes.contains_key(key),
        }
    }

    pub(crate) fn remove_outcome(&mut self, key: &PredictionId) -> Option<Result<(), String>> {
        match &mut self.link {
            Link::Local(l) => l.outcomes.remove(key),
            Link::Remote(r) => r.outcomes.remove(key),
        }
    }

    pub(crate) fn query_chest(&mut self, pos: [Coord; 3]) {
        match &mut self.link {
            Link::Local(l) => l.query_chest(pos),
            Link::Remote(r) => r.query_chest(pos),
        }
    }

    pub(crate) fn query_machine(&mut self, pos: [Coord; 3]) {
        match &mut self.link {
            Link::Local(l) => l.query_machine(pos),
            Link::Remote(r) => r.query_machine(pos),
        }
    }

    pub(crate) fn has_machine(&self, pos: [Coord; 3]) -> bool {
        match &self.link {
            Link::Local(l) => l.machine.as_ref().is_some_and(|(p, _)| *p == pos),
            Link::Remote(r) => r.machine.as_ref().is_some_and(|(p, _)| *p == pos),
        }
    }

    pub(crate) fn take_machine(&mut self) -> Option<([Coord; 3], Option<Vec<u8>>)> {
        match &mut self.link {
            Link::Local(l) => l.machine.take(),
            Link::Remote(r) => r.machine.take(),
        }
    }
}
