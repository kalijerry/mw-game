use mw_accounts::{
    Accounts, AuthError, FileAccounts, Kind, Offline, Policy, Request, Session, FIRST_GUEST,
    FIRST_PLAYER,
};
use std::fs;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

const T0: Duration = Duration::ZERO;
static NEXT_ID: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let name = format!("mw-accounts-wiring-{}-{label}-{id}", std::process::id());
        let path = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create temp dir");
        Self(path)
    }
    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn fast_policy() -> Policy {
    Policy {
        iterations: NonZeroU32::new(1_000).expect("non-zero"),
        ..Policy::default()
    }
}

fn req<'a>(kind: Kind, name: &'a str, password: &'a str, invite: &'a str) -> Request<'a> {
    Request {
        kind,
        name,
        password,
        invite,
    }
}

fn reg(a: &dyn Accounts, name: &str, pw: &str, inv: &str) -> Result<Session, AuthError> {
    a.authenticate(&req(Kind::Register, name, pw, inv), T0)
}

fn login(a: &dyn Accounts, name: &str, pw: &str, now: Duration) -> Result<Session, AuthError> {
    a.authenticate(&req(Kind::Login, name, pw, ""), now)
}

fn err_of<T>(r: Result<T, AuthError>, expected: AuthError) {
    assert_eq!(r.err(), Some(expected));
}

fn sha256(token: &[u8; 32]) -> [u8; 32] {
    #[rustfmt::skip]
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    #[rustfmt::skip]
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let mut block = [0u8; 64];
    block[..32].copy_from_slice(token);
    block[32] = 0x80;
    block[56..].copy_from_slice(&(256u64).to_be_bytes());
    let mut w = [0u32; 64];
    for i in 0..16 {
        w[i] = u32::from_be_bytes(block[i * 4..i * 4 + 4].try_into().expect("word"));
    }
    for i in 16..64 {
        let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
        let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
        w[i] = [w[i - 16], s0, w[i - 7], s1]
            .into_iter()
            .fold(0u32, u32::wrapping_add);
    }
    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
    for i in 0..64 {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let t1 = [hh, s1, (e & f) ^ ((!e) & g), K[i], w[i]]
            .into_iter()
            .fold(0u32, u32::wrapping_add);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let t2 = s0.wrapping_add((a & b) ^ (a & c) ^ (b & c));
        (hh, g, f, e, d, c, b, a) = (g, f, e, d.wrapping_add(t1), c, b, a, t1.wrapping_add(t2));
    }
    for (slot, delta) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
        *slot = slot.wrapping_add(delta);
    }
    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

fn check_corrupt(path: &Path, raw: &str) {
    assert_eq!(fs::read_to_string(path).expect("read corrupt"), raw);
}

#[test]
fn trait_object_polymorphism_and_non_overlapping_ids() {
    let dir = TempDir::new("poly");
    let accounts_file = FileAccounts::open(dir.file("accounts.txt"), fast_policy()).unwrap();
    let guests_file = Offline::load(dir.file("guests.txt")).unwrap();
    guests_file.open("", "HostOwner");

    let backends: [&dyn Accounts; 2] = [&accounts_file, &guests_file];
    let r = req(Kind::Register, "Alice", "pass-phrase-9", "invite-alpha");
    let s1 = backends[0].authenticate(&r, T0).unwrap();
    let s2 = login(backends[1], "Bob", "", T0).unwrap();

    let (r_dbg, s_dbg) = (format!("{r:?}"), format!("{s1:?}"));
    assert!(!r_dbg.contains("pass-phrase-9") && !r_dbg.contains("invite-alpha"));
    assert!(r_dbg.contains("Alice") && s_dbg.contains("Alice") && !s_dbg.contains("token"));
    assert_eq!((s1.player, s2.player), (FIRST_PLAYER, FIRST_GUEST));
    assert!(backends[0].is_member(s1.player) && !backends[0].is_member(s2.player));
    assert!(backends[1].is_member(s2.player) && !backends[1].is_member(s1.player));
    assert_eq!(backends[0].members(), vec![FIRST_PLAYER]);
    assert_eq!(backends[1].members(), vec![FIRST_GUEST]);
    assert_eq!(backends[0].name_of(s1.player).as_deref(), Some("Alice"));
    assert_eq!(backends[1].name_of(s2.player).as_deref(), Some("Bob"));
    assert_eq!(backends[0].resolve(&sha256(&s1.token)), Some(FIRST_PLAYER));
    assert_eq!(backends[1].resolve(&sha256(&s2.token)), Some(FIRST_GUEST));
    assert_eq!(backends[0].resolve(&[0; 32]), None);

    for err in [
        AuthError::Credentials,
        AuthError::NameTaken,
        AuthError::BadName,
        AuthError::BadPassword,
        AuthError::Invite,
        AuthError::Locked,
        AuthError::Full,
        AuthError::Storage,
    ] {
        assert!(!err.to_string().is_empty());
    }
}

