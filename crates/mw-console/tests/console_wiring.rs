use mw_console::{
    authorize, risk, Budget, BudgetExhausted, ConsoleCommand, Denied, Envelope, Ledger,
    LedgerCheck, Limiter, ParseError, RateLimited, Risk, RiskCtx, Role, RoleTable, Scope, Stale,
    Standing, TeamDirectory, TicketError, Tickets, RETENTION_MS, TICKET_MS,
};
use mw_coord::Coord;
use std::collections::BTreeMap;

struct Directory {
    members: BTreeMap<(u64, u32), Standing>,
    public_bases: BTreeMap<(u32, u32), bool>,
}

impl TeamDirectory for Directory {
    fn standing(&self, account: u64, team: u32) -> Option<Standing> {
        self.members.get(&(account, team)).copied()
    }
    fn base_is_public(&self, team: u32, base: u32) -> bool {
        self.public_bases.get(&(team, base)).copied() == Some(true)
    }
}

#[derive(Debug, PartialEq, Eq)]
enum DispatchError {
    Parse(ParseError),
    NoAccess,
    Forbidden(Denied),
    StaleVersion(Stale),
    Conflict,
    ExpiredOp,
    RateLimited(RateLimited),
    Budget(BudgetExhausted),
    TicketRequired,
    Ticket(TicketError),
}

struct Gateway {
    roles: RoleTable,
    ledger: Ledger,
    limiter: Limiter,
    budget: Budget,
    tickets: Tickets,
    op_map: BTreeMap<(u64, u32, u64), u64>,
    next_op: BTreeMap<u64, u64>,
    version: u64,
}

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
    })
}

impl Gateway {
    fn new(per_min: u32, burst: u32, limit: u32, window_ms: u64, version: u64) -> Self {
        Self {
            roles: RoleTable::new(),
            ledger: Ledger::new(),
            limiter: Limiter::new(per_min, burst),
            budget: Budget::new(limit, window_ms),
            tickets: Tickets::new(),
            op_map: BTreeMap::new(),
            next_op: BTreeMap::new(),
            version,
        }
    }

    fn mapped_op(&mut self, account: u64, device: u32, local_op: u64) -> u64 {
        let key = (account, device, local_op);
        if let Some(&id) = self.op_map.get(&key) {
            return id;
        }
        let next = self.next_op.entry(account).or_insert(1);
        let id = *next;
        *next += 1;
        self.op_map.insert(key, id);
        id
    }

    fn cmd_hash(cmd: &ConsoleCommand) -> u64 {
        fnv1a(serde_json::to_string(cmd).expect("指令可序列化").as_bytes())
    }

    fn dispatch(
        &mut self,
        dir: &dyn TeamDirectory,
        raw_json: &str,
        risk_ctx: &RiskCtx,
        ticket: Option<u64>,
        now_ms: u64,
    ) -> Result<(Vec<u8>, bool), DispatchError> {
        let env = Envelope::from_json(raw_json).map_err(DispatchError::Parse)?;
        let role = self
            .roles
            .effective(dir, env.account, env.scope)
            .ok_or(DispatchError::NoAccess)?;
        authorize(role, &env.cmd).map_err(DispatchError::Forbidden)?;

        let op_id = self.mapped_op(env.account, env.device, env.op);
        let hash = fnv1a(env.to_json().as_bytes());
        match self.ledger.check(env.account, op_id, hash) {
            LedgerCheck::Replay(receipt) => return Ok((receipt, true)),
            LedgerCheck::Conflict => return Err(DispatchError::Conflict),
            LedgerCheck::Expired => return Err(DispatchError::ExpiredOp),
            LedgerCheck::New => {}
        }

        env.check_version(self.version)
            .map_err(DispatchError::StaleVersion)?;
        self.limiter
            .try_take(now_ms)
            .map_err(DispatchError::RateLimited)?;
        self.budget
            .try_take(now_ms)
            .map_err(DispatchError::Budget)?;

        if risk(&env.cmd, risk_ctx) == Risk::Confirm {
            let tid = ticket.ok_or(DispatchError::TicketRequired)?;
            let ch = Self::cmd_hash(&env.cmd);
            self.tickets
                .redeem(tid, env.device, ch, now_ms)
                .map_err(DispatchError::Ticket)?;
        }

        self.version += 1;
        let receipt = format!("ok:v{}:op{}", self.version, op_id).into_bytes();
        self.ledger
            .commit(env.account, op_id, hash, receipt.clone(), now_ms);
        Ok((receipt, false))
    }
}

fn demo_dir() -> Directory {
    Directory {
        members: BTreeMap::from([
            ((1, 7), Standing::Owner),
            ((2, 7), Standing::Member),
            ((3, 7), Standing::Guest),
        ]),
        public_bases: BTreeMap::from([((7, 1), true), ((7, 2), false)]),
    }
}

fn env_json(
    account: u64,
    device: u32,
    op: u64,
    base: u32,
    expect: Option<u64>,
    cmd: ConsoleCommand,
) -> String {
    Envelope {
        account,
        device,
        op,
        scope: Scope { team: 7, base },
        expect,
        cmd,
    }
    .to_json()
}

