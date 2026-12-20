#![cfg(test)]

use super::*;
use soroban_sdk::{testutils::Address as _, Env, String};

#[test]
fn mint_and_transfer() {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let user = Address::generate(&env);
    let id = env.register(
        DemoToken,
        (
            admin.clone(),
            7u32,
            String::from_str(&env, "Demo T-Bill"),
            String::from_str(&env, "tBILL"),
        ),
    );
    let client = DemoTokenClient::new(&env, &id);
    client.mint(&user, &1_000);
    assert_eq!(client.balance(&user), 1_000);
    client.transfer(&user, &admin, &250);
    assert_eq!(client.balance(&user), 750);
    assert_eq!(client.balance(&admin), 250);
    assert_eq!(client.decimals(), 7);
}
