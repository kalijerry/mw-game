//! 可见玩家快照的编解码。
use super::*;

impl Presence {
    pub(super) fn encode_body(&self) -> Result<Vec<u8>, WireError> {
        if self.lease == 0 || self.players.len() > MAX_VISIBLE_PLAYERS {
            return Err(BadRun);
        }
        let mut out = Vec::new();
        put(&mut out, self.lease);
        put(&mut out, self.sequence);
        put(&mut out, u64::from(self.turn));
        // 看得见的人都在附近，位置写成和自己的差。
        let here = self.pose.write(Place::default(), &mut out)?;
        put(&mut out, self.players.len() as u64);
        let mut previous = 0;
        for player in &self.players {
            if player.id <= previous || !valid_player_name(&player.name) {
                return Err(BadRun);
            }
            previous = player.id;
            put(&mut out, player.id);
            bytes(&mut out, player.name.as_bytes());
            player.pose.write(here, &mut out)?;
        }
        held::write(&mut out, self.held.as_ref())?;
        armor::write(&mut out, self.armor.as_ref())?;
        pull::write(&mut out, self.why);
        dig::write_list(&mut out, self.dig.as_ref())?;
        locator::write(&mut out, self.locator.as_ref())?;
        wardrobe::write(&mut out, self.wardrobe.as_ref())?;
        Ok(out)
    }

    pub(super) fn read_body(input: &mut Input<'_>) -> Result<Self, WireError> {
        let lease = input.next_rev(0)?;
        let sequence = input.num()?;
        let turn = input.small()?;
        let (pose, here) = PlayerPose::read(Place::default(), input)?;
        let count = input.small()? as usize;
        if count > MAX_VISIBLE_PLAYERS {
            return Err(BadRun);
        }
        let mut players = Vec::with_capacity(count);
        let mut previous = 0;
        for _ in 0..count {
            let id = input.next_rev(previous)?;
            previous = id;
            let name = std::str::from_utf8(input.bytes()?).map_err(|_| BadRun)?;
            if !valid_player_name(name) {
                return Err(BadRun);
            }
            players.push(VisiblePlayer {
                id,
                name: name.to_owned(),
                pose: PlayerPose::read(here, input)?.0,
            });
        }
        let held = held::read(input)?;
        let armor = armor::read_optional(input)?;
        let why = pull::read_optional(input)?;
        let dig = dig::read_list_optional(input)?;
        let locator = locator::read_optional(input)?;
        let wardrobe = wardrobe::read_optional(input)?;
        Ok(Self {
            lease,
            sequence,
            turn,
            pose,
            players,
            held,
            armor,
            why,
            dig,
            locator,
            wardrobe,
        })
    }

    /// 编码可见玩家快照，拒绝重复编号。
    pub fn seal(&self) -> Result<Vec<u8>, WireError> {
        try_seal(WIRE_VERSION, Kind::Presence, &self.encode_body()?)
    }

    /// 全帧验证通过后才可用作替换基线。
    pub fn open(frame: &[u8]) -> Result<Self, WireError> {
        let mut input = payload(frame, Kind::Presence)?;
        let snap = Self::read_body(&mut input)?;
        input.end()?;
        Ok(snap)
    }
}
