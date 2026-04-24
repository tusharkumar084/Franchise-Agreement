#![no_std]

use soroban_sdk::{
    contract, contractimpl, contracttype, token, Address, Env, String, Symbol,
};

// ── Storage keys ────────────────────────────────────────────────────────────

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    Agreement(u64),      // franchise agreement by ID
    AgreementCount,      // total number of agreements
    Franchisor,          // contract owner / franchisor address
    RoyaltyToken,        // SAC token used for payments
}

// ── Data types ───────────────────────────────────────────────────────────────

/// Represents a single franchise agreement on-chain.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct FranchiseAgreement {
    /// Unique identifier (auto-incremented)
    pub id: u64,
    /// Address of the franchisee
    pub franchisee: Address,
    /// Human-readable franchise name (e.g. "Jaipur Branch #1")
    pub name: String,
    /// Royalty rate in basis points (e.g. 500 = 5%)
    pub royalty_bps: u32,
    /// Minimum royalty payment per period, in token stroops
    pub min_royalty: i128,
    /// Timestamp (ledger time) when the agreement begins
    pub start_date: u64,
    /// Timestamp when the agreement expires (0 = no expiry)
    pub end_date: u64,
    /// Total royalties collected so far
    pub total_collected: i128,
    /// Whether the agreement is currently active
    pub active: bool,
}

// ── Events ───────────────────────────────────────────────────────────────────

fn emit_agreement_created(env: &Env, id: u64, franchisee: &Address) {
    env.events().publish(
        (Symbol::new(env, "agreement_created"),),
        (id, franchisee.clone()),
    );
}

fn emit_royalty_paid(env: &Env, id: u64, franchisee: &Address, amount: i128) {
    env.events().publish(
        (Symbol::new(env, "royalty_paid"),),
        (id, franchisee.clone(), amount),
    );
}

fn emit_agreement_terminated(env: &Env, id: u64) {
    env.events().publish(
        (Symbol::new(env, "agreement_terminated"),),
        (id,),
    );
}

// ── Contract ─────────────────────────────────────────────────────────────────

#[contract]
pub struct FranchiseRoyaltyContract;

#[contractimpl]
impl FranchiseRoyaltyContract {

    // ── Initialization ───────────────────────────────────────────────────────

    /// Deploy and configure the contract.
    ///
    /// * `franchisor`   – the account that owns this contract and receives royalties
    /// * `royalty_token` – Stellar Asset Contract address for the payment token
    pub fn initialize(env: Env, franchisor: Address, royalty_token: Address) {
        if env.storage().instance().has(&DataKey::Franchisor) {
            panic!("already initialized");
        }

        franchisor.require_auth();

        env.storage().instance().set(&DataKey::Franchisor, &franchisor);
        env.storage().instance().set(&DataKey::RoyaltyToken, &royalty_token);
        env.storage().instance().set(&DataKey::AgreementCount, &0u64);
    }

    // ── Franchise management ─────────────────────────────────────────────────

    /// Record a new franchise agreement on-chain.
    ///
    /// Only callable by the franchisor.
    ///
    /// Returns the new agreement's ID.
    pub fn create_agreement(
        env: Env,
        franchisee: Address,
        name: String,
        royalty_bps: u32,      // e.g. 500 = 5 %
        min_royalty: i128,     // in token base units (stroops if XLM)
        start_date: u64,
        end_date: u64,         // 0 means no expiry
    ) -> u64 {
        let franchisor: Address = env.storage().instance().get(&DataKey::Franchisor).unwrap();
        franchisor.require_auth();

        if royalty_bps > 10_000 {
            panic!("royalty_bps cannot exceed 10000 (100%)");
        }
        if end_date != 0 && end_date <= start_date {
            panic!("end_date must be after start_date");
        }

        let count: u64 = env
            .storage()
            .instance()
            .get(&DataKey::AgreementCount)
            .unwrap_or(0);
        let new_id = count + 1;

        let agreement = FranchiseAgreement {
            id: new_id,
            franchisee: franchisee.clone(),
            name,
            royalty_bps,
            min_royalty,
            start_date,
            end_date,
            total_collected: 0,
            active: true,
        };

        env.storage()
            .persistent()
            .set(&DataKey::Agreement(new_id), &agreement);
        env.storage()
            .instance()
            .set(&DataKey::AgreementCount, &new_id);

        emit_agreement_created(&env, new_id, &franchisee);
        new_id
    }

