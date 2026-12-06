use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

use crate::validation;

#[derive(Debug, Serialize, FromRow)]
pub struct Cooperative {
    pub id: Uuid,
    pub name: String,
    pub slug: String,
    pub stellar_network: String,
    pub cooperative_symbol: String,
    pub membership_contract_id: Option<String>,
    pub treasury_contract_id: Option<String>,
    pub financing_contract_id: Option<String>,
    pub treasury_token_address: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateCooperativeRequest {
    pub name: String,
    pub slug: String,
    #[serde(default = "default_network")]
    pub stellar_network: String,
    pub cooperative_symbol: String,
    #[serde(default)]
    pub membership_contract_id: Option<String>,
    #[serde(default)]
    pub treasury_contract_id: Option<String>,
    #[serde(default)]
    pub financing_contract_id: Option<String>,
    #[serde(default)]
    pub treasury_token_address: Option<String>,
}

impl CreateCooperativeRequest {
    pub fn validate(&self) -> Result<(), String> {
        validation::validate_name(&self.name)?;
        validation::validate_slug(&self.slug)?;
        validation::validate_network(&self.stellar_network)?;
        validation::validate_symbol(&self.cooperative_symbol)?;
        validate_optional_contract("membership_contract_id", &self.membership_contract_id)?;
        validate_optional_contract("treasury_contract_id", &self.treasury_contract_id)?;
        validate_optional_contract("financing_contract_id", &self.financing_contract_id)?;
        validate_optional_contract("treasury_token_address", &self.treasury_token_address)?;
        Ok(())
    }
}

#[derive(Debug, Deserialize)]
pub struct UpdateCooperativeRequest {
    pub name: Option<String>,
    pub stellar_network: Option<String>,
    pub membership_contract_id: Option<String>,
    pub treasury_contract_id: Option<String>,
    pub financing_contract_id: Option<String>,
    pub treasury_token_address: Option<String>,
}

impl UpdateCooperativeRequest {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value) = &self.name {
            validation::validate_name(value)?;
        }
        if let Some(value) = &self.stellar_network {
            validation::validate_network(value)?;
        }
        validate_optional_contract("membership_contract_id", &self.membership_contract_id)?;
        validate_optional_contract("treasury_contract_id", &self.treasury_contract_id)?;
        validate_optional_contract("financing_contract_id", &self.financing_contract_id)?;
        validate_optional_contract("treasury_token_address", &self.treasury_token_address)?;
        Ok(())
    }
}

#[derive(Debug, Serialize, FromRow)]
pub struct Member {
    pub id: Uuid,
    pub cooperative_id: Uuid,
    pub stellar_address: String,
    pub display_name: String,
    pub role: String,
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateMemberRequest {
    pub stellar_address: String,
    pub display_name: String,
    #[serde(default = "default_role")]
    pub role: String,
    #[serde(default = "default_member_status")]
    pub status: String,
}

impl CreateMemberRequest {
    pub fn validate(&self) -> Result<(), String> {
        validation::validate_account_address("stellar_address", &self.stellar_address)?;
        validation::validate_display_name(&self.display_name)?;
        validation::validate_role(&self.role)?;
        validation::validate_member_status(&self.status)?;
        Ok(())
    }
}

#[derive(Debug, Deserialize)]
pub struct UpdateMemberRequest {
    pub display_name: Option<String>,
    pub role: Option<String>,
    pub status: Option<String>,
}

impl UpdateMemberRequest {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value) = &self.display_name {
            validation::validate_display_name(value)?;
        }
        if let Some(value) = &self.role {
            validation::validate_role(value)?;
        }
        if let Some(value) = &self.status {
            validation::validate_member_status(value)?;
        }
        Ok(())
    }
}

