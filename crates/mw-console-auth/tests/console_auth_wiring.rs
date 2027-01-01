//! Cross-module wiring tests for pairing codes, device registry, token hashes, and codec framing.

use mw_console_auth::{
    AuthError, Devices, PairCodes, TokenHash, CODE_LEN, CODE_TTL_MS, IDLE_MS, MAX_AGE_MS,
    MAX_DEVICES, MAX_OPEN_CODES,
};

fn make_token(seed: u8) -> [u8; 32] {
    let mut token = [0u8; 32];
    for (i, slot) in token.iter_mut().enumerate() {
        *slot = seed.wrapping_add(i as u8).wrapping_mul(37);
    }
    token
}

#[test]
fn pairing_to_device_exchange_persists_without_leaking_secrets() {
    let mut codes = PairCodes::new();
    let mut devices = Devices::new();
    let account = 42u64;
    let rand = 0x12_3456_789Au64;
    let token = make_token(7);

    let code = codes.issue(account, rand, 1_000).unwrap();
    assert_eq!(code.len(), CODE_LEN);

    let redeemed = codes.redeem(&code.to_ascii_lowercase(), 2_000).unwrap();
    assert_eq!(redeemed, account);

    let device_id = devices.add(redeemed, "desk-client", &token, 2_000).unwrap();
    assert_eq!(device_id, 1);

    let code_bytes = codes.encode();
    let device_bytes = devices.encode();
    assert!(!code_bytes.windows(code.len()).any(|w| w == code.as_bytes()));
    assert!(!device_bytes.windows(token.len()).any(|w| w == token));

    let mut restored_codes = PairCodes::decode(&code_bytes).unwrap();
    let mut restored_devices = Devices::decode(&device_bytes).unwrap();

    assert_eq!(restored_codes.encode(), code_bytes);
    assert_eq!(restored_devices.encode(), device_bytes);
    assert_eq!(
        restored_codes.redeem(&code, 2_500),
        Err(AuthError::CodeUsed)
    );
    assert_eq!(
        restored_devices.authenticate(&token, 5_000),
        Ok((account, device_id))
    );
    assert_eq!(restored_devices.list(account)[0].last_used_ms, 5_000);
}

#[test]
fn pair_code_invalid_input_clock_rollback_and_prune_boundaries() {
    let mut codes = PairCodes::new();
    let issued_at = 10_000u64;
    let code = codes.issue(1, 0xAB, issued_at).unwrap();

    assert_eq!(codes.redeem("", issued_at), Err(AuthError::Unknown));
    assert_eq!(codes.redeem("ABCDEFG", issued_at), Err(AuthError::Unknown));
    assert_eq!(
        codes.redeem("ABCDEFGHI", issued_at),
        Err(AuthError::Unknown)
    );
    // 8 UTF-8 bytes containing a multi-byte non-ASCII character.
    let non_ascii = "äbcdefg";
    assert_eq!(non_ascii.len(), CODE_LEN);
    assert_eq!(codes.redeem(non_ascii, issued_at), Err(AuthError::Unknown));
    assert_eq!(codes.redeem("ZZZZZZZZ", issued_at), Err(AuthError::Unknown));

    assert_eq!(
        codes.redeem(&code, issued_at - 1),
        Err(AuthError::TimeWentBack)
    );

    // Pruning before TTL keeps the code redeemable.
    codes.prune(issued_at + CODE_TTL_MS - 1);
    assert_eq!(codes.redeem(&code, issued_at + CODE_TTL_MS - 1), Ok(1));

    // A used code blocks re-issue within TTL even for another account, until TTL elapses.
    assert_eq!(
        codes.issue(2, 0xAB, issued_at + CODE_TTL_MS - 1),
        Err(AuthError::CodeCollision)
    );
    codes.prune(issued_at + CODE_TTL_MS);
    let reissued = codes.issue(2, 0xAB, issued_at + CODE_TTL_MS).unwrap();
    assert_eq!(reissued, code);
    assert_eq!(codes.redeem(&reissued, issued_at + CODE_TTL_MS), Ok(2));
}

