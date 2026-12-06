#![no_std]

//! Cooperative financing request lifecycle.
//!
//! Requests move through a Soroban-enforced approval state machine:
//! `Pending -> Approved -> Disbursed`, with terminal `Rejected` and
//! `Cancelled` branches. Actual treasury disbursement is intentionally left
//! for the next implementation step; `mark_disbursed` is the audited seam the
//! treasury integration will call once it exists.

use kopa_shared::{ApprovalPolicy, RequestStatus, MAX_APPROVERS};
use soroban_sdk::{
    contract, contracterror, contractevent, contractimpl, contracttype, panic_with_error, Address,
    Env, Symbol, Vec,
};

const DAY_IN_LEDGERS: u32 = 17_280;
const BUMP_AMOUNT: u32 = 30 * DAY_IN_LEDGERS;
const LIFETIME_THRESHOLD: u32 = BUMP_AMOUNT - DAY_IN_LEDGERS;
const MAX_TERM_DAYS: u32 = 3_650;

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FinancingConfig {
    pub admin: Address,
    pub cooperative_id: Symbol,
    /// Treasury contract that will eventually fund approved requests.
    pub treasury: Address,
    pub approvers: Vec<Address>,
    pub threshold: u32,
    pub created_at: u64,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FinancingRequest {
    pub id: u64,
    pub borrower: Address,
    pub amount: i128,
    pub purpose: Symbol,
    pub term_days: u32,
    pub approvals: Vec<Address>,
    pub status: RequestStatus,
    pub created_at: u64,
    pub disbursed_at: Option<u64>,
    /// Treasury transaction or proposal reference once disbursed.
    pub treasury_ref: Option<Symbol>,
}

#[contracttype]
pub enum DataKey {
    Config,
    Request(u64),
    RequestCount,
}

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    AlreadyInitialized = 1,
    NotInitialized = 2,
    Unauthorized = 3,
    InvalidPolicy = 4,
    DuplicateApprover = 5,
    NotApprover = 6,
    InvalidAmount = 7,
    InvalidTerm = 8,
    InvalidTreasury = 9,
    RequestNotFound = 10,
    RequestNotPending = 11,
    RequestNotApproved = 12,
    AlreadyApproved = 13,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FinancingInitialized {
    #[topic]
    pub admin: Address,
    pub treasury: Address,
    pub threshold: u32,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RequestCreated {
    #[topic]
    pub id: u64,
    pub borrower: Address,
    pub amount: i128,
    pub term_days: u32,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RequestApproved {
    #[topic]
    pub id: u64,
    pub approver: Address,
    pub approval_count: u32,
    pub status: RequestStatus,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RequestRejected {
    #[topic]
    pub id: u64,
    pub approver: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RequestCancelled {
    #[topic]
    pub id: u64,
    pub borrower: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RequestDisbursed {
    #[topic]
    pub id: u64,
    pub treasury_ref: Symbol,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PolicyUpdated {
    pub approvers: Vec<Address>,
    pub threshold: u32,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdminTransferred {
    #[topic]
    pub previous_admin: Address,
    pub new_admin: Address,
}

#[contract]
pub struct FinancingContract;

#[contractimpl]
impl FinancingContract {
    pub fn initialize(
        env: Env,
        admin: Address,
        cooperative_id: Symbol,
        treasury: Address,
        approvers: Vec<Address>,
        threshold: u32,
    ) {
        if env.storage().instance().has(&DataKey::Config) {
            panic_with_error!(&env, Error::AlreadyInitialized);
        }
        admin.require_auth();

        if treasury == env.current_contract_address() {
            panic_with_error!(&env, Error::InvalidTreasury);
        }
        validate_policy(&env, &approvers, threshold);

        let config = FinancingConfig {
            admin: admin.clone(),
            cooperative_id,
            treasury: treasury.clone(),
            approvers,
            threshold,
            created_at: env.ledger().timestamp(),
        };
        env.storage().instance().set(&DataKey::Config, &config);
        env.storage().instance().set(&DataKey::RequestCount, &0u64);
        bump_instance(&env);

        FinancingInitialized {
            admin,
            treasury,
            threshold,
        }
        .publish(&env);
    }

    /// Create a financing request. The borrower must authorise it.
    pub fn create_request(
        env: Env,
        borrower: Address,
        amount: i128,
        purpose: Symbol,
        term_days: u32,
    ) -> u64 {
        borrower.require_auth();
        load_config(&env);

        if amount <= 0 {
            panic_with_error!(&env, Error::InvalidAmount);
        }
        if term_days == 0 || term_days > MAX_TERM_DAYS {
            panic_with_error!(&env, Error::InvalidTerm);
        }

        let id = request_count(&env) + 1;
        let request = FinancingRequest {
            id,
            borrower: borrower.clone(),
            amount,
            purpose,
            term_days,
            approvals: Vec::new(&env),
            status: RequestStatus::Pending,
            created_at: env.ledger().timestamp(),
            disbursed_at: None,
            treasury_ref: None,
        };

        let key = DataKey::Request(id);
        env.storage().persistent().set(&key, &request);
        env.storage()
            .persistent()
            .extend_ttl(&key, LIFETIME_THRESHOLD, BUMP_AMOUNT);
        env.storage().instance().set(&DataKey::RequestCount, &id);
        bump_instance(&env);

        RequestCreated {
            id,
            borrower,
            amount,
            term_days,
        }
        .publish(&env);

        id
    }

    /// Approve a pending request. Reaching the threshold approves the request.
    pub fn approve(env: Env, approver: Address, request_id: u64) {
        approver.require_auth();
        let config = load_config(&env);
        if !is_approver(&config, &approver) {
            panic_with_error!(&env, Error::NotApprover);
        }

        let mut request = load_request(&env, request_id);
        if request.status != RequestStatus::Pending {
            panic_with_error!(&env, Error::RequestNotPending);
        }
        if request.approvals.contains(&approver) {
            panic_with_error!(&env, Error::AlreadyApproved);
        }

        request.approvals.push_back(approver.clone());
        let approval_count = request.approvals.len();
        if approval_count >= config.threshold {
            request.status = RequestStatus::Approved;
        }
        save_request(&env, &request);

        RequestApproved {
            id: request_id,
            approver,
            approval_count,
            status: request.status,
        }
        .publish(&env);
    }

    /// Reject a pending request. A single approver may reject.
    pub fn reject(env: Env, approver: Address, request_id: u64) {
        approver.require_auth();
        let config = load_config(&env);
        if !is_approver(&config, &approver) {
            panic_with_error!(&env, Error::NotApprover);
        }

        let mut request = load_request(&env, request_id);
        if request.status != RequestStatus::Pending {
            panic_with_error!(&env, Error::RequestNotPending);
        }

        request.status = RequestStatus::Rejected;
        save_request(&env, &request);

        RequestRejected {
            id: request_id,
            approver,
        }
        .publish(&env);
    }

    /// Cancel a pending request. Only the borrower may cancel.
    pub fn cancel(env: Env, borrower: Address, request_id: u64) {
        borrower.require_auth();
        load_config(&env);

        let mut request = load_request(&env, request_id);
        if request.borrower != borrower {
            panic_with_error!(&env, Error::Unauthorized);
        }
        if request.status != RequestStatus::Pending {
            panic_with_error!(&env, Error::RequestNotPending);
        }

        request.status = RequestStatus::Cancelled;
        save_request(&env, &request);

        RequestCancelled {
            id: request_id,
            borrower,
        }
        .publish(&env);
    }

    /// Record that the treasury disbursed an approved request.
    ///
    /// This is the integration seam for the next milestone: once the treasury
    /// supports financing proposals, it will call a restricted version of this
    /// entry point. For now the cooperative admin records the reference.
    pub fn mark_disbursed(env: Env, admin: Address, request_id: u64, treasury_ref: Symbol) {
        admin.require_auth();
        let config = load_config(&env);
        if admin != config.admin {
            panic_with_error!(&env, Error::Unauthorized);
        }

        let mut request = load_request(&env, request_id);
        if request.status != RequestStatus::Approved {
            panic_with_error!(&env, Error::RequestNotApproved);
        }

        request.status = RequestStatus::Disbursed;
        request.disbursed_at = Some(env.ledger().timestamp());
        request.treasury_ref = Some(treasury_ref.clone());
        save_request(&env, &request);

        RequestDisbursed {
            id: request_id,
            treasury_ref,
        }
        .publish(&env);
    }

    pub fn set_policy(env: Env, admin: Address, approvers: Vec<Address>, threshold: u32) {
        admin.require_auth();
        let mut config = load_config(&env);
        if admin != config.admin {
            panic_with_error!(&env, Error::Unauthorized);
        }
        validate_policy(&env, &approvers, threshold);

        config.approvers = approvers.clone();
        config.threshold = threshold;
        env.storage().instance().set(&DataKey::Config, &config);
        bump_instance(&env);

        PolicyUpdated {
            approvers,
            threshold,
        }
        .publish(&env);
    }

    pub fn transfer_admin(env: Env, admin: Address, new_admin: Address) {
        admin.require_auth();
        new_admin.require_auth();
        let mut config = load_config(&env);
        if admin != config.admin {
            panic_with_error!(&env, Error::Unauthorized);
        }

        config.admin = new_admin.clone();
        env.storage().instance().set(&DataKey::Config, &config);
        bump_instance(&env);

        AdminTransferred {
            previous_admin: admin,
            new_admin,
        }
        .publish(&env);
    }

    // ---------------------------------------------------------------------
    // Views
    // ---------------------------------------------------------------------

    pub fn config(env: Env) -> FinancingConfig {
        load_config(&env)
    }

    pub fn approval_policy(env: Env) -> ApprovalPolicy {
        let config = load_config(&env);
        ApprovalPolicy {
            approvers: config.approvers,
            threshold: config.threshold,
        }
    }

    pub fn treasury_contract(env: Env) -> Address {
        load_config(&env).treasury
    }

    pub fn request_count(env: Env) -> u64 {
        request_count(&env)
    }

    pub fn get_request(env: Env, request_id: u64) -> Option<FinancingRequest> {
        env.storage()
            .persistent()
            .get(&DataKey::Request(request_id))
    }

    pub fn is_approver(env: Env, address: Address) -> bool {
        let config = load_config(&env);
        is_approver(&config, &address)
    }
}

fn bump_instance(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(LIFETIME_THRESHOLD, BUMP_AMOUNT);
}

fn load_config(env: &Env) -> FinancingConfig {
    env.storage()
        .instance()
        .get(&DataKey::Config)
        .unwrap_or_else(|| panic_with_error!(env, Error::NotInitialized))
}

fn request_count(env: &Env) -> u64 {
    env.storage()
        .instance()
        .get(&DataKey::RequestCount)
        .unwrap_or(0)
}

fn load_request(env: &Env, request_id: u64) -> FinancingRequest {
    env.storage()
        .persistent()
        .get(&DataKey::Request(request_id))
        .unwrap_or_else(|| panic_with_error!(env, Error::RequestNotFound))
}

fn save_request(env: &Env, request: &FinancingRequest) {
    let key = DataKey::Request(request.id);
    env.storage().persistent().set(&key, request);
    env.storage()
        .persistent()
        .extend_ttl(&key, LIFETIME_THRESHOLD, BUMP_AMOUNT);
}

fn is_approver(config: &FinancingConfig, address: &Address) -> bool {
    let mut found = false;
    for approver in config.approvers.iter() {
        if approver == *address {
            found = true;
            break;
        }
    }
    found
}

fn validate_policy(env: &Env, approvers: &Vec<Address>, threshold: u32) {
    let len = approvers.len();
    if len == 0 || len > MAX_APPROVERS {
        panic_with_error!(env, Error::InvalidPolicy);
    }
    if threshold == 0 || threshold > len {
        panic_with_error!(env, Error::InvalidPolicy);
    }

    for i in 0..len {
        let current = approvers.get_unchecked(i);
        for j in (i + 1)..len {
            if current == approvers.get_unchecked(j) {
                panic_with_error!(env, Error::DuplicateApprover);
            }
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use soroban_sdk::testutils::Address as _;

    struct Fixture {
        env: Env,
        client: FinancingContractClient<'static>,
        admin: Address,
        approvers: Vec<Address>,
        treasury: Address,
    }

    fn setup(threshold: u32) -> Fixture {
        let env = Env::default();
        env.mock_all_auths();

        let admin = Address::generate(&env);
        let treasury = Address::generate(&env);
        let financing = env.register(FinancingContract, ());
        let client = FinancingContractClient::new(&env, &financing);
        let approvers = Vec::from_array(
            &env,
            [
                Address::generate(&env),
                Address::generate(&env),
                Address::generate(&env),
            ],
        );

        client.initialize(
            &admin,
            &Symbol::new(&env, "kopagrid"),
            &treasury,
            &approvers,
            &threshold,
        );

        Fixture {
            env,
            client,
            admin,
            approvers,
            treasury,
        }
    }

    #[test]
    fn initialises_with_treasury_link() {
        let f = setup(2);
        let config = f.client.config();

        assert_eq!(config.admin, f.admin);
        assert_eq!(config.treasury, f.treasury);
        assert_eq!(config.threshold, 2);
        assert_eq!(f.client.treasury_contract(), f.treasury);
        assert_eq!(f.client.request_count(), 0);
    }

    #[test]
    fn request_moves_through_approval_and_disbursement() {
        let f = setup(2);
        let borrower = Address::generate(&f.env);
        let id = f.client.create_request(
            &borrower,
            &5_000_000,
            &Symbol::new(&f.env, "seed_stock"),
            &180,
        );

        assert_eq!(
            f.client.get_request(&id).unwrap().status,
            RequestStatus::Pending
        );

        let a1 = f.approvers.get_unchecked(0);
        let a2 = f.approvers.get_unchecked(1);
        f.client.approve(&a1, &id);
        assert_eq!(
            f.client.get_request(&id).unwrap().status,
            RequestStatus::Pending
        );

        f.client.approve(&a2, &id);
        assert_eq!(
            f.client.get_request(&id).unwrap().status,
            RequestStatus::Approved
        );

        f.client
            .mark_disbursed(&f.admin, &id, &Symbol::new(&f.env, "tx_123"));
        let request = f.client.get_request(&id).unwrap();
        assert_eq!(request.status, RequestStatus::Disbursed);
        assert!(request.disbursed_at.is_some());
        assert_eq!(request.treasury_ref, Some(Symbol::new(&f.env, "tx_123")));
    }

    #[test]
    fn cannot_disburse_before_approval() {
        let f = setup(2);
        let borrower = Address::generate(&f.env);
        let id = f.client.create_request(
            &borrower,
            &5_000_000,
            &Symbol::new(&f.env, "seed_stock"),
            &180,
        );

        assert!(f
            .client
            .try_mark_disbursed(&f.admin, &id, &Symbol::new(&f.env, "tx"))
            .is_err());
    }

    #[test]
    fn approver_can_reject_pending_request() {
        let f = setup(2);
        let borrower = Address::generate(&f.env);
        let id = f.client.create_request(
            &borrower,
            &5_000_000,
            &Symbol::new(&f.env, "seed_stock"),
            &180,
        );

        f.client.reject(&f.approvers.get_unchecked(0), &id);
        assert_eq!(
            f.client.get_request(&id).unwrap().status,
            RequestStatus::Rejected
        );
        assert!(f
            .client
            .try_approve(&f.approvers.get_unchecked(1), &id)
            .is_err());
    }

    #[test]
    fn borrower_can_cancel_only_pending_request() {
        let f = setup(2);
        let borrower = Address::generate(&f.env);
        let id = f.client.create_request(
            &borrower,
            &5_000_000,
            &Symbol::new(&f.env, "seed_stock"),
            &180,
        );

        f.client.cancel(&borrower, &id);
        assert_eq!(
            f.client.get_request(&id).unwrap().status,
            RequestStatus::Cancelled
        );

        assert!(f.client.try_cancel(&borrower, &id).is_err());
    }

    #[test]
    fn outsiders_and_duplicate_approvals_are_rejected() {
        let f = setup(2);
        let borrower = Address::generate(&f.env);
        let outsider = Address::generate(&f.env);
        let id = f.client.create_request(
            &borrower,
            &5_000_000,
            &Symbol::new(&f.env, "seed_stock"),
            &180,
        );

        assert!(f.client.try_approve(&outsider, &id).is_err());

        let a1 = f.approvers.get_unchecked(0);
        f.client.approve(&a1, &id);
        assert!(f.client.try_approve(&a1, &id).is_err());
    }

    #[test]
    fn validates_amount_and_term() {
        let f = setup(2);
        let borrower = Address::generate(&f.env);
        let purpose = Symbol::new(&f.env, "seed_stock");

        assert!(f
            .client
            .try_create_request(&borrower, &0, &purpose, &180)
            .is_err());
        assert!(f
            .client
            .try_create_request(&borrower, &1, &purpose, &0)
            .is_err());
        assert!(f
            .client
            .try_create_request(&borrower, &1, &purpose, &4_000)
            .is_err());
    }
}
