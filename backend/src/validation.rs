//! Request validation shared by the HTTP handlers.
//!
//! These checks complement database constraints and contract-side checks; they
//! are not a substitute for either.

pub const NETWORKS: [&str; 4] = ["local", "testnet", "futurenet", "mainnet"];
pub const ROLES: [&str; 4] = ["member", "treasurer", "approver", "admin"];
pub const MEMBER_STATUSES: [&str; 3] = ["active", "suspended", "removed"];
pub const FINANCING_STATUSES: [&str; 5] =
    ["pending", "approved", "rejected", "cancelled", "disbursed"];
pub const PROPOSAL_STATUSES: [&str; 3] = ["pending", "executed", "cancelled"];

pub fn validate_name(value: &str) -> Result<(), String> {
    let len = value.trim().chars().count();
    if len == 0 || len > 120 {
        return Err("name must be between 1 and 120 characters".into());
    }
    Ok(())
}

pub fn validate_slug(value: &str) -> Result<(), String> {
    if value.len() < 3 || value.len() > 48 {
        return Err("slug must be between 3 and 48 characters".into());
    }
    if value.starts_with('-') || value.ends_with('-') {
        return Err("slug must not start or end with a hyphen".into());
    }
    if !value
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err("slug may contain only lowercase letters, digits and hyphens".into());
    }
    Ok(())
}

pub fn validate_network(value: &str) -> Result<(), String> {
    validate_choice("stellar_network", value, &NETWORKS)
}

pub fn validate_symbol(value: &str) -> Result<(), String> {
    if value.is_empty() || value.len() > 32 {
        return Err("cooperative_symbol must be between 1 and 32 characters".into());
    }
    if !value
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return Err("cooperative_symbol may contain only letters, digits and underscores".into());
    }
    Ok(())
}

pub fn validate_role(value: &str) -> Result<(), String> {
    validate_choice("role", value, &ROLES)
}

pub fn validate_member_status(value: &str) -> Result<(), String> {
    validate_choice("status", value, &MEMBER_STATUSES)
}

pub fn validate_financing_status(value: &str) -> Result<(), String> {
    validate_choice("status", value, &FINANCING_STATUSES)
}

pub fn validate_proposal_status(value: &str) -> Result<(), String> {
    validate_choice("status", value, &PROPOSAL_STATUSES)
}

pub fn validate_contract_id(label: &str, value: &str) -> Result<(), String> {
    if !is_strkey(value, b'C') {
        return Err(format!("{label} must be a Stellar contract address (C...)"));
    }
    Ok(())
}

pub fn validate_account_address(label: &str, value: &str) -> Result<(), String> {
    if !is_strkey(value, b'G') {
        return Err(format!("{label} must be a Stellar account address (G...)"));
    }
    Ok(())
}

pub fn validate_display_name(value: &str) -> Result<(), String> {
    let len = value.trim().chars().count();
    if len == 0 || len > 120 {
        return Err("display_name must be between 1 and 120 characters".into());
    }
    Ok(())
}

pub fn validate_amount_units(value: i64) -> Result<(), String> {
    if value <= 0 {
        return Err("amount_units must be greater than zero".into());
    }
    Ok(())
}

pub fn validate_term_days(value: i32) -> Result<(), String> {
    if !(1..=3_650).contains(&value) {
        return Err("term_days must be between 1 and 3650".into());
    }
    Ok(())
}

pub fn validate_purpose(value: &str) -> Result<(), String> {
    let len = value.trim().chars().count();
    if len == 0 || len > 280 {
        return Err("purpose must be between 1 and 280 characters".into());
    }
    Ok(())
}

pub fn validate_memo(value: &str) -> Result<(), String> {
    if value.chars().count() > 120 {
        return Err("memo must be at most 120 characters".into());
    }
    Ok(())
}

pub fn validate_on_chain_id(value: i64) -> Result<(), String> {
    if value <= 0 {
        return Err("on-chain identifiers must be greater than zero".into());
    }
    Ok(())
}

pub fn validate_address_list(label: &str, values: &[String]) -> Result<(), String> {
    if values.len() > 20 {
        return Err(format!("{label} may contain at most 20 addresses"));
    }
    for (index, value) in values.iter().enumerate() {
        validate_account_address(&format!("{label}[{index}]"), value)?;
        if values[..index].contains(value) {
            return Err(format!("{label} contains a duplicate address: {value}"));
        }
    }
    Ok(())
}

fn validate_choice(label: &str, value: &str, choices: &[&str]) -> Result<(), String> {
    if choices.contains(&value) {
        Ok(())
    } else {
        Err(format!("{label} must be one of: {}", choices.join(", ")))
    }
}

/// Stellar StrKey values are 56 characters: one version byte encoded as a
/// letter (G for accounts, C for contracts) followed by 55 base32 characters.
fn is_strkey(value: &str, prefix: u8) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 56
        && bytes[0] == prefix
        && bytes
            .iter()
            .all(|b| b.is_ascii_uppercase() || (b'2'..=b'7').contains(b))
}

#[cfg(test)]
mod test {
    use super::*;

    fn account(prefix: char) -> String {
        let mut value = String::with_capacity(56);
        value.push(prefix);
        value.push_str(&"A".repeat(55));
        value
    }

    #[test]
    fn validates_stellar_addresses() {
        assert!(validate_account_address("borrower", &account('G')).is_ok());
        assert!(validate_contract_address_for_test(&account('C')));
        assert!(validate_account_address("borrower", &account('C')).is_err());
        assert!(validate_account_address("borrower", "GABC").is_err());
        assert!(validate_account_address("borrower", &"G1".repeat(28)).is_err());
    }

    fn validate_contract_address_for_test(value: &str) -> bool {
        validate_contract_id("contract", value).is_ok()
    }

    #[test]
    fn validates_slug_and_symbol() {
        assert!(validate_slug("kopagrid-nairobi").is_ok());
        assert!(validate_slug("-bad").is_err());
        assert!(validate_slug("Bad").is_err());
        assert!(validate_symbol("kopagrid_nairobi").is_ok());
        assert!(validate_symbol("has space").is_err());
        assert!(validate_symbol(&"a".repeat(33)).is_err());
    }

    #[test]
    fn validates_choices() {
        assert!(validate_network("testnet").is_ok());
        assert!(validate_network("main-net").is_err());
        assert!(validate_role("approver").is_ok());
        assert!(validate_role("owner").is_err());
        assert!(validate_financing_status("disbursed").is_ok());
        assert!(validate_proposal_status("executed").is_ok());
    }

    #[test]
    fn rejects_duplicate_addresses() {
        let value = account('G');
        assert!(validate_address_list("approvers", &[value.clone(), value.clone()]).is_err());
        assert!(validate_address_list("approvers", &[value]).is_ok());
    }
}