#[test]
fn file_accounts_lifecycle_persistence_and_redaction() {
    let dir = TempDir::new("file-persist");
    let path = dir.file("accounts.db");
    let store = FileAccounts::open(&path, fast_policy()).unwrap();
    assert_eq!(store.path(), path.as_path());
    assert!(store.members().is_empty());

    let a = reg(&store, "林间", "timber-1", "").unwrap();
    let b = reg(&store, "Stone_2", "granite-2", "").unwrap();
    assert_eq!((a.player, b.player), (FIRST_PLAYER, FIRST_PLAYER + 1));
    let disk = fs::read_to_string(&path).unwrap();
    assert!(!disk.contains("timber-1") && !disk.contains("granite-2"));

    let reloaded = FileAccounts::open(&path, fast_policy()).unwrap();
    assert_eq!(reloaded.members(), vec![FIRST_PLAYER, FIRST_PLAYER + 1]);
    assert_eq!(reloaded.resolve(&sha256(&a.token)), Some(FIRST_PLAYER));
    assert_eq!(reloaded.resolve(&sha256(&b.token)), Some(FIRST_PLAYER + 1));
    let again = login(&reloaded, "stone_2", "granite-2", T0).unwrap();
    assert_eq!((again.player, again.name.as_str()), (b.player, "Stone_2"));
    assert_ne!(again.token, b.token);
    assert_eq!(reloaded.resolve(&sha256(&again.token)), Some(b.player));
    assert_eq!(reloaded.resolve(&sha256(&b.token)), Some(b.player));
}

#[test]
fn file_accounts_policy_validation_and_capacity() {
    let dir = TempDir::new("file-policy");
    let policy = Policy {
        invite: Some("join-key".into()),
        max_accounts: 1,
        ..fast_policy()
    };
    let s = FileAccounts::open(dir.file("accounts"), policy).unwrap();
    let (long_name, long_pw) = ("a".repeat(65), "p".repeat(129));
    err_of(reg(&s, "p1", "valid-pw", ""), AuthError::Invite);
    err_of(
        reg(&s, &long_name, "valid-pw", "join-key"),
        AuthError::BadName,
    );
    err_of(reg(&s, "x", "valid-pw", "join-key"), AuthError::BadName);
    err_of(
        reg(&s, "bad name", "valid-pw", "join-key"),
        AuthError::BadName,
    );
    err_of(reg(&s, "p1", "short", "join-key"), AuthError::BadPassword);
    err_of(reg(&s, "p1", &long_pw, "join-key"), AuthError::BadPassword);
    assert_eq!(
        reg(&s, "p1", "valid-pw", "join-key").unwrap().player,
        FIRST_PLAYER
    );
    err_of(reg(&s, "P1", "valid-pw", "join-key"), AuthError::NameTaken);
    err_of(reg(&s, "p2", "valid-pw", "join-key"), AuthError::Full);
    err_of(login(&s, "p1", "wrong-pw", T0), AuthError::Credentials);
    err_of(login(&s, "ghost", "valid-pw", T0), AuthError::Credentials);
    assert!(login(&s, "p1", "valid-pw", T0).is_ok());
}