#[test]
fn pair_code_open_quota_is_scoped_per_account_and_survives_codec() {
    let mut codes = PairCodes::new();
    for i in 0..MAX_OPEN_CODES {
        codes.issue(10, i as u64, 500).unwrap();
    }
    assert_eq!(codes.issue(10, 99, 500), Err(AuthError::TooManyCodes));
    // A second account has an independent quota.
    codes.issue(20, 99, 500).unwrap();

    let decoded = PairCodes::decode(&codes.encode()).unwrap();
    let mut restored = decoded;
    assert_eq!(restored.issue(10, 100, 500), Err(AuthError::TooManyCodes));
}

#[test]
fn device_expiry_and_revocation_precedence_boundaries() {
    let start = 5_000u64;

    // Exact idle boundary succeeds; one millisecond later fails and latches ExpiredIdle.
    let mut idle = Devices::new();
    let t_idle = make_token(1);
    let id_idle = idle.add(1, "idle", &t_idle, start).unwrap();
    assert_eq!(
        idle.authenticate(&t_idle, start + IDLE_MS),
        Ok((1, id_idle))
    );
    assert_eq!(
        idle.authenticate(&t_idle, start + IDLE_MS + IDLE_MS),
        Ok((1, id_idle))
    );
    assert_eq!(
        idle.authenticate(&t_idle, start + IDLE_MS * 3 + 1),
        Err(AuthError::ExpiredIdle)
    );
    assert_eq!(
        idle.authenticate(&t_idle, start),
        Err(AuthError::ExpiredIdle)
    );

    // Exact max age boundary succeeds; exceeding both age and idle prefers ExpiredAge.
    let mut aged = Devices::new();
    let t_age = make_token(2);
    let id_age = aged.add(1, "age", &t_age, start).unwrap();
    assert_eq!(aged.authenticate(&t_age, start + IDLE_MS), Ok((1, id_age)));
    let mut step = start + IDLE_MS;
    while step + IDLE_MS <= start + MAX_AGE_MS {
        step += IDLE_MS;
        assert_eq!(aged.authenticate(&t_age, step), Ok((1, id_age)));
    }
    assert_eq!(
        aged.authenticate(&t_age, start + MAX_AGE_MS),
        Ok((1, id_age))
    );
    assert_eq!(
        aged.authenticate(&t_age, start + MAX_AGE_MS + 1),
        Err(AuthError::ExpiredAge)
    );

    // When both MAX_AGE_MS and IDLE_MS are exceeded at once, ExpiredAge wins.
    let mut both = Devices::new();
    let t_both = make_token(3);
    both.add(1, "both", &t_both, start).unwrap();
    assert_eq!(
        both.authenticate(&t_both, start + MAX_AGE_MS + 1),
        Err(AuthError::ExpiredAge)
    );

    // Revoked takes precedence over expiry and clock rollback.
    let mut revoked = Devices::new();
    let t_rev = make_token(4);
    let id_rev = revoked.add(1, "rev", &t_rev, start).unwrap();
    revoked.revoke(1, id_rev).unwrap();
    assert_eq!(
        revoked.authenticate(&t_rev, start - 1),
        Err(AuthError::Revoked)
    );
    assert_eq!(
        revoked.authenticate(&t_rev, start + MAX_AGE_MS + 1),
        Err(AuthError::Revoked)
    );
    // Unknown token always reports Unknown.
    assert_eq!(
        revoked.authenticate(&make_token(99), start),
        Err(AuthError::Unknown)
    );
}