    /// Terminate an existing agreement.
    ///
    /// Only callable by the franchisor.
    pub fn terminate_agreement(env: Env, agreement_id: u64) {
        let franchisor: Address = env.storage().instance().get(&DataKey::Franchisor).unwrap();
        franchisor.require_auth();

        let mut agreement = Self::get_agreement_internal(&env, agreement_id);
        if !agreement.active {
            panic!("agreement already terminated");
        }
        agreement.active = false;

        env.storage()
            .persistent()
            .set(&DataKey::Agreement(agreement_id), &agreement);

        emit_agreement_terminated(&env, agreement_id);
    }

    // ── Royalty payments ─────────────────────────────────────────────────────

    /// Franchisee calls this to pay royalties for a given gross revenue amount.
    ///
    /// The contract calculates `amount * royalty_bps / 10_000`, enforces the
    /// minimum floor, then transfers tokens from the franchisee to the franchisor.
    ///
    /// Returns the actual royalty amount transferred.
    pub fn pay_royalty(env: Env, agreement_id: u64, gross_revenue: i128) -> i128 {
        let mut agreement = Self::get_agreement_internal(&env, agreement_id);

        if !agreement.active {
            panic!("agreement is not active");
        }

        // Check expiry
        let now = env.ledger().timestamp();
        if agreement.end_date != 0 && now > agreement.end_date {
            panic!("agreement has expired");
        }

        // Franchisee must authorise the payment
        agreement.franchisee.require_auth();

        // Calculate royalty (floor at minimum)
        let calculated = gross_revenue
            .checked_mul(agreement.royalty_bps as i128)
            .expect("overflow")
            / 10_000;
        let royalty_amount = calculated.max(agreement.min_royalty);

        if royalty_amount <= 0 {
            panic!("royalty amount must be positive");
        }

        // Transfer tokens
        let token_address: Address = env
            .storage()
            .instance()
            .get(&DataKey::RoyaltyToken)
            .unwrap();
        let franchisor: Address = env.storage().instance().get(&DataKey::Franchisor).unwrap();
        let token_client = token::Client::new(&env, &token_address);

        token_client.transfer(
            &agreement.franchisee,
            &franchisor,
            &royalty_amount,
        );

        // Update total collected
        agreement.total_collected = agreement
            .total_collected
            .checked_add(royalty_amount)
            .expect("overflow");
        env.storage()
            .persistent()
            .set(&DataKey::Agreement(agreement_id), &agreement);

        emit_royalty_paid(&env, agreement_id, &agreement.franchisee, royalty_amount);
        royalty_amount
    }

    // ── Queries ──────────────────────────────────────────────────────────────

    /// Fetch a franchise agreement by ID.
    pub fn get_agreement(env: Env, agreement_id: u64) -> FranchiseAgreement {
        Self::get_agreement_internal(&env, agreement_id)
    }

    /// Return the total number of agreements ever created.
    pub fn agreement_count(env: Env) -> u64 {
        env.storage()
            .instance()
            .get(&DataKey::AgreementCount)
            .unwrap_or(0)
    }

    /// Calculate how much royalty would be owed for a given revenue,
    /// without submitting a payment.
    pub fn calculate_royalty(env: Env, agreement_id: u64, gross_revenue: i128) -> i128 {
        let agreement = Self::get_agreement_internal(&env, agreement_id);
        let calculated = gross_revenue
            .checked_mul(agreement.royalty_bps as i128)
            .expect("overflow")
            / 10_000;
        calculated.max(agreement.min_royalty)
    }

    /// Return the franchisor address.
    pub fn franchisor(env: Env) -> Address {
        env.storage().instance().get(&DataKey::Franchisor).unwrap()
    }

    /// Return the royalty token address.
    pub fn royalty_token(env: Env) -> Address {
        env.storage().instance().get(&DataKey::RoyaltyToken).unwrap()
    }

    // ── Internal helpers ─────────────────────────────────────────────────────

    fn get_agreement_internal(env: &Env, id: u64) -> FranchiseAgreement {
        env.storage()
            .persistent()
            .get(&DataKey::Agreement(id))
            .unwrap_or_else(|| panic!("agreement {} not found", id))
    }
}

