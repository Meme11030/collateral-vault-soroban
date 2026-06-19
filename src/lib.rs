#![no_std]

use soroban_sdk::{
    contract, contractimpl, contracterror, contracttype, symbol_short, Address, Env, Symbol,
};

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

/// Ledgers before a persistent entry is considered expired (~7 days at 5s/ledger).
const LEDGER_BUMP_AMOUNT: u32 = 120_960;
/// Minimum ledgers remaining before we extend (~1 day buffer).
const LEDGER_THRESHOLD: u32 = 17_280;
/// Hard cap per single deposit: 1 quadrillion units (protocol-level sanity limit).
const MAX_DEPOSIT: i128 = 1_000_000_000_000_000;

// ---------------------------------------------------------------------------
// Error codes — clients can match on these instead of parsing panic strings.
// ---------------------------------------------------------------------------
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum VaultError {
    /// Contract has not been initialised yet.
    NotInitialized = 1,
    /// Contract is paused by admin.
    ContractPaused = 2,
    /// Deposit or withdrawal amount is not positive.
    InvalidAmount = 3,
    /// Deposit exceeds per-transaction cap.
    AmountTooLarge = 4,
    /// Withdrawal exceeds the user's current balance.
    InsufficientBalance = 5,
    /// Caller is not the admin.
    Unauthorized = 6,
    /// Contract is already initialised.
    AlreadyInitialized = 7,
}

// ---------------------------------------------------------------------------
// Storage key types
// ---------------------------------------------------------------------------
#[contracttype]
pub enum DataKey {
    /// Per-user collateral balance.
    Balance(Address),
    /// Admin address set at initialisation.
    Admin,
    /// Initialisation flag.
    Initialized,
    /// Pause flag — present and true means halted.
    Paused,
}

// ---------------------------------------------------------------------------
// Events (emitted via env.events().publish)
// Topic symbols are kept short (≤ 9 chars) per Soroban requirements.
// ---------------------------------------------------------------------------
fn emit_deposit(env: &Env, user: &Address, amount: i128, new_balance: i128) {
    let topics = (Symbol::new(env, "deposit"), user.clone());
    env.events().publish(topics, (amount, new_balance));
}

fn emit_withdraw(env: &Env, user: &Address, amount: i128, new_balance: i128) {
    let topics = (Symbol::new(env, "withdraw"), user.clone());
    env.events().publish(topics, (amount, new_balance));
}

fn emit_paused(env: &Env, admin: &Address) {
    let topics = (symbol_short!("paused"), admin.clone());
    env.events().publish(topics, ());
}

fn emit_unpaused(env: &Env, admin: &Address) {
    let topics = (symbol_short!("unpaused"), admin.clone());
    env.events().publish(topics, ());
}

// ---------------------------------------------------------------------------
// Internal helpers
// ---------------------------------------------------------------------------

fn is_initialized(env: &Env) -> bool {
    env.storage()
        .instance()
        .get::<DataKey, bool>(&DataKey::Initialized)
        .unwrap_or(false)
}

fn is_paused(env: &Env) -> bool {
    env.storage()
        .instance()
        .get::<DataKey, bool>(&DataKey::Paused)
        .unwrap_or(false)
}

fn get_admin(env: &Env) -> Address {
    env.storage()
        .instance()
        .get::<DataKey, Address>(&DataKey::Admin)
        .expect("admin not set")
}

fn bump_instance(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(LEDGER_THRESHOLD, LEDGER_BUMP_AMOUNT);
}

fn bump_user(env: &Env, key: &DataKey) {
    env.storage()
        .persistent()
        .extend_ttl(key, LEDGER_THRESHOLD, LEDGER_BUMP_AMOUNT);
}

// ---------------------------------------------------------------------------
// Contract
// ---------------------------------------------------------------------------
#[contract]
pub struct CollateralVault;

#[contractimpl]
impl CollateralVault {
    // -----------------------------------------------------------------------
    // initialize
    // Must be called once by the deployer before the vault is usable.
    // Sets the admin address and marks the contract as live.
    // -----------------------------------------------------------------------
    pub fn initialize(env: Env, admin: Address) -> Result<(), VaultError> {
        if is_initialized(&env) {
            return Err(VaultError::AlreadyInitialized);
        }

        // The deployer must authorise this call.
        admin.require_auth();

        env.storage()
            .instance()
            .set(&DataKey::Admin, &admin);
        env.storage()
            .instance()
            .set(&DataKey::Initialized, &true);
        env.storage()
            .instance()
            .set(&DataKey::Paused, &false);

        bump_instance(&env);
        Ok(())
    }

