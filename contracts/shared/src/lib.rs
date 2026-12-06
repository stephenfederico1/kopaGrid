#![no_std]

//! Types shared by the KopaGrid Soroban contracts.
//!
//! These types are deliberately small and stable. Off-chain services mirror
//! them, but the contracts remain the source of truth for on-chain state.

use soroban_sdk::{contracttype, Address, Symbol};

/// USDC uses seven decimal places on Stellar.
pub const USDC_DECIMALS: u32 = 7;

/// One whole USDC in its smallest on-chain unit.
pub const ONE_USDC: i128 = 10_000_000;

/// Maximum number of addresses allowed in an approval policy.
pub const MAX_APPROVERS: u32 = 20;

/// A member's cooperative role.
#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Role {
    Member,
    Treasurer,
    Approver,
    Admin,
}

/// Lifecycle state of a cooperative member.
#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MemberStatus {
    Active,
    Suspended,
}

/// Lifecycle state of a treasury transfer proposal.
#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProposalStatus {
    Pending,
    Executed,
    Cancelled,
}

/// Lifecycle state of a financing request.
#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RequestStatus {
    Pending,
    Approved,
    Rejected,
    Cancelled,
    Disbursed,
}

impl RequestStatus {
    /// Returns true once the request can no longer be approved or rejected.
    pub fn is_terminal(&self) -> bool {
        matches!(
            self,
            RequestStatus::Rejected | RequestStatus::Cancelled | RequestStatus::Disbursed
        )
    }
}

/// A reusable multi-approval policy snapshot.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ApprovalPolicy {
    pub approvers: soroban_sdk::Vec<Address>,
    pub threshold: u32,
}

/// On-chain identity of a cooperative.
///
/// The full cooperative record lives off-chain (PostgreSQL). The on-chain
/// symbol is a short, stable slug used to bind a contract instance to a
/// cooperative.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CooperativeRef {
    pub cooperative_id: Symbol,
    pub admin: Address,
}