#[test]
fn dispatch_replay_preserves_receipt_and_skips_downstream_limits() {
    let dir = demo_dir();
    let mut gw = Gateway::new(1, 1, 1, 60_000, 10);
    let make = |qty| ConsoleCommand::PlaceOrder {
        recipe: "gear".into(),
        qty,
        deadline_ms: Some(90_000),
        desk: Some([Coord::MIN, 0, Coord::MAX]),
        terminal: None,
    };
    let raw = env_json(2, 100, 1, 1, Some(10), make(4));
    let (first, replayed) = gw
        .dispatch(&dir, &raw, &RiskCtx::default(), None, 1_000)
        .unwrap();
    assert!(!replayed);
    assert_eq!(first, b"ok:v11:op1");

    // 版本推进且限流、预算均已耗尽时，幂等重试仍直接返回原回执。
    let (second, replayed) = gw
        .dispatch(&dir, &raw, &RiskCtx::default(), None, 1_000)
        .unwrap();
    assert!(replayed);
    assert_eq!(second, first);
    assert_eq!(gw.version, 11);

    let conflict = env_json(2, 100, 1, 1, Some(10), make(5));
    assert_eq!(
        gw.dispatch(&dir, &conflict, &RiskCtx::default(), None, 1_001),
        Err(DispatchError::Conflict)
    );
}

#[test]
fn high_risk_command_enforces_auth_and_single_use_ticket_with_replay() {
    let dir = demo_dir();
    let mut gw = Gateway::new(10, 10, 10, 60_000, 1);
    let target_cmd = ConsoleCommand::SetTarget {
        item: "plate".into(),
        keep_at_least: 12,
        keep_at_most: Some(12),
        node: None,
        terminal: Some([-128 as Coord, 64 as Coord, 1_000_000_000_000 as Coord]),
    };
    let risk_ctx = RiskCtx {
        target_triggers_orders: true,
        ..RiskCtx::default()
    };

    // 普通成员在触及票据前被权限拒收；访客访问私有基地无权进入。
    let member_raw = env_json(2, 1, 1, 2, Some(1), target_cmd.clone());
    assert_eq!(
        gw.dispatch(&dir, &member_raw, &risk_ctx, None, 100),
        Err(DispatchError::Forbidden(Denied { need: Role::Manage }))
    );
    let guest_raw = env_json(3, 1, 1, 2, Some(1), target_cmd.clone());
    assert_eq!(
        gw.dispatch(&dir, &guest_raw, &risk_ctx, None, 100),
        Err(DispatchError::NoAccess)
    );

    // 队长缺票据被拒收且不提交台账；错设备核销失败。
    let owner_raw = env_json(1, 5, 1, 2, Some(1), target_cmd.clone());
    assert_eq!(
        gw.dispatch(&dir, &owner_raw, &risk_ctx, None, 100),
        Err(DispatchError::TicketRequired)
    );
    gw.tickets
        .issue(999, 5, Gateway::cmd_hash(&target_cmd), 100);
    let wrong_dev = env_json(1, 6, 1, 2, Some(1), target_cmd.clone());
    assert_eq!(
        gw.dispatch(&dir, &wrong_dev, &risk_ctx, Some(999), 101),
        Err(DispatchError::Ticket(TicketError::Mismatch))
    );

    // 有效期内首次核销成功，到期后幂等重试仍返回原回执；新操作复用票据失败。
    let (receipt, replayed) = gw
        .dispatch(&dir, &owner_raw, &risk_ctx, Some(999), 100 + TICKET_MS - 1)
        .unwrap();
    assert!(!replayed);
    let (retry, replayed) = gw
        .dispatch(&dir, &owner_raw, &risk_ctx, Some(999), 100 + TICKET_MS)
        .unwrap();
    assert!(replayed);
    assert_eq!(retry, receipt);
    let second_op = env_json(1, 5, 2, 2, Some(2), target_cmd);
    assert_eq!(
        gw.dispatch(&dir, &second_op, &risk_ctx, Some(999), 100 + TICKET_MS - 1),
        Err(DispatchError::Ticket(TicketError::Unknown))
    );
}

#[test]
fn validation_diagnose_and_snapshot_determinism() {
    use ParseError::*;
    for (raw, expected) in [
        ("[]", BadArgument),
        (
            r#"{"device":1,"op":1,"scope":{"team":1,"base":1},"cmd":{"type":"SaveBlueprint"}}"#,
            MissingField("account"),
        ),
        (
            r#"{"account":1,"device":1,"op":1,"scope":{"team":1,"base":1},"cmd":{}}"#,
            MissingField("type"),
        ),
        (
            r#"{"account":1,"device":1,"op":1,"scope":{"team":1,"base":1},"cmd":{"type":"PlaceOrder","recipe":"gear","qty":0}}"#,
            BadArgument,
        ),
        (
            r#"{"account":1,"device":1,"op":1,"scope":{"team":1,"base":1},"cmd":{"type":"SetTarget","item":"gear","keep_at_least":10,"keep_at_most":9}}"#,
            BadArgument,
        ),
    ] {
        assert_eq!(Envelope::from_json(raw), Err(expected));
    }

    // 不同插入顺序编码的快照必须逐字节一致，且过期清理后不可复活。
    let mut a = Ledger::new();
    let mut b = Ledger::new();
    a.commit(1, 2, 0x20, b"two".to_vec(), 50);
    a.commit(1, 1, 0x10, b"one".to_vec(), 50);
    b.commit(1, 1, 0x10, b"one".to_vec(), 50);
    b.commit(1, 2, 0x20, b"two".to_vec(), 50);
    assert_eq!(a.encode(), b.encode());

    a.prune(50 + RETENTION_MS);
    let restored = Ledger::decode(&a.encode()).unwrap();
    assert_eq!(restored.check(1, 1, 0x10), LedgerCheck::Expired);
    assert_eq!(restored.check(1, 2, 0x20), LedgerCheck::Expired);
    assert_eq!(restored.check(1, 3, 0x30), LedgerCheck::New);
}
