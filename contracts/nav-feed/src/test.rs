#![cfg(test)]

use super::*;
use soroban_sdk::{testutils::Address as _, Env};

#[test]
fn admin_publishes_nav() {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let id = env.register(NavFeed, (admin,));
    let client = NavFeedClient::new(&env, &id);
    assert!(client.last_nav().is_none());
    client.set_nav(&10_000_000);
    let quote = client.last_nav().unwrap();
    assert_eq!(quote.price, 10_000_000);
}