#[test]
fn file_accounts_throttle_rotation_reset_and_corrupt_guard() {
    let dir = TempDir::new("file-ops");
    let s = FileAccounts::open(dir.file("accounts"), fast_policy()).unwrap();
    let first = reg(&s, "alpha", "pw-old", "").unwrap();
    let _beta = reg(&s, "beta", "pw-beta", "").unwrap();

    for _ in 0..5 {
        err_of(login(&s, "ALPHA", "bad-pw", T0), AuthError::Credentials);
    }
    err_of(login(&s, "alpha", "pw-old", T0), AuthError::Locked);
    assert!(login(&s, "beta", "pw-beta", T0).is_ok());

    let unlocked = Duration::from_secs(30);
    for _ in 0..7 {
        login(&s, "alpha", "pw-old", unlocked).unwrap();
    }
    let newest = login(&s, "alpha", "pw-old", unlocked).unwrap();
    assert_eq!(s.resolve(&sha256(&first.token)), None);
    assert_eq!(s.resolve(&sha256(&newest.token)), Some(first.player));

    err_of(s.reset_password("alpha", "bad"), AuthError::BadPassword);
    err_of(
        s.reset_password("missing", "pw-new"),
        AuthError::Credentials,
    );
    s.reset_password("ALPHA", "pw-new").unwrap();
    assert_eq!(s.resolve(&sha256(&newest.token)), None);
    err_of(
        login(&s, "alpha", "pw-old", unlocked),
        AuthError::Credentials,
    );
    assert!(login(&s, "alpha", "pw-new", unlocked).is_ok());

    let bad = dir.file("corrupt");
    fs::write(&bad, "malformed line\n").unwrap();
    assert!(FileAccounts::open(&bad, fast_policy()).is_err());
    check_corrupt(&bad, "malformed line\n");
}

#[test]
fn offline_lifecycle_online_guard_lockout_and_corrupt_guard() {
    let dir = TempDir::new("offline");
    let path = dir.file("guests");
    let g = Offline::load(&path).unwrap();
    assert!(Offline::valid_name("林间") && Offline::valid_name("A-1_b"));
    assert!(!Offline::valid_name("x") && !Offline::valid_name("bad name"));
    err_of(login(&g, "林间", "", T0), AuthError::Full);

    g.open("gate-key", "Host");
    err_of(login(&g, "bad name", "gate-key", T0), AuthError::BadName);
    err_of(login(&g, "host", "gate-key", T0), AuthError::NameTaken);
    let s1 = login(&g, "林间", "gate-key", T0).unwrap();
    let s2 = login(&g, "林间", "gate-key", T0).unwrap();
    assert_eq!((s1.player, s2.player), (FIRST_GUEST, FIRST_GUEST));
    assert_eq!(g.resolve(&sha256(&s1.token)), None);
    assert_eq!(g.resolve(&sha256(&s2.token)), Some(FIRST_GUEST));

    g.set_online(|p| p == FIRST_GUEST);
    err_of(login(&g, "林间", "gate-key", T0), AuthError::NameTaken);
    g.close();
    assert_eq!(g.resolve(&sha256(&s2.token)), None);
    err_of(login(&g, "林间", "gate-key", T0), AuthError::Full);

    let re = Offline::load(&path).unwrap();
    assert_eq!(re.members(), vec![FIRST_GUEST]);
    assert_eq!(re.name_of(FIRST_GUEST).as_deref(), Some("林间"));
    re.open("gate-key", "Host");
    for _ in 0..10 {
        err_of(login(&re, "guest2", "wrong", T0), AuthError::Credentials);
    }
    err_of(login(&re, "guest2", "gate-key", T0), AuthError::Locked);
    let s3 = login(&re, "guest2", "gate-key", Duration::from_secs(60)).unwrap();
    assert_eq!(s3.player, FIRST_GUEST + 1);

    let bad = dir.file("corrupt-guests");
    fs::write(&bad, "not-a-number name\n").unwrap();
    assert!(Offline::load(&bad).is_err());
    check_corrupt(&bad, "not-a-number name\n");
}
