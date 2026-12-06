-- KopaGrid v0.1.0 initial schema.
--
-- PostgreSQL is an operational mirror and coordination layer. On-chain
-- contracts remain authoritative for roles, approval policy, and state
-- transitions. Records created through the API are deliberately marked with
-- their on-chain identifiers so reconciliation can detect drift.

CREATE TABLE cooperatives (
    id UUID PRIMARY KEY,
    name TEXT NOT NULL CHECK (char_length(name) BETWEEN 1 AND 120),
    slug TEXT NOT NULL UNIQUE
        CHECK (slug ~ '^[a-z0-9]([a-z0-9-]*[a-z0-9])?$' AND char_length(slug) BETWEEN 3 AND 48),
    stellar_network TEXT NOT NULL DEFAULT 'testnet'
        CHECK (stellar_network IN ('local', 'testnet', 'futurenet', 'mainnet')),
    cooperative_symbol TEXT NOT NULL UNIQUE
        CHECK (cooperative_symbol ~ '^[A-Za-z0-9_]{1,32}$'),
    membership_contract_id TEXT
        CHECK (membership_contract_id ~ '^C[A-Z2-7]{55}$'),
    treasury_contract_id TEXT
        CHECK (treasury_contract_id ~ '^C[A-Z2-7]{55}$'),
    financing_contract_id TEXT
        CHECK (financing_contract_id ~ '^C[A-Z2-7]{55}$'),
    treasury_token_address TEXT
        CHECK (treasury_token_address ~ '^C[A-Z2-7]{55}$'),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE members (
    id UUID PRIMARY KEY,
    cooperative_id UUID NOT NULL REFERENCES cooperatives(id) ON DELETE CASCADE,
    stellar_address TEXT NOT NULL CHECK (stellar_address ~ '^G[A-Z2-7]{55}$'),
    display_name TEXT NOT NULL CHECK (char_length(display_name) BETWEEN 1 AND 120),
    role TEXT NOT NULL DEFAULT 'member'
        CHECK (role IN ('member', 'treasurer', 'approver', 'admin')),
    status TEXT NOT NULL DEFAULT 'active'
        CHECK (status IN ('active', 'suspended', 'removed')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (cooperative_id, stellar_address)
);

CREATE TABLE financing_requests (
    id UUID PRIMARY KEY,
    cooperative_id UUID NOT NULL REFERENCES cooperatives(id) ON DELETE CASCADE,
    on_chain_request_id BIGINT NOT NULL CHECK (on_chain_request_id > 0),
    borrower_address TEXT NOT NULL CHECK (borrower_address ~ '^G[A-Z2-7]{55}$'),
    amount_units BIGINT NOT NULL CHECK (amount_units > 0),
    purpose TEXT NOT NULL CHECK (char_length(purpose) BETWEEN 1 AND 280),
    term_days INTEGER NOT NULL CHECK (term_days BETWEEN 1 AND 3650),
    status TEXT NOT NULL DEFAULT 'pending'
        CHECK (status IN ('pending', 'approved', 'rejected', 'cancelled', 'disbursed')),
    approved_by TEXT[] NOT NULL DEFAULT '{}',
    disbursement_ref TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (cooperative_id, on_chain_request_id)
);

CREATE TABLE treasury_proposals (
    id UUID PRIMARY KEY,
    cooperative_id UUID NOT NULL REFERENCES cooperatives(id) ON DELETE CASCADE,
    on_chain_proposal_id BIGINT NOT NULL CHECK (on_chain_proposal_id > 0),
    proposer_address TEXT NOT NULL CHECK (proposer_address ~ '^G[A-Z2-7]{55}$'),
    recipient_address TEXT NOT NULL CHECK (recipient_address ~ '^G[A-Z2-7]{55}$'),
    amount_units BIGINT NOT NULL CHECK (amount_units > 0),
    memo TEXT CHECK (memo IS NULL OR char_length(memo) <= 120),
    status TEXT NOT NULL DEFAULT 'pending'
        CHECK (status IN ('pending', 'executed', 'cancelled')),
    approvals TEXT[] NOT NULL DEFAULT '{}',
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (cooperative_id, on_chain_proposal_id)
);

CREATE TABLE audit_events (
    id BIGSERIAL PRIMARY KEY,
    cooperative_id UUID REFERENCES cooperatives(id) ON DELETE CASCADE,
    actor TEXT,
    action TEXT NOT NULL,
    subject TEXT,
    metadata JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX members_cooperative_id_idx ON members (cooperative_id);
CREATE INDEX financing_requests_cooperative_id_idx ON financing_requests (cooperative_id);
CREATE INDEX financing_requests_status_idx ON financing_requests (cooperative_id, status);
CREATE INDEX treasury_proposals_cooperative_id_idx ON treasury_proposals (cooperative_id);
CREATE INDEX treasury_proposals_status_idx ON treasury_proposals (cooperative_id, status);
CREATE INDEX audit_events_cooperative_id_idx ON audit_events (cooperative_id, created_at DESC);

CREATE FUNCTION set_updated_at() RETURNS TRIGGER AS $$
BEGIN
    NEW.updated_at = now();
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER cooperatives_set_updated_at
    BEFORE UPDATE ON cooperatives
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TRIGGER members_set_updated_at
    BEFORE UPDATE ON members
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TRIGGER financing_requests_set_updated_at
    BEFORE UPDATE ON financing_requests
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TRIGGER treasury_proposals_set_updated_at
    BEFORE UPDATE ON treasury_proposals
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();