    // -----------------------------------------------------------------------
    // pause / unpause  (admin only)
    // Halts or resumes deposit and withdrawal operations.
    // get_balance remains readable while paused.
    // -----------------------------------------------------------------------
    pub fn pause(env: Env) -> Result<(), VaultError> {
        if !is_initialized(&env) {
            return Err(VaultError::NotInitialized);
        }
        let admin = get_admin(&env);
        admin.require_auth();

        env.storage()
            .instance()
            .set(&DataKey::Paused, &true);
        bump_instance(&env);
        emit_paused(&env, &admin);
        Ok(())
    }

    pub fn unpause(env: Env) -> Result<(), VaultError> {
        if !is_initialized(&env) {
            return Err(VaultError::NotInitialized);
        }
        let admin = get_admin(&env);
        admin.require_auth();

        env.storage()
            .instance()
            .set(&DataKey::Paused, &false);
        bump_instance(&env);
        emit_unpaused(&env, &admin);
        Ok(())
    }

    // -----------------------------------------------------------------------
    // deposit
    // -----------------------------------------------------------------------
    pub fn deposit(env: Env, user: Address, amount: i128) -> Result<(), VaultError> {
        if !is_initialized(&env) {
            return Err(VaultError::NotInitialized);
        }
        if is_paused(&env) {
            return Err(VaultError::ContractPaused);
        }
        if amount <= 0 {
            return Err(VaultError::InvalidAmount);
        }
        if amount > MAX_DEPOSIT {
            return Err(VaultError::AmountTooLarge);
        }

        user.require_auth();

        let key = DataKey::Balance(user.clone());
        let current: i128 = env.storage().persistent().get(&key).unwrap_or(0);
        let new_balance = current.checked_add(amount).ok_or(VaultError::AmountTooLarge)?;

        env.storage().persistent().set(&key, &new_balance);
        bump_user(&env, &key);
        bump_instance(&env);

        emit_deposit(&env, &user, amount, new_balance);
        Ok(())
    }

    // -----------------------------------------------------------------------
    // get_balance  (read-only getter — core deliverable)
    // Returns the user's deposited collateral. Returns 0 for unknown users.
    // Readable even while the contract is paused.
    // -----------------------------------------------------------------------
    pub fn get_balance(env: Env, user: Address) -> Result<i128, VaultError> {
        if !is_initialized(&env) {
            return Err(VaultError::NotInitialized);
        }

        // Authorization prevents third parties from silently probing balances.
        user.require_auth();

        let key = DataKey::Balance(user);
        Ok(env.storage().persistent().get(&key).unwrap_or(0))
    }

    // -----------------------------------------------------------------------
    // withdraw
    // -----------------------------------------------------------------------
    pub fn withdraw(env: Env, user: Address, amount: i128) -> Result<(), VaultError> {
        if !is_initialized(&env) {
            return Err(VaultError::NotInitialized);
        }
        if is_paused(&env) {
            return Err(VaultError::ContractPaused);
        }
        if amount <= 0 {
            return Err(VaultError::InvalidAmount);
        }

        user.require_auth();

        let key = DataKey::Balance(user.clone());
        let current: i128 = env.storage().persistent().get(&key).unwrap_or(0);

        if current < amount {
            return Err(VaultError::InsufficientBalance);
        }

        let new_balance = current - amount;
        env.storage().persistent().set(&key, &new_balance);
        bump_user(&env, &key);
        bump_instance(&env);

        emit_withdraw(&env, &user, amount, new_balance);
        Ok(())
    }

    // -----------------------------------------------------------------------
    // get_admin  (view)
    // -----------------------------------------------------------------------
    pub fn get_admin(env: Env) -> Result<Address, VaultError> {
        if !is_initialized(&env) {
            return Err(VaultError::NotInitialized);
        }
        Ok(get_admin(&env))
    }

