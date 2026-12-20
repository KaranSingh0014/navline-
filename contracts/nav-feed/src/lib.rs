#![no_std]

//! Published fund value, in 7 decimal places. 1.0000000 is stored as 10_000_000.
//! The admin is the demo stand-in for a fund administrator. This is not a live NAV.

use soroban_sdk::{contract, contracterror, contractimpl, contracttype, Address, Env};

const DAY_LEDGERS: u32 = 17_280;
const BUMP: u32 = 30 * DAY_LEDGERS;
const THRESHOLD: u32 = BUMP - DAY_LEDGERS;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum NavError {
    InvalidPrice = 1,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NavQuote {
    pub price: i128,
    pub timestamp: u64,
}

#[contracttype]
enum DataKey {
    Admin,
    Quote,
}

#[contract]
pub struct NavFeed;

#[contractimpl]
impl NavFeed {
    pub fn __constructor(env: Env, admin: Address) {
        env.storage().instance().set(&DataKey::Admin, &admin);
    }

    pub fn set_nav(env: Env, price: i128) {
        env.storage().instance().extend_ttl(THRESHOLD, BUMP);
        let admin: Address = env.storage().instance().get(&DataKey::Admin).unwrap();
        admin.require_auth();
        if price <= 0 {
            soroban_sdk::panic_with_error!(&env, NavError::InvalidPrice);
        }
        let quote = NavQuote {
            price,
            timestamp: env.ledger().timestamp(),
        };
        env.storage().instance().set(&DataKey::Quote, &quote);
    }

    pub fn last_nav(env: Env) -> Option<NavQuote> {
        env.storage().instance().get(&DataKey::Quote)
    }

    pub fn admin(env: Env) -> Address {
        env.storage().instance().get(&DataKey::Admin).unwrap()
    }
}

mod test;
