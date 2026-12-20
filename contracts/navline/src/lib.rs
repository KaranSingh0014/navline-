#![no_std]

//! NavLine: lock a par-stable fund token, draw demo dollars, repay, unlock.
//!
//! A draw is allowed only when the published NAV and a live SEP-40 dollar price
//! are both fresh and within `max_dev_bps` of each other. There is no liquidation.

use soroban_sdk::{
    contract, contractclient, contracterror, contractimpl, contracttype, token, Address, Env, Symbol,
};

const DAY_LEDGERS: u32 = 17_280;
const BUMP: u32 = 30 * DAY_LEDGERS;
const THRESHOLD: u32 = BUMP - DAY_LEDGERS;
const PRICE_SCALE: u32 = 7;
const BPS: i128 = 10_000;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum Error {
    InvalidAmount = 1,
    PriceRejected = 2,
    InsufficientCollateral = 3,
    InsufficientLiquidity = 4,
    InsufficientDebt = 5,
    MathOverflow = 6,
    BadConfig = 7,
    NotBookkeeper = 8,
    DailyCapExceeded = 9,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Asset {
    Stellar(Address),
    Other(Symbol),
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PriceData {
    pub price: i128,
    pub timestamp: u64,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NavQuote {
    pub price: i128,
    pub timestamp: u64,
}

#[contractclient(name = "OracleClient")]
pub trait Oracle {
    fn lastprice(env: Env, asset: Asset) -> Option<PriceData>;
    fn decimals(env: Env) -> u32;
}

#[contractclient(name = "NavClient")]
pub trait NavSource {
    fn last_nav(env: Env) -> Option<NavQuote>;
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Config {
    pub admin: Address,
    pub collateral: Address,
    pub debt_token: Address,
    pub nav: Address,
    pub oracle: Address,
    pub oracle_asset: Symbol,
    pub ltv_bps: u32,
    pub max_dev_bps: u32,
    pub oracle_max_age: u64,
    pub nav_max_age: u64,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Position {
    pub collateral: i128,
    pub debt: i128,
}

/// A stored role. The owner names one bookkeeper and a daily draw cap.
/// This is not smart-account delegation.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Desk {
    pub bookkeeper: Address,
    pub daily_cap: i128,
    pub day: u64,
    pub drawn_today: i128,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PriceCheck {
    pub nav: i128,
    pub oracle: i128,
    pub deviation_bps: u32,
    pub accepted: bool,
    pub checked_at: u64,
}

#[contracttype]
#[derive(Clone)]
enum DataKey {
    Config,
    Position(Address),
    Desk(Address),
    LastCheck,
}

fn bump(env: &Env) {
    env.storage().instance().extend_ttl(THRESHOLD, BUMP);
}

fn config(env: &Env) -> Config {
    env.storage().instance().get(&DataKey::Config).unwrap()
}

fn position(env: &Env, user: &Address) -> Position {
    let key = DataKey::Position(user.clone());
    env.storage().persistent().get(&key).unwrap_or(Position {
        collateral: 0,
        debt: 0,
    })
}

fn save_position(env: &Env, user: &Address, pos: &Position) {
    let key = DataKey::Position(user.clone());
    env.storage().persistent().set(&key, pos);
    env.storage()
        .persistent()
        .extend_ttl(&key, THRESHOLD, BUMP);
}

fn pow10(env: &Env, exp: u32) -> i128 {
    let mut value = 1i128;
    let mut i = 0u32;
    while i < exp {
        value = match value.checked_mul(10) {
            Some(next) => next,
            None => soroban_sdk::panic_with_error!(env, Error::MathOverflow),
        };
        i += 1;
    }
    value
}

fn scale_to_7(env: &Env, price: i128, decimals: u32) -> i128 {
    if price <= 0 {
        soroban_sdk::panic_with_error!(env, Error::PriceRejected);
    }
    if decimals == PRICE_SCALE {
        price
    } else if decimals > PRICE_SCALE {
        price / pow10(env, decimals - PRICE_SCALE)
    } else {
        match price.checked_mul(pow10(env, PRICE_SCALE - decimals)) {
            Some(scaled) => scaled,
            None => soroban_sdk::panic_with_error!(env, Error::MathOverflow),
        }
    }
}

fn fresh(now: u64, timestamp: u64, max_age: u64) -> bool {
    if timestamp > now.saturating_add(60) {
        return false;
    }
    now.saturating_sub(timestamp) <= max_age
}

/// Collateral value in debt-token units. Both tokens use 7 decimals.
/// value = collateral * nav / 10^7, because nav is dollars per token at 7 decimals
/// and one dollar of debt token is 10^7 units.
fn collateral_value(env: &Env, collateral: i128, nav: i128) -> i128 {
    match collateral.checked_mul(nav) {
        Some(product) => product / pow10(env, PRICE_SCALE),
        None => soroban_sdk::panic_with_error!(env, Error::MathOverflow),
    }
}

fn max_debt(env: &Env, collateral: i128, nav: i128, ltv_bps: u32) -> i128 {
    let value = collateral_value(env, collateral, nav);
    match value.checked_mul(ltv_bps as i128) {
        Some(product) => product / BPS,
        None => soroban_sdk::panic_with_error!(env, Error::MathOverflow),
    }
}

fn assess(env: &Env, cfg: &Config) -> PriceCheck {
    let now = env.ledger().timestamp();
    let nav = NavClient::new(env, &cfg.nav).last_nav();
    let oracle = OracleClient::new(env, &cfg.oracle);
    let live = oracle.lastprice(&Asset::Other(cfg.oracle_asset.clone()));
    let decimals = oracle.decimals();

    let (nav_price, nav_ok) = match nav {
        Some(quote) if fresh(now, quote.timestamp, cfg.nav_max_age) && quote.price > 0 => {
            (quote.price, true)
        }
        Some(quote) => (quote.price, false),
        None => (0, false),
    };
    let (oracle_price, oracle_ok) = match live {
        Some(quote) if fresh(now, quote.timestamp, cfg.oracle_max_age) && quote.price > 0 => {
            (scale_to_7(env, quote.price, decimals), true)
        }
        Some(quote) => (scale_to_7(env, quote.price, decimals), false),
        None => (0, false),
    };

    let mut accepted = nav_ok && oracle_ok && oracle_price > 0 && nav_price > 0;
    let mut deviation_bps = 0u32;
    if accepted {
        let diff = if nav_price >= oracle_price {
            nav_price - oracle_price
        } else {
            oracle_price - nav_price
        };
        let bps = match diff.checked_mul(BPS) {
            Some(product) => product / oracle_price,
            None => soroban_sdk::panic_with_error!(env, Error::MathOverflow),
        };
        deviation_bps = if bps > u32::MAX as i128 {
            u32::MAX
        } else {
            bps as u32
        };
        if deviation_bps > cfg.max_dev_bps {
            accepted = false;
        }
    }

    PriceCheck {
        nav: nav_price,
        oracle: oracle_price,
        deviation_bps,
        accepted,
        checked_at: now,
    }
}

fn require_price(env: &Env, cfg: &Config) -> PriceCheck {
    let check = assess(env, cfg);
    if !check.accepted {
        soroban_sdk::panic_with_error!(env, Error::PriceRejected);
    }
    check
}

#[contract]
pub struct NavLine;

#[contractimpl]
impl NavLine {
    pub fn __constructor(
        env: Env,
        admin: Address,
        collateral: Address,
        debt_token: Address,
        nav: Address,
        oracle: Address,
        oracle_asset: Symbol,
        ltv_bps: u32,
        max_dev_bps: u32,
        oracle_max_age: u64,
        nav_max_age: u64,
    ) {
        if ltv_bps == 0 || ltv_bps > 10_000 || max_dev_bps == 0 || max_dev_bps > 10_000 {
            soroban_sdk::panic_with_error!(&env, Error::BadConfig);
        }
        if collateral == debt_token {
            soroban_sdk::panic_with_error!(&env, Error::BadConfig);
        }
        let cfg = Config {
            admin,
            collateral,
            debt_token,
            nav,
            oracle,
            oracle_asset,
            ltv_bps,
            max_dev_bps,
            oracle_max_age,
            nav_max_age,
        };
        env.storage().instance().set(&DataKey::Config, &cfg);
    }

    /// Lender supplies demo dollars the facility can draw against.
    pub fn seed(env: Env, from: Address, amount: i128) {
        bump(&env);
        from.require_auth();
        if amount <= 0 {
            soroban_sdk::panic_with_error!(&env, Error::InvalidAmount);
        }
        let cfg = config(&env);
        token::Client::new(&env, &cfg.debt_token).transfer(
            &from,
            &env.current_contract_address(),
            &amount,
        );
    }

    pub fn deposit(env: Env, user: Address, amount: i128) {
        bump(&env);
        user.require_auth();
        if amount <= 0 {
            soroban_sdk::panic_with_error!(&env, Error::InvalidAmount);
        }
        let cfg = config(&env);
        token::Client::new(&env, &cfg.collateral).transfer(
            &user,
            &env.current_contract_address(),
            &amount,
        );
        let mut pos = position(&env, &user);
        pos.collateral = match pos.collateral.checked_add(amount) {
            Some(next) => next,
            None => soroban_sdk::panic_with_error!(&env, Error::MathOverflow),
        };
        save_position(&env, &user, &pos);
    }

    pub fn draw(env: Env, user: Address, amount: i128) {
        bump(&env);
        user.require_auth();
        if amount <= 0 {
            soroban_sdk::panic_with_error!(&env, Error::InvalidAmount);
        }
        let cfg = config(&env);
        let check = require_price(&env, &cfg);
        let mut pos = position(&env, &user);
        let next_debt = match pos.debt.checked_add(amount) {
            Some(next) => next,
            None => soroban_sdk::panic_with_error!(&env, Error::MathOverflow),
        };
        if next_debt > max_debt(&env, pos.collateral, check.nav, cfg.ltv_bps) {
            soroban_sdk::panic_with_error!(&env, Error::InsufficientCollateral);
        }
        let cash = token::Client::new(&env, &cfg.debt_token);
        if cash.balance(&env.current_contract_address()) < amount {
            soroban_sdk::panic_with_error!(&env, Error::InsufficientLiquidity);
        }
        pos.debt = next_debt;
        save_position(&env, &user, &pos);
        cash.transfer(&env.current_contract_address(), &user, &amount);
    }

    /// Owner names the bookkeeper and the most they may draw in one UTC day.
    /// Passing a zero cap removes the bookkeeper's ability to draw.
    pub fn set_bookkeeper(env: Env, owner: Address, bookkeeper: Address, daily_cap: i128) {
        bump(&env);
        owner.require_auth();
        if daily_cap < 0 || bookkeeper == owner {
            soroban_sdk::panic_with_error!(&env, Error::InvalidAmount);
        }
        let today = env.ledger().timestamp() / 86_400;
        let desk = Desk {
            bookkeeper,
            daily_cap,
            day: today,
            drawn_today: 0,
        };
        let key = DataKey::Desk(owner);
        env.storage().persistent().set(&key, &desk);
        env.storage()
            .persistent()
            .extend_ttl(&key, THRESHOLD, BUMP);
    }

    /// Bookkeeper draws against the owner's locked tokens, up to the daily cap.
    /// The demo dollars are paid to the owner. The bookkeeper cannot unlock collateral.
    pub fn draw_for(env: Env, bookkeeper: Address, owner: Address, amount: i128) {
        bump(&env);
        bookkeeper.require_auth();
        if amount <= 0 {
            soroban_sdk::panic_with_error!(&env, Error::InvalidAmount);
        }
        let key = DataKey::Desk(owner.clone());
        let mut desk: Desk = env
            .storage()
            .persistent()
            .get(&key)
            .unwrap_or_else(|| soroban_sdk::panic_with_error!(&env, Error::NotBookkeeper));
        if desk.bookkeeper != bookkeeper || desk.daily_cap == 0 {
            soroban_sdk::panic_with_error!(&env, Error::NotBookkeeper);
        }
        let today = env.ledger().timestamp() / 86_400;
        if desk.day != today {
            desk.day = today;
            desk.drawn_today = 0;
        }
        let drawn = match desk.drawn_today.checked_add(amount) {
            Some(next) => next,
            None => soroban_sdk::panic_with_error!(&env, Error::MathOverflow),
        };
        if drawn > desk.daily_cap {
            soroban_sdk::panic_with_error!(&env, Error::DailyCapExceeded);
        }

        let cfg = config(&env);
        let check = require_price(&env, &cfg);
        let mut pos = position(&env, &owner);
        let next_debt = match pos.debt.checked_add(amount) {
            Some(next) => next,
            None => soroban_sdk::panic_with_error!(&env, Error::MathOverflow),
        };
        if next_debt > max_debt(&env, pos.collateral, check.nav, cfg.ltv_bps) {
            soroban_sdk::panic_with_error!(&env, Error::InsufficientCollateral);
        }
        let cash = token::Client::new(&env, &cfg.debt_token);
        if cash.balance(&env.current_contract_address()) < amount {
            soroban_sdk::panic_with_error!(&env, Error::InsufficientLiquidity);
        }
        pos.debt = next_debt;
        desk.drawn_today = drawn;
        save_position(&env, &owner, &pos);
        env.storage().persistent().set(&key, &desk);
        env.storage()
            .persistent()
            .extend_ttl(&key, THRESHOLD, BUMP);
        cash.transfer(&env.current_contract_address(), &owner, &amount);
    }

    pub fn get_desk(env: Env, owner: Address) -> Option<Desk> {
        env.storage().persistent().get(&DataKey::Desk(owner))
    }

    pub fn repay(env: Env, user: Address, amount: i128) {
        bump(&env);
        user.require_auth();
        if amount <= 0 {
            soroban_sdk::panic_with_error!(&env, Error::InvalidAmount);
        }
        let cfg = config(&env);
        let mut pos = position(&env, &user);
        if amount > pos.debt {
            soroban_sdk::panic_with_error!(&env, Error::InsufficientDebt);
        }
        token::Client::new(&env, &cfg.debt_token).transfer(
            &user,
            &env.current_contract_address(),
            &amount,
        );
        pos.debt -= amount;
        save_position(&env, &user, &pos);
    }

    /// Unlock collateral. If any debt remains, the price must still pass and the
    /// leftover collateral must still cover that debt. A zero-debt unlock does
    /// not need a fresh price.
    pub fn withdraw(env: Env, user: Address, amount: i128) {
        bump(&env);
        user.require_auth();
        if amount <= 0 {
            soroban_sdk::panic_with_error!(&env, Error::InvalidAmount);
        }
        let cfg = config(&env);
        let mut pos = position(&env, &user);
        if amount > pos.collateral {
            soroban_sdk::panic_with_error!(&env, Error::InsufficientCollateral);
        }
        let left = pos.collateral - amount;
        if pos.debt > 0 {
            let check = require_price(&env, &cfg);
            if pos.debt > max_debt(&env, left, check.nav, cfg.ltv_bps) {
                soroban_sdk::panic_with_error!(&env, Error::InsufficientCollateral);
            }
        }
        pos.collateral = left;
        save_position(&env, &user, &pos);
        token::Client::new(&env, &cfg.collateral).transfer(
            &env.current_contract_address(),
            &user,
            &amount,
        );
    }

    /// Writes the current price check on chain, including a rejection.
    /// Anyone can call this. It does not move funds.
    pub fn note_price_check(env: Env) -> PriceCheck {
        bump(&env);
        let cfg = config(&env);
        let check = assess(&env, &cfg);
        env.storage().instance().set(&DataKey::LastCheck, &check);
        check
    }

    pub fn quote(env: Env) -> PriceCheck {
        let cfg = config(&env);
        assess(&env, &cfg)
    }

    pub fn max_draw(env: Env, user: Address) -> i128 {
        let cfg = config(&env);
        let check = assess(&env, &cfg);
        if !check.accepted {
            return 0;
        }
        let pos = position(&env, &user);
        let cap = max_debt(&env, pos.collateral, check.nav, cfg.ltv_bps);
        if cap <= pos.debt {
            0
        } else {
            cap - pos.debt
        }
    }

    pub fn get_position(env: Env, user: Address) -> Position {
        position(&env, &user)
    }

    pub fn get_config(env: Env) -> Config {
        config(&env)
    }

    pub fn last_check(env: Env) -> Option<PriceCheck> {
        env.storage().instance().get(&DataKey::LastCheck)
    }

    pub fn liquidity(env: Env) -> i128 {
        let cfg = config(&env);
        token::Client::new(&env, &cfg.debt_token).balance(&env.current_contract_address())
    }
}

mod test;
