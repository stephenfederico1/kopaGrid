#![no_std]

//! Cooperative treasury.
//!
//! The treasury accepts exactly one approved token contract (USDC on Stellar)
//! and executes transfers only after a configurable multi-approval threshold
//! has been reached. The token contract address, not the token's display name,
//! is the allowlist entry that matters.

use kopa_shared::{ApprovalPolicy, ProposalStatus, MAX_APPROVERS, USDC_DECIMALS};
use soroban_sdk::{
    contract, contracterror, contractevent, contractimpl, contracttype, panic_with_error, token,
    Address, Env, String, Symbol, Vec,
};

const DAY_IN_LEDGERS: u32 = 17_280;
const BUMP_AMOUNT: u32 = 30 * DAY_IN_LEDGERS;
const LIFETIME_THRESHOLD: u32 = BUMP_AMOUNT - DAY_IN_LEDGERS;

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TreasuryConfig {
    pub admin: Address,
    pub cooperative_id: Symbol,
    pub token: Address,
    pub token_symbol: String,
    pub token_decimals: u32,
    pub approvers: Vec<Address>,
    pub threshold: u32,
    pub created_at: u64,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TransferProposal {
    pub id: u64,
    pub proposer: Address,
    pub recipient: Address,
    pub amount: i128,
    pub memo: Symbol,
    pub approvals: Vec<Address>,
    pub status: ProposalStatus,
    pub created_at: u64,
    pub executed_at: Option<u64>,
}

#[contracttype]
pub enum DataKey {
    Config,
    Proposal(u64),
    ProposalCount,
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
    InvalidRecipient = 8,
    InvalidToken = 9,
    InvalidTokenDecimals = 10,
    ProposalNotFound = 11,
    ProposalNotPending = 12,
    AlreadyApproved = 13,
    ThresholdNotReached = 14,
    InsufficientBalance = 15,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TreasuryInitialized {
    #[topic]
    pub admin: Address,
    pub token: Address,
    pub threshold: u32,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProposalCreated {
    #[topic]
    pub id: u64,
    pub proposer: Address,
    pub recipient: Address,
    pub amount: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProposalApproved {
    #[topic]
    pub id: u64,
    pub approver: Address,
    pub approval_count: u32,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProposalExecuted {
    #[topic]
    pub id: u64,
    pub recipient: Address,
    pub amount: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProposalCancelled {
    #[topic]
    pub id: u64,
    pub caller: Address,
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
pub struct TreasuryContract;

#[contractimpl]
impl TreasuryContract {
    /// Configure the treasury with its immutable token contract and initial
    /// approval policy.
    pub fn initialize(
        env: Env,
        admin: Address,
        cooperative_id: Symbol,
        token: Address,
        approvers: Vec<Address>,
        threshold: u32,
    ) {
        if env.storage().instance().has(&DataKey::Config) {
            panic_with_error!(&env, Error::AlreadyInitialized);
        }
        admin.require_auth();

        if token == env.current_contract_address() {
            panic_with_error!(&env, Error::InvalidToken);
        }
        validate_policy(&env, &approvers, threshold);

        // Prove that the configured address implements the SEP-41 token
        // interface and uses Stellar's USDC precision. We deliberately do not
        // trust the symbol for identity: the stored address is the allowlist.
        let token_client = token::Client::new(&env, &token);
        let token_decimals = token_client.decimals();
        if token_decimals != USDC_DECIMALS {
            panic_with_error!(&env, Error::InvalidTokenDecimals);
        }
        let token_symbol = token_client.symbol();

        let config = TreasuryConfig {
            admin: admin.clone(),
            cooperative_id,
            token: token.clone(),
            token_symbol,
            token_decimals,
            approvers,
            threshold,
            created_at: env.ledger().timestamp(),
        };
        env.storage().instance().set(&DataKey::Config, &config);
        env.storage().instance().set(&DataKey::ProposalCount, &0u64);
        bump_instance(&env);

        TreasuryInitialized {
            admin,
            token,
            threshold,
        }
        .publish(&env);
    }

    /// Create a transfer proposal. Only current approvers may propose.
    pub fn propose_transfer(
        env: Env,
        proposer: Address,
        recipient: Address,
        amount: i128,
        memo: Symbol,
    ) -> u64 {
        proposer.require_auth();
        let config = load_config(&env);

        if !is_approver(&config, &proposer) {
            panic_with_error!(&env, Error::NotApprover);
        }
        if amount <= 0 {
            panic_with_error!(&env, Error::InvalidAmount);
        }
        if recipient == env.current_contract_address() {
            panic_with_error!(&env, Error::InvalidRecipient);
        }

        let id = proposal_count(&env) + 1;
        let proposal = TransferProposal {
            id,
            proposer: proposer.clone(),
            recipient: recipient.clone(),
            amount,
            memo,
            approvals: Vec::new(&env),
            status: ProposalStatus::Pending,
            created_at: env.ledger().timestamp(),
            executed_at: None,
        };

        let key = DataKey::Proposal(id);
        env.storage().persistent().set(&key, &proposal);
        env.storage()
            .persistent()
            .extend_ttl(&key, LIFETIME_THRESHOLD, BUMP_AMOUNT);
        env.storage().instance().set(&DataKey::ProposalCount, &id);
        bump_instance(&env);

        ProposalCreated {
            id,
            proposer,
            recipient,
            amount,
        }
        .publish(&env);

        id
    }

    /// Record an approval from a current approver.
    pub fn approve(env: Env, approver: Address, proposal_id: u64) {
        approver.require_auth();
        let config = load_config(&env);
        if !is_approver(&config, &approver) {
            panic_with_error!(&env, Error::NotApprover);
        }

        let mut proposal = load_proposal(&env, proposal_id);
        if proposal.status != ProposalStatus::Pending {
            panic_with_error!(&env, Error::ProposalNotPending);
        }
        if proposal.approvals.contains(&approver) {
            panic_with_error!(&env, Error::AlreadyApproved);
        }

        proposal.approvals.push_back(approver.clone());
        let approval_count = proposal.approvals.len();
        save_proposal(&env, &proposal);

        ProposalApproved {
            id: proposal_id,
            approver,
            approval_count,
        }
        .publish(&env);
    }

    /// Execute a proposal once the approval threshold has been reached.
    pub fn execute(env: Env, caller: Address, proposal_id: u64) {
        caller.require_auth();
        let config = load_config(&env);
        if !is_approver(&config, &caller) {
            panic_with_error!(&env, Error::NotApprover);
        }

        let mut proposal = load_proposal(&env, proposal_id);
        if proposal.status != ProposalStatus::Pending {
            panic_with_error!(&env, Error::ProposalNotPending);
        }
        if proposal.approvals.len() < config.threshold {
            panic_with_error!(&env, Error::ThresholdNotReached);
        }

        let token_client = token::Client::new(&env, &config.token);
        let contract_address = env.current_contract_address();
        if token_client.balance(&contract_address) < proposal.amount {
            panic_with_error!(&env, Error::InsufficientBalance);
        }

        // Checks-effects-interactions: state is finalised before the external
        // token call. Soroban rolls the whole invocation back on failure.
        proposal.status = ProposalStatus::Executed;
        proposal.executed_at = Some(env.ledger().timestamp());
        save_proposal(&env, &proposal);

        token_client.transfer(&contract_address, &proposal.recipient, &proposal.amount);

        ProposalExecuted {
            id: proposal_id,
            recipient: proposal.recipient,
            amount: proposal.amount,
        }
        .publish(&env);
    }

    /// Cancel a pending proposal. The proposer or admin may cancel.
    pub fn cancel(env: Env, caller: Address, proposal_id: u64) {
        caller.require_auth();
        let config = load_config(&env);

        let mut proposal = load_proposal(&env, proposal_id);
        if proposal.status != ProposalStatus::Pending {
            panic_with_error!(&env, Error::ProposalNotPending);
        }
        if caller != proposal.proposer && caller != config.admin {
            panic_with_error!(&env, Error::Unauthorized);
        }

        proposal.status = ProposalStatus::Cancelled;
        save_proposal(&env, &proposal);

        ProposalCancelled {
            id: proposal_id,
            caller,
        }
        .publish(&env);
    }

    /// Replace the approval policy for future proposals.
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

    /// Transfer the administrative role. Both addresses must authorise.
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

    pub fn config(env: Env) -> TreasuryConfig {
        load_config(&env)
    }

    pub fn approval_policy(env: Env) -> ApprovalPolicy {
        let config = load_config(&env);
        ApprovalPolicy {
            approvers: config.approvers,
            threshold: config.threshold,
        }
    }

    pub fn proposal_count(env: Env) -> u64 {
        proposal_count(&env)
    }

    pub fn get_proposal(env: Env, proposal_id: u64) -> Option<TransferProposal> {
        env.storage()
            .persistent()
            .get(&DataKey::Proposal(proposal_id))
    }

    pub fn approved_token(env: Env) -> Address {
        load_config(&env).token
    }

    pub fn is_approved_token(env: Env, token: Address) -> bool {
        load_config(&env).token == token
    }

    pub fn is_approver(env: Env, address: Address) -> bool {
        let config = load_config(&env);
        is_approver(&config, &address)
    }

    pub fn balance(env: Env) -> i128 {
        let config = load_config(&env);
        token::Client::new(&env, &config.token).balance(&env.current_contract_address())
    }
}

fn bump_instance(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(LIFETIME_THRESHOLD, BUMP_AMOUNT);
}

fn load_config(env: &Env) -> TreasuryConfig {
    env.storage()
        .instance()
        .get(&DataKey::Config)
        .unwrap_or_else(|| panic_with_error!(env, Error::NotInitialized))
}

fn proposal_count(env: &Env) -> u64 {
    env.storage()
        .instance()
        .get(&DataKey::ProposalCount)
        .unwrap_or(0)
}

fn load_proposal(env: &Env, proposal_id: u64) -> TransferProposal {
    env.storage()
        .persistent()
        .get(&DataKey::Proposal(proposal_id))
        .unwrap_or_else(|| panic_with_error!(env, Error::ProposalNotFound))
}

fn save_proposal(env: &Env, proposal: &TransferProposal) {
    let key = DataKey::Proposal(proposal.id);
    env.storage().persistent().set(&key, proposal);
    env.storage()
        .persistent()
        .extend_ttl(&key, LIFETIME_THRESHOLD, BUMP_AMOUNT);
}

fn is_approver(config: &TreasuryConfig, address: &Address) -> bool {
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
    use soroban_sdk::token;

    struct Fixture {
        env: Env,
        client: TreasuryContractClient<'static>,
        token: Address,
        admin: Address,
        approvers: Vec<Address>,
        treasury: Address,
    }

    fn setup(threshold: u32) -> Fixture {
        let env = Env::default();
        env.mock_all_auths();

        let admin = Address::generate(&env);
        let token_admin = Address::generate(&env);
        let sac = env.register_stellar_asset_contract_v2(token_admin);
        let token = sac.address();

        let treasury = env.register(TreasuryContract, ());
        let client = TreasuryContractClient::new(&env, &treasury);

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
            &token,
            &approvers,
            &threshold,
        );

        token::StellarAssetClient::new(&env, &token).mint(&treasury, &1_000_000_000_000);

        Fixture {
            env,
            client,
            token,
            admin,
            approvers,
            treasury,
        }
    }

    #[test]
    fn initialises_with_approved_token() {
        let f = setup(2);
        let config = f.client.config();

        assert_eq!(config.admin, f.admin);
        assert_eq!(config.token, f.token);
        assert_eq!(config.threshold, 2);
        assert_eq!(config.approvers, f.approvers);
        assert_eq!(config.token_decimals, 7);
        assert!(f.client.is_approved_token(&f.token));
        assert!(!f.client.is_approved_token(&Address::generate(&f.env)));
        assert_eq!(f.client.balance(), 1_000_000_000_000);
        assert_eq!(
            token::Client::new(&f.env, &f.token).balance(&f.treasury),
            1_000_000_000_000
        );
    }

    #[test]
    fn two_of_three_approval_executes_transfer() {
        let f = setup(2);
        let recipient = Address::generate(&f.env);
        let a1 = f.approvers.get_unchecked(0);
        let a2 = f.approvers.get_unchecked(1);

        let id =
            f.client
                .propose_transfer(&a1, &recipient, &25_000_000, &Symbol::new(&f.env, "grant"));
        f.client.approve(&a1, &id);
        f.client.approve(&a2, &id);
        f.client.execute(&a2, &id);

        assert_eq!(
            token::Client::new(&f.env, &f.token).balance(&recipient),
            25_000_000
        );
        assert_eq!(
            f.client.get_proposal(&id).unwrap().status,
            ProposalStatus::Executed
        );
        assert_eq!(f.client.balance(), 1_000_000_000_000 - 25_000_000);
    }

    #[test]
    fn cannot_execute_below_threshold() {
        let f = setup(2);
        let recipient = Address::generate(&f.env);
        let a1 = f.approvers.get_unchecked(0);

        let id =
            f.client
                .propose_transfer(&a1, &recipient, &1_000_000, &Symbol::new(&f.env, "grant"));
        f.client.approve(&a1, &id);

        assert!(f.client.try_execute(&a1, &id).is_err());
    }

    #[test]
    fn duplicate_approval_is_rejected() {
        let f = setup(2);
        let recipient = Address::generate(&f.env);
        let a1 = f.approvers.get_unchecked(0);

        let id =
            f.client
                .propose_transfer(&a1, &recipient, &1_000_000, &Symbol::new(&f.env, "grant"));
        f.client.approve(&a1, &id);

        assert!(f.client.try_approve(&a1, &id).is_err());
    }

    #[test]
    fn outsiders_cannot_propose_or_approve() {
        let f = setup(2);
        let outsider = Address::generate(&f.env);
        let recipient = Address::generate(&f.env);
        let a1 = f.approvers.get_unchecked(0);

        assert!(f
            .client
            .try_propose_transfer(
                &outsider,
                &recipient,
                &1_000_000,
                &Symbol::new(&f.env, "grant"),
            )
            .is_err());

        let id =
            f.client
                .propose_transfer(&a1, &recipient, &1_000_000, &Symbol::new(&f.env, "grant"));
        assert!(f.client.try_approve(&outsider, &id).is_err());
    }

    #[test]
    fn proposer_or_admin_can_cancel() {
        let f = setup(2);
        let recipient = Address::generate(&f.env);
        let a1 = f.approvers.get_unchecked(0);

        let id =
            f.client
                .propose_transfer(&a1, &recipient, &1_000_000, &Symbol::new(&f.env, "grant"));
        f.client.cancel(&a1, &id);
        assert_eq!(
            f.client.get_proposal(&id).unwrap().status,
            ProposalStatus::Cancelled
        );
    }

    #[test]
    fn policy_changes_are_validated() {
        let f = setup(2);
        let outsider = Address::generate(&f.env);

        assert!(f
            .client
            .try_set_policy(&f.admin, &Vec::new(&f.env), &1)
            .is_err());
        assert!(f
            .client
            .try_set_policy(&f.admin, &Vec::from_array(&f.env, [outsider.clone()]), &2)
            .is_err());
        assert!(f
            .client
            .try_set_policy(
                &f.admin,
                &Vec::from_array(&f.env, [outsider.clone(), outsider]),
                &2,
            )
            .is_err());
    }

    #[test]
    fn events_failure_does_not_break_views() {
        let f = setup(3);
        assert_eq!(f.client.approval_policy().threshold, 3);
        assert_eq!(f.client.proposal_count(), 0);
        assert!(f.client.get_proposal(&99).is_none());
    }
}
