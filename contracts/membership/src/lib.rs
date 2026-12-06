#![no_std]

//! Cooperative membership and role registry.
//!
//! Each deployed instance belongs to exactly one cooperative. The cooperative
//! slug is stored on-chain for binding and indexing; the full cooperative
//! record lives in the KopaGrid backend.

use kopa_shared::{MemberStatus, Role};
use soroban_sdk::{
    contract, contracterror, contractevent, contractimpl, contracttype, panic_with_error, Address,
    Env, Symbol,
};

const DAY_IN_LEDGERS: u32 = 17_280;
const BUMP_AMOUNT: u32 = 30 * DAY_IN_LEDGERS;
const LIFETIME_THRESHOLD: u32 = BUMP_AMOUNT - DAY_IN_LEDGERS;

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Member {
    pub address: Address,
    pub role: Role,
    pub status: MemberStatus,
    pub joined_at: u64,
}

#[contracttype]
pub enum DataKey {
    Admin,
    CooperativeId,
    Member(Address),
    MemberCount,
}

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    AlreadyInitialized = 1,
    NotInitialized = 2,
    Unauthorized = 3,
    MemberAlreadyExists = 4,
    MemberNotFound = 5,
    CannotRemoveAdmin = 6,
    CannotAssignAdminRole = 7,
    InvalidMember = 8,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MemberAdded {
    #[topic]
    pub member: Address,
    pub role: Role,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MemberRemoved {
    #[topic]
    pub member: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RoleChanged {
    #[topic]
    pub member: Address,
    pub role: Role,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StatusChanged {
    #[topic]
    pub member: Address,
    pub status: MemberStatus,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdminTransferred {
    #[topic]
    pub previous_admin: Address,
    pub new_admin: Address,
}

#[contract]
pub struct MembershipContract;

#[contractimpl]
impl MembershipContract {
    /// Initialise the registry. The admin is automatically enrolled.
    pub fn initialize(env: Env, admin: Address, cooperative_id: Symbol) {
        if env.storage().instance().has(&DataKey::Admin) {
            panic_with_error!(&env, Error::AlreadyInitialized);
        }
        admin.require_auth();

        env.storage().instance().set(&DataKey::Admin, &admin);
        env.storage()
            .instance()
            .set(&DataKey::CooperativeId, &cooperative_id);
        env.storage().instance().set(&DataKey::MemberCount, &1u32);

        write_member(&env, &admin, Role::Admin, MemberStatus::Active);
        bump_instance(&env);
    }

    /// Add an active member. Only the cooperative admin may do this.
    pub fn add_member(env: Env, caller: Address, member: Address, role: Role) -> Member {
        caller.require_auth();
        require_admin(&env, &caller);

        if role == Role::Admin {
            panic_with_error!(&env, Error::CannotAssignAdminRole);
        }
        if env
            .storage()
            .persistent()
            .has(&DataKey::Member(member.clone()))
        {
            panic_with_error!(&env, Error::MemberAlreadyExists);
        }

        let stored = write_member(&env, &member, role, MemberStatus::Active);
        let count = member_count(&env) + 1;
        env.storage().instance().set(&DataKey::MemberCount, &count);

        MemberAdded { member, role }.publish(&env);

        stored
    }

    /// Change a member's role. The admin's role can only change through
    /// `transfer_admin`.
    pub fn set_role(env: Env, caller: Address, member: Address, role: Role) {
        caller.require_auth();
        require_admin(&env, &caller);

        if role == Role::Admin {
            panic_with_error!(&env, Error::CannotAssignAdminRole);
        }
        if member == admin(&env) {
            panic_with_error!(&env, Error::Unauthorized);
        }

        let mut stored = load_member(&env, &member);
        stored.role = role;
        save_member(&env, &stored);

        RoleChanged { member, role }.publish(&env);
    }

    /// Suspend or reactivate a member without deleting their history.
    pub fn set_member_status(env: Env, caller: Address, member: Address, status: MemberStatus) {
        caller.require_auth();
        require_admin(&env, &caller);

        if member == admin(&env) {
            panic_with_error!(&env, Error::Unauthorized);
        }

        let mut stored = load_member(&env, &member);
        stored.status = status;
        save_member(&env, &stored);

        StatusChanged { member, status }.publish(&env);
    }

    /// Remove a member entirely. The admin cannot be removed.
    pub fn remove_member(env: Env, caller: Address, member: Address) {
        caller.require_auth();
        require_admin(&env, &caller);

        if member == admin(&env) {
            panic_with_error!(&env, Error::CannotRemoveAdmin);
        }
        load_member(&env, &member);

        env.storage()
            .persistent()
            .remove(&DataKey::Member(member.clone()));
        let count = member_count(&env).saturating_sub(1);
        env.storage().instance().set(&DataKey::MemberCount, &count);

        MemberRemoved { member }.publish(&env);
    }

    /// Move the cooperative admin role to an existing active member.
    pub fn transfer_admin(env: Env, caller: Address, new_admin: Address) {
        caller.require_auth();
        require_admin(&env, &caller);
        new_admin.require_auth();

        if new_admin == caller {
            return;
        }

        let mut new_admin_member = load_member(&env, &new_admin);
        if new_admin_member.status != MemberStatus::Active {
            panic_with_error!(&env, Error::InvalidMember);
        }
        new_admin_member.role = Role::Admin;
        save_member(&env, &new_admin_member);

        let mut previous = load_member(&env, &caller);
        previous.role = Role::Member;
        save_member(&env, &previous);

        env.storage().instance().set(&DataKey::Admin, &new_admin);

        AdminTransferred {
            previous_admin: caller,
            new_admin,
        }
        .publish(&env);
    }

    // ---------------------------------------------------------------------
    // Views
    // ---------------------------------------------------------------------

    pub fn admin(env: Env) -> Address {
        admin(&env)
    }

    pub fn cooperative_id(env: Env) -> Symbol {
        env.storage()
            .instance()
            .get(&DataKey::CooperativeId)
            .unwrap_or_else(|| panic_with_error!(&env, Error::NotInitialized))
    }

    pub fn member_count(env: Env) -> u32 {
        member_count(&env)
    }

    pub fn get_member(env: Env, member: Address) -> Option<Member> {
        env.storage().persistent().get(&DataKey::Member(member))
    }

    pub fn is_member(env: Env, member: Address) -> bool {
        match env
            .storage()
            .persistent()
            .get::<DataKey, Member>(&DataKey::Member(member))
        {
            Some(stored) => stored.status == MemberStatus::Active,
            None => false,
        }
    }

    pub fn has_role(env: Env, member: Address, role: Role) -> bool {
        match env
            .storage()
            .persistent()
            .get::<DataKey, Member>(&DataKey::Member(member))
        {
            Some(stored) => stored.status == MemberStatus::Active && stored.role == role,
            None => false,
        }
    }
}

fn bump_instance(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(LIFETIME_THRESHOLD, BUMP_AMOUNT);
}

fn admin(env: &Env) -> Address {
    env.storage()
        .instance()
        .get(&DataKey::Admin)
        .unwrap_or_else(|| panic_with_error!(env, Error::NotInitialized))
}

fn require_admin(env: &Env, caller: &Address) {
    if *caller != admin(env) {
        panic_with_error!(env, Error::Unauthorized);
    }
}

fn member_count(env: &Env) -> u32 {
    env.storage()
        .instance()
        .get(&DataKey::MemberCount)
        .unwrap_or(0)
}

fn load_member(env: &Env, member: &Address) -> Member {
    env.storage()
        .persistent()
        .get(&DataKey::Member(member.clone()))
        .unwrap_or_else(|| panic_with_error!(env, Error::MemberNotFound))
}

fn write_member(env: &Env, member: &Address, role: Role, status: MemberStatus) -> Member {
    let stored = Member {
        address: member.clone(),
        role,
        status,
        joined_at: env.ledger().timestamp(),
    };
    save_member(env, &stored);
    stored
}

fn save_member(env: &Env, member: &Member) {
    let key = DataKey::Member(member.address.clone());
    env.storage().persistent().set(&key, member);
    env.storage()
        .persistent()
        .extend_ttl(&key, LIFETIME_THRESHOLD, BUMP_AMOUNT);
}

#[cfg(test)]
mod test {
    use super::*;
    use soroban_sdk::testutils::Address as _;

    fn setup() -> (Env, MembershipContractClient<'static>, Address, Symbol) {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register(MembershipContract, ());
        let client = MembershipContractClient::new(&env, &contract_id);
        let admin = Address::generate(&env);
        let cooperative = Symbol::new(&env, "kopagrid");
        client.initialize(&admin, &cooperative);
        (env, client, admin, cooperative)
    }

    #[test]
    fn initialises_admin_as_member() {
        let (_env, client, admin, cooperative) = setup();

        assert_eq!(client.admin(), admin);
        assert_eq!(client.cooperative_id(), cooperative);
        assert_eq!(client.member_count(), 1);
        assert!(client.is_member(&admin));
        assert!(client.has_role(&admin, &Role::Admin));
    }

    #[test]
    fn admin_can_add_and_promote_members() {
        let (env, client, admin, _) = setup();
        let member = Address::generate(&env);

        client.add_member(&admin, &member, &Role::Member);
        assert!(client.is_member(&member));
        assert_eq!(client.member_count(), 2);

        client.set_role(&admin, &member, &Role::Approver);
        assert!(client.has_role(&member, &Role::Approver));
        assert!(!client.has_role(&member, &Role::Member));
    }

    #[test]
    fn suspended_members_lose_access() {
        let (env, client, admin, _) = setup();
        let member = Address::generate(&env);

        client.add_member(&admin, &member, &Role::Treasurer);
        client.set_member_status(&admin, &member, &MemberStatus::Suspended);

        assert!(!client.is_member(&member));
        assert!(!client.has_role(&member, &Role::Treasurer));
        assert_eq!(
            client.get_member(&member).unwrap().status,
            MemberStatus::Suspended
        );
    }

    #[test]
    fn admin_can_transfer_and_remove_members() {
        let (env, client, admin, _) = setup();
        let next_admin = Address::generate(&env);
        let member = Address::generate(&env);

        client.add_member(&admin, &next_admin, &Role::Member);
        client.add_member(&admin, &member, &Role::Member);
        client.transfer_admin(&admin, &next_admin);

        assert_eq!(client.admin(), next_admin);
        assert!(client.has_role(&next_admin, &Role::Admin));
        assert!(client.has_role(&admin, &Role::Member));

        client.remove_member(&next_admin, &member);
        assert!(!client.is_member(&member));
        assert_eq!(client.member_count(), 2);
    }

    #[test]
    fn non_admin_cannot_add_members() {
        let (env, client, admin, _) = setup();
        let member = Address::generate(&env);
        let outsider = Address::generate(&env);

        client.add_member(&admin, &member, &Role::Member);
        env.mock_auths(&[]);

        assert!(client
            .try_add_member(&outsider, &member, &Role::Member)
            .is_err());
    }

    #[test]
    fn cannot_remove_or_demote_admin() {
        let (env, client, admin, _) = setup();
        let member = Address::generate(&env);

        assert!(client.try_remove_member(&admin, &admin).is_err());
        assert!(client.try_set_role(&admin, &admin, &Role::Member).is_err());
        assert!(client
            .try_add_member(&admin, &member, &Role::Admin)
            .is_err());
    }

    #[test]
    fn duplicate_members_are_rejected() {
        let (env, client, admin, _) = setup();
        let member = Address::generate(&env);

        client.add_member(&admin, &member, &Role::Member);
        assert!(client
            .try_add_member(&admin, &member, &Role::Member)
            .is_err());
    }
}