    // -----------------------------------------------------------------------
    // is_paused  (view)
    // -----------------------------------------------------------------------
    pub fn paused(env: Env) -> bool {
        is_paused(&env)
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::testutils::Address as _;
    use soroban_sdk::{Address, Env};

    fn setup() -> (Env, Address, CollateralVaultClient) {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register_contract(None, CollateralVault);
        let client = CollateralVaultClient::new(&env, &contract_id);
        let admin = Address::generate(&env);
        client.initialize(&admin);
        (env, admin, client)
    }

    // --- get_balance ---

    #[test]
    fn test_get_balance_returns_zero_for_new_user() {
        let (env, _, client) = setup();
        let user = Address::generate(&env);
        assert_eq!(client.get_balance(&user), 0);
    }

    // --- deposit ---

    #[test]
    fn test_deposit_and_get_balance() {
        let (env, _, client) = setup();
        let user = Address::generate(&env);
        client.deposit(&user, &500);
        assert_eq!(client.get_balance(&user), 500);
    }

    #[test]
    fn test_multiple_deposits_accumulate() {
        let (env, _, client) = setup();
        let user = Address::generate(&env);
        client.deposit(&user, &200);
        client.deposit(&user, &300);
        assert_eq!(client.get_balance(&user), 500);
    }

    #[test]
    fn test_deposit_invalid_amount_returns_error() {
        let (env, _, client) = setup();
        let user = Address::generate(&env);
        let result = client.try_deposit(&user, &0);
        assert_eq!(result, Err(Ok(VaultError::InvalidAmount)));
    }

    #[test]
    fn test_deposit_exceeds_cap_returns_error() {
        let (env, _, client) = setup();
        let user = Address::generate(&env);
        let result = client.try_deposit(&user, &(MAX_DEPOSIT + 1));
        assert_eq!(result, Err(Ok(VaultError::AmountTooLarge)));
    }

    // --- withdraw ---

    #[test]
    fn test_withdraw_reduces_balance() {
        let (env, _, client) = setup();
        let user = Address::generate(&env);
        client.deposit(&user, &1000);
        client.withdraw(&user, &400);
        assert_eq!(client.get_balance(&user), 600);
    }

    #[test]
    fn test_withdraw_insufficient_returns_error() {
        let (env, _, client) = setup();
        let user = Address::generate(&env);
        client.deposit(&user, &100);
        let result = client.try_withdraw(&user, &200);
        assert_eq!(result, Err(Ok(VaultError::InsufficientBalance)));
    }

    #[test]
    fn test_withdraw_invalid_amount_returns_error() {
        let (env, _, client) = setup();
        let user = Address::generate(&env);
        let result = client.try_withdraw(&user, &0);
        assert_eq!(result, Err(Ok(VaultError::InvalidAmount)));
    }

    // --- pause ---

    #[test]
    fn test_pause_blocks_deposit() {
        let (env, admin, client) = setup();
        client.pause(&admin);
        let user = Address::generate(&env);
        let result = client.try_deposit(&user, &100);
        assert_eq!(result, Err(Ok(VaultError::ContractPaused)));
    }

    #[test]
    fn test_pause_blocks_withdraw() {
        let (env, admin, client) = setup();
        let user = Address::generate(&env);
        client.deposit(&user, &100);
        client.pause(&admin);
        let result = client.try_withdraw(&user, &50);
        assert_eq!(result, Err(Ok(VaultError::ContractPaused)));
    }

    #[test]
    fn test_get_balance_readable_while_paused() {
        let (env, admin, client) = setup();
        let user = Address::generate(&env);
        client.deposit(&user, &100);
        client.pause(&admin);
        // should NOT error
        assert_eq!(client.get_balance(&user), 100);
    }

    #[test]
    fn test_unpause_resumes_deposits() {
        let (env, admin, client) = setup();
        client.pause(&admin);
        client.unpause(&admin);
        let user = Address::generate(&env);
        client.deposit(&user, &100);
        assert_eq!(client.get_balance(&user), 100);
    }

    // --- initialization guard ---

    #[test]
    fn test_double_initialize_returns_error() {
        let (_, admin, client) = setup();
        let result = client.try_initialize(&admin);
        assert_eq!(result, Err(Ok(VaultError::AlreadyInitialized)));
    }

    // --- multi-user isolation ---

    #[test]
    fn test_independent_balances_per_user() {
        let (env, _, client) = setup();
        let alice = Address::generate(&env);
        let bob = Address::generate(&env);
        client.deposit(&alice, &100);
        client.deposit(&bob, &999);
        assert_eq!(client.get_balance(&alice), 100);
        assert_eq!(client.get_balance(&bob), 999);
    }
}
