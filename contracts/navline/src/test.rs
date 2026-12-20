#![cfg(test)]

use super::*;
use demo_token::{DemoToken, DemoTokenClient};
use mock_oracle::{MockOracle, MockOracleClient};
use nav_feed::{NavFeed, NavFeedClient};
use soroban_sdk::{
    testutils::{Address as _, Ledger},
    Address, Env, String, Symbol,
};

const UNIT: i128 = 10_000_000; // 1.0 with 7 decimals
const ORACLE_ONE: i128 = 100_000_000_000_000; // 1.0 with 14 decimals

struct Fixture {
    env: Env,
    user: Address,
    lender: Address,
    tbill: DemoTokenClient<'static>,
    dusd: DemoTokenClient<'static>,
    nav: NavFeedClient<'static>,
    oracle: MockOracleClient<'static>,
    line: NavLineClient<'static>,
}

fn setup() -> Fixture {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().set_timestamp(1_700_000_000);

    let admin = Address::generate(&env);
    let user = Address::generate(&env);
    let lender = Address::generate(&env);

    let tbill_id = env.register(
        DemoToken,
        (
            admin.clone(),
            7u32,
            String::from_str(&env, "Demo T-Bill"),
            String::from_str(&env, "tBILL"),
        ),
    );
    let dusd_id = env.register(
        DemoToken,
        (
            admin.clone(),
            7u32,
            String::from_str(&env, "Demo Dollar"),
            String::from_str(&env, "dUSD"),
        ),
    );
    let nav_id = env.register(NavFeed, (admin.clone(),));
    let oracle_id = env.register(MockOracle, (14u32,));
    let line_id = env.register(
        NavLine,
        (
            admin.clone(),
            tbill_id.clone(),
            dusd_id.clone(),
            nav_id.clone(),
            oracle_id.clone(),
            Symbol::new(&env, "USDC"),
            5_000u32,
            200u32,
            1_800u64,
            604_800u64,
        ),
    );

    let tbill = DemoTokenClient::new(&env, &tbill_id);
    let dusd = DemoTokenClient::new(&env, &dusd_id);
    let nav = NavFeedClient::new(&env, &nav_id);
    let oracle = MockOracleClient::new(&env, &oracle_id);
    let line = NavLineClient::new(&env, &line_id);

    tbill.mint(&user, &(2_000 * UNIT));
    dusd.mint(&lender, &(10_000 * UNIT));
    nav.set_nav(&UNIT);
    oracle.set_price(&ORACLE_ONE, &1_700_000_000);
    line.seed(&lender, &(5_000 * UNIT));

    Fixture {
        env,
        user,
        lender,
        tbill,
        dusd,
        nav,
        oracle,
        line,
    }
}

#[test]
fn deposit_draw_repay_withdraw() {
    let f = setup();
    f.line.deposit(&f.user, &(2_000 * UNIT));
    assert_eq!(f.line.max_draw(&f.user), 1_000 * UNIT);

    f.line.draw(&f.user, &(1_000 * UNIT));
    assert_eq!(f.dusd.balance(&f.user), 1_000 * UNIT);
    assert_eq!(f.line.get_position(&f.user).debt, 1_000 * UNIT);

    f.line.repay(&f.user, &(1_000 * UNIT));
    f.line.withdraw(&f.user, &(2_000 * UNIT));
    assert_eq!(f.tbill.balance(&f.user), 2_000 * UNIT);
    assert_eq!(f.line.get_position(&f.user).collateral, 0);
    let _ = f.lender;
}

#[test]
fn draw_above_half_is_rejected() {
    let f = setup();
    f.line.deposit(&f.user, &(2_000 * UNIT));
    let err = f.line.try_draw(&f.user, &(1_000 * UNIT + 1));
    assert!(err.is_err());
    assert_eq!(f.line.get_position(&f.user).debt, 0);
}