// ── Tests ─────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::{
        testutils::{Address as _, Ledger},
        token::{Client as TokenClient, StellarAssetClient},
        Env, String,
    };

    fn setup() -> (Env, Address, Address, Address, FranchiseRoyaltyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();

        let franchisor = Address::generate(&env);
        let franchisee = Address::generate(&env);

        // Deploy a test token (Stellar Asset Contract mock)
        let token_admin = Address::generate(&env);
        let token_id = env.register_stellar_asset_contract_v2(token_admin.clone());
        let token_address = token_id.address();

        // Mint some tokens to the franchisee so they can pay royalties
        let sac = StellarAssetClient::new(&env, &token_address);
        sac.mint(&franchisee, &1_000_000_000);

        // Deploy the contract
        let contract_id = env.register(FranchiseRoyaltyContract, ());
        let client = FranchiseRoyaltyContractClient::new(&env, &contract_id);

        client.initialize(&franchisor, &token_address);

        (env, franchisor, franchisee, token_address, client)
    }

    #[test]
    fn test_initialize() {
        let (env, franchisor, _franchisee, token_address, client) = setup();
        assert_eq!(client.franchisor(), franchisor);
        assert_eq!(client.royalty_token(), token_address);
        assert_eq!(client.agreement_count(), 0);
    }

    #[test]
    fn test_create_agreement() {
        let (_env, _franchisor, franchisee, _token, client) = setup();

        let id = client.create_agreement(
            &franchisee,
            &String::from_str(&Env::default(), "Jaipur Branch #1"),
            &500,          // 5 % royalty
            &10_000_000,   // 10 XLM minimum (in stroops)
            &1_000_000,
            &0,            // no expiry
        );

        assert_eq!(id, 1);
        assert_eq!(client.agreement_count(), 1);

        let agreement = client.get_agreement(&id);
        assert_eq!(agreement.franchisee, franchisee);
        assert_eq!(agreement.royalty_bps, 500);
        assert!(agreement.active);
        assert_eq!(agreement.total_collected, 0);
    }

    #[test]
    fn test_pay_royalty() {
        let (env, _franchisor, franchisee, token_address, client) = setup();

        let id = client.create_agreement(
            &franchisee,
            &String::from_str(&env, "Delhi Branch #1"),
            &1000,        // 10 %
            &5_000_000,   // 5 XLM minimum
            &1_000_000,
            &0,
        );

        // gross revenue = 200 XLM → royalty = 20 XLM (above minimum)
        let gross_revenue = 200_000_000i128;
        let royalty = client.pay_royalty(&id, &gross_revenue);
        assert_eq!(royalty, 20_000_000); // 10 % of 200 XLM

        let agreement = client.get_agreement(&id);
        assert_eq!(agreement.total_collected, 20_000_000);

        // Verify token balance decreased
        let token = TokenClient::new(&env, &token_address);
        assert_eq!(token.balance(&franchisee), 1_000_000_000 - 20_000_000);
    }

    #[test]
    fn test_minimum_royalty_floor() {
        let (env, _franchisor, franchisee, _token, client) = setup();

        let id = client.create_agreement(
            &franchisee,
            &String::from_str(&env, "Mumbai Branch #1"),
            &100,          // 1 %
            &50_000_000,   // 50 XLM minimum floor
            &1_000_000,
            &0,
        );

        // 1 % of 100 XLM = 1 XLM — below the 50 XLM floor
        let royalty = client.pay_royalty(&id, &100_000_000);
        assert_eq!(royalty, 50_000_000); // floor kicks in
    }

    #[test]
    fn test_calculate_royalty() {
        let (env, _franchisor, franchisee, _token, client) = setup();

        let id = client.create_agreement(
            &franchisee,
            &String::from_str(&env, "Chennai Branch #1"),
            &250,        // 2.5 %
            &1_000_000,
            &1_000_000,
            &0,
        );

        let est = client.calculate_royalty(&id, &400_000_000);
        assert_eq!(est, 10_000_000); // 2.5 % of 400 XLM
    }

    #[test]
    fn test_terminate_agreement() {
        let (env, _franchisor, franchisee, _token, client) = setup();

        let id = client.create_agreement(
            &franchisee,
            &String::from_str(&env, "Pune Branch #1"),
            &500,
            &1_000_000,
            &1_000_000,
            &0,
        );

        client.terminate_agreement(&id);
        let agreement = client.get_agreement(&id);
        assert!(!agreement.active);
    }

    #[test]
    #[should_panic(expected = "agreement is not active")]
    fn test_pay_on_terminated_agreement_fails() {
        let (env, _franchisor, franchisee, _token, client) = setup();

        let id = client.create_agreement(
            &franchisee,
            &String::from_str(&env, "Kolkata Branch #1"),
            &500,
            &1_000_000,
            &1_000_000,
            &0,
        );

        client.terminate_agreement(&id);
        client.pay_royalty(&id, &100_000_000); // should panic
    }

    #[test]
    #[should_panic(expected = "agreement has expired")]
    fn test_pay_on_expired_agreement_fails() {
        let (env, _franchisor, franchisee, _token, client) = setup();

        // Agreement that expired in the past
        let id = client.create_agreement(
            &franchisee,
            &String::from_str(&env, "Hyderabad Branch #1"),
            &500,
            &1_000_000,
            &1_000,
            &2_000, // end_date in the past
        );

        // Jump ledger time past end_date
        env.ledger().with_mut(|l| l.timestamp = 3_000);
        client.pay_royalty(&id, &100_000_000);
    }
}