#[test]
fn device_name_limit_account_isolation_and_idempotent_revocation() {
    let mut devices = Devices::new();

    // Exact 32-byte ASCII and multi-byte UTF-8 names succeed; 33 bytes fails without consuming IDs.
    let exact_ascii = "a".repeat(32);
    let exact_utf8 = "é".repeat(16);
    assert_eq!(exact_utf8.len(), 32);
    assert_eq!(
        devices.add(1, &"x".repeat(33), &make_token(10), 100),
        Err(AuthError::NameTooLong)
    );
    assert_eq!(devices.add(1, &exact_ascii, &make_token(10), 100), Ok(1));
    assert_eq!(devices.add(1, &exact_utf8, &make_token(11), 100), Ok(2));

    // Duplicate token fails without advancing ID counter.
    assert_eq!(
        devices.add(1, "dup", &make_token(10), 101),
        Err(AuthError::DuplicateToken)
    );
    assert_eq!(devices.add(1, "third", &make_token(12), 101), Ok(3));

    // Fill remaining slots for account 1; account 2 remains independent.
    for i in 3..MAX_DEVICES {
        devices
            .add(1, "slot", &make_token(20 + i as u8), 102)
            .unwrap();
    }
    assert_eq!(
        devices.add(1, "overflow", &make_token(40), 103),
        Err(AuthError::TooManyDevices)
    );
    assert_eq!(devices.add(2, "acct2", &make_token(41), 103), Ok(1));

    // Revoke is idempotent and scoped per account.
    assert_eq!(devices.revoke(1, 2), Ok(()));
    assert_eq!(devices.revoke(1, 2), Ok(()));
    assert_eq!(devices.revoke(999, 1), Err(AuthError::Unknown));
    assert_eq!(devices.revoke_all(999), 0);
    assert_eq!(devices.revoke_all(1), (MAX_DEVICES - 1) as u32);
    assert_eq!(devices.revoke_all(1), 0);

    let list_1 = devices.list(1);
    assert_eq!(list_1.len(), MAX_DEVICES);
    assert!(list_1.iter().all(|d| d.revoked));
    assert!(list_1.windows(2).all(|w| w[0].id < w[1].id));
    assert_eq!(devices.list(2).len(), 1);
    assert!(!devices.list(2)[0].revoked);
    assert!(devices.list(999).is_empty());
}

#[test]
fn codec_rejects_short_buffers_wrong_version_and_wrong_kind() {
    let devices = Devices::new();
    let codes = PairCodes::new();
    let d_bytes = devices.encode();
    let p_bytes = codes.encode();

    assert_eq!(Devices::decode(&[]).err(), Some(AuthError::Corrupt));
    assert_eq!(Devices::decode(&[1u8; 33]).err(), Some(AuthError::Corrupt));
    assert_eq!(
        PairCodes::decode(&[1u8; 33]).err(),
        Some(AuthError::Corrupt)
    );

    let mut bad_ver_d = d_bytes.clone();
    bad_ver_d[0] = 2;
    assert_eq!(Devices::decode(&bad_ver_d).err(), Some(AuthError::Version));

    let mut bad_ver_p = p_bytes.clone();
    bad_ver_p[0] = 0;
    assert_eq!(
        PairCodes::decode(&bad_ver_p).err(),
        Some(AuthError::Version)
    );

    assert_eq!(Devices::decode(&p_bytes).err(), Some(AuthError::Corrupt));
    assert_eq!(PairCodes::decode(&d_bytes).err(), Some(AuthError::Corrupt));
}

#[test]
fn deterministic_state_and_token_hash_properties() {
    fn build() -> (Vec<u8>, Vec<u8>) {
        let mut codes = PairCodes::new();
        let mut devices = Devices::new();
        let c1 = codes.issue(1, 111, 10).unwrap();
        let _c2 = codes.issue(2, 222, 20).unwrap();
        let acct = codes.redeem(&c1, 30).unwrap();
        let t1 = make_token(50);
        let t2 = make_token(51);
        devices.add(acct, "alpha", &t1, 30).unwrap();
        devices.add(2, "beta", &t2, 40).unwrap();
        devices.authenticate(&t1, 100).unwrap();
        devices.revoke(2, 1).unwrap();
        (codes.encode(), devices.encode())
    }

    assert_eq!(build(), build());

    let h1 = TokenHash::of(&make_token(1));
    let h2 = TokenHash::of(&make_token(2));
    assert_eq!(h1, TokenHash::of(&make_token(1)));
    assert_ne!(h1, h2);
    assert_eq!(h1.short().len(), 8);
    assert_eq!(format!("{h1:?}"), h1.short());
    assert!(h1
        .short()
        .chars()
        .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
    assert_eq!(h1.cmp(&h2), h1.0.cmp(&h2.0));
}