#[test]
fn bad_nav_blocks_the_draw_and_is_recorded() {
    let f = setup();
    f.line.deposit(&f.user, &(2_000 * UNIT));
    // A published value of 100, against a live dollar near 1, is the February failure mode.
    f.nav.set_nav(&(100 * UNIT));
    let check = f.line.note_price_check();
    assert!(!check.accepted);
    assert!(check.deviation_bps > 200);
    let err = f.line.try_draw(&f.user, &(100 * UNIT));
    assert!(err.is_err());
    assert_eq!(f.dusd.balance(&f.user), 0);
    let stored = f.line.last_check().unwrap();
    assert!(!stored.accepted);
}

#[test]
fn stale_oracle_blocks_the_draw() {
    let f = setup();
    f.line.deposit(&f.user, &(2_000 * UNIT));
    f.env.ledger().set_timestamp(1_700_000_000 + 1_801);
    // NAV is still inside its 7-day window. The oracle is not.
    f.nav.set_nav(&UNIT);
    let err = f.line.try_draw(&f.user, &(100 * UNIT));
    assert!(err.is_err());
}

#[test]
fn withdraw_while_in_debt_cannot_break_the_limit() {
    let f = setup();
    f.line.deposit(&f.user, &(2_000 * UNIT));
    f.line.draw(&f.user, &(1_000 * UNIT));
    let err = f.line.try_withdraw(&f.user, &UNIT);
    assert!(err.is_err());
    f.line.repay(&f.user, &(500 * UNIT));
    // 1,000 tBILL left supports 500 of debt. Withdrawing 1 more breaks it.
    let err = f.line.try_withdraw(&f.user, &(1_000 * UNIT + 1));
    assert!(err.is_err());
    f.line.withdraw(&f.user, &(1_000 * UNIT));
    assert_eq!(f.line.get_position(&f.user).collateral, 1_000 * UNIT);
}

#[test]
fn zero_debt_withdraw_does_not_need_a_fresh_price() {
    let f = setup();
    f.line.deposit(&f.user, &(100 * UNIT));
    f.nav.set_nav(&(100 * UNIT));
    f.line.withdraw(&f.user, &(100 * UNIT));
    assert_eq!(f.tbill.balance(&f.user), 2_000 * UNIT);
}

#[test]
fn oracle_near_one_dollar_still_passes() {
    let f = setup();
    f.line.deposit(&f.user, &(2_000 * UNIT));
    // 0.9997 at 14 decimals, the kind of print Reflector actually returns.
    f.oracle
        .set_price(&99_970_000_000_000, &f.env.ledger().timestamp());
    let check = f.line.quote();
    assert!(check.accepted);
    f.line.draw(&f.user, &(10 * UNIT));
    assert_eq!(f.dusd.balance(&f.user), 10 * UNIT);
}

#[test]
fn bookkeeper_draws_up_to_the_daily_cap_and_cannot_unlock() {
    let f = setup();
    let clerk = Address::generate(&f.env);
    f.line.deposit(&f.user, &(2_000 * UNIT));
    f.line.set_bookkeeper(&f.user, &clerk, &(200 * UNIT));

    f.line.draw_for(&clerk, &f.user, &(200 * UNIT));
    assert_eq!(f.dusd.balance(&f.user), 200 * UNIT);
    assert_eq!(f.line.get_position(&f.user).debt, 200 * UNIT);

    let over = f.line.try_draw_for(&clerk, &f.user, &UNIT);
    assert!(over.is_err());

    let unlock = f.line.try_withdraw(&clerk, &(100 * UNIT));
    assert!(unlock.is_err());
    assert_eq!(f.line.get_position(&f.user).collateral, 2_000 * UNIT);

    // The owner can still draw, and the owner can unlock only after repayment rules.
    f.line.draw(&f.user, &(100 * UNIT));
    assert_eq!(f.line.get_position(&f.user).debt, 300 * UNIT);
}

#[test]
fn a_stranger_cannot_draw_as_bookkeeper() {
    let f = setup();
    let clerk = Address::generate(&f.env);
    let stranger = Address::generate(&f.env);
    f.line.deposit(&f.user, &(2_000 * UNIT));
    f.line.set_bookkeeper(&f.user, &clerk, &(200 * UNIT));
    let err = f.line.try_draw_for(&stranger, &f.user, &(10 * UNIT));
    assert!(err.is_err());
    assert_eq!(f.line.get_position(&f.user).debt, 0);
}