#[derive(Debug, Serialize, FromRow)]
pub struct FinancingRequest {
    pub id: Uuid,
    pub cooperative_id: Uuid,
    pub on_chain_request_id: i64,
    pub borrower_address: String,
    pub amount_units: i64,
    pub purpose: String,
    pub term_days: i32,
    pub status: String,
    pub approved_by: Vec<String>,
    pub disbursement_ref: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateFinancingRequestRequest {
    pub on_chain_request_id: i64,
    pub borrower_address: String,
    pub amount_units: i64,
    pub purpose: String,
    pub term_days: i32,
    #[serde(default = "default_financing_status")]
    pub status: String,
    #[serde(default)]
    pub approved_by: Vec<String>,
    #[serde(default)]
    pub disbursement_ref: Option<String>,
}

impl CreateFinancingRequestRequest {
    pub fn validate(&self) -> Result<(), String> {
        validation::validate_on_chain_id(self.on_chain_request_id)?;
        validation::validate_account_address("borrower_address", &self.borrower_address)?;
        validation::validate_amount_units(self.amount_units)?;
        validation::validate_purpose(&self.purpose)?;
        validation::validate_term_days(self.term_days)?;
        validation::validate_financing_status(&self.status)?;
        validation::validate_address_list("approved_by", &self.approved_by)?;
        Ok(())
    }
}

#[derive(Debug, Deserialize)]
pub struct UpdateFinancingRequestRequest {
    pub status: Option<String>,
    pub approved_by: Option<Vec<String>>,
    pub disbursement_ref: Option<String>,
}

impl UpdateFinancingRequestRequest {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value) = &self.status {
            validation::validate_financing_status(value)?;
        }
        if let Some(value) = &self.approved_by {
            validation::validate_address_list("approved_by", value)?;
        }
        Ok(())
    }
}

#[derive(Debug, Serialize, FromRow)]
pub struct TreasuryProposal {
    pub id: Uuid,
    pub cooperative_id: Uuid,
    pub on_chain_proposal_id: i64,
    pub proposer_address: String,
    pub recipient_address: String,
    pub amount_units: i64,
    pub memo: Option<String>,
    pub status: String,
    pub approvals: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateTreasuryProposalRequest {
    pub on_chain_proposal_id: i64,
    pub proposer_address: String,
    pub recipient_address: String,
    pub amount_units: i64,
    #[serde(default)]
    pub memo: Option<String>,
    #[serde(default = "default_proposal_status")]
    pub status: String,
    #[serde(default)]
    pub approvals: Vec<String>,
}

impl CreateTreasuryProposalRequest {
    pub fn validate(&self) -> Result<(), String> {
        validation::validate_on_chain_id(self.on_chain_proposal_id)?;
        validation::validate_account_address("proposer_address", &self.proposer_address)?;
        validation::validate_account_address("recipient_address", &self.recipient_address)?;
        validation::validate_amount_units(self.amount_units)?;
        if let Some(value) = &self.memo {
            validation::validate_memo(value)?;
        }
        validation::validate_proposal_status(&self.status)?;
        validation::validate_address_list("approvals", &self.approvals)?;
        Ok(())
    }
}

#[derive(Debug, Deserialize)]
pub struct UpdateTreasuryProposalRequest {
    pub status: Option<String>,
    pub approvals: Option<Vec<String>>,
}

impl UpdateTreasuryProposalRequest {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(value) = &self.status {
            validation::validate_proposal_status(value)?;
        }
        if let Some(value) = &self.approvals {
            validation::validate_address_list("approvals", value)?;
        }
        Ok(())
    }
}

fn validate_optional_contract(label: &str, value: &Option<String>) -> Result<(), String> {
    match value {
        Some(value) => validation::validate_contract_id(label, value),
        None => Ok(()),
    }
}

fn default_network() -> String {
    "testnet".into()
}

fn default_role() -> String {
    "member".into()
}

fn default_member_status() -> String {
    "active".into()
}

fn default_financing_status() -> String {
    "pending".into()
}

fn default_proposal_status() -> String {
    "pending".into()
}
