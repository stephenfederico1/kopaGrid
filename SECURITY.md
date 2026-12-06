# Security policy

## Project status

KopaGrid v0.1.0 is an unaudited development foundation. It is intended for
Stellar Testnet and local development only. Do not deploy it to Mainnet or use
it to custody real funds.

## Supported versions

| Version | Supported |
| --- | --- |
| 0.1.x (Testnet) | Security fixes only |
| Mainnet | Not supported |

## Reporting a vulnerability

Please report security issues privately using GitHub's **Report a
vulnerability** feature under the repository's Security tab. Do not open a
public issue for a suspected vulnerability.

Include:

- A description of the issue and its impact.
- The affected contract, endpoint, or dependency.
- Reproduction steps or a proof of concept.
- Any suggested mitigation.

We will acknowledge the report, investigate, and coordinate disclosure. Please
allow reasonable time for a fix before publishing details.

## Security assumptions in v0.1.0

- The treasury token contract address is verified out-of-band before
  initialisation.
- The admin key is controlled by a trusted operator or multisig.
- Approver keys are held separately and are not shared.
- The backend is not exposed publicly and holds no signing keys.
- Contracts are not upgradeable; recovery from a lost admin key requires a new
  deployment.

## Out of scope

- Testnet-only losses or disruptions.
- Denial of service against a local development database.
- Issues that require a compromised operator key.
- Token contracts other than the configured allowlisted contract.

## Dependency and release policy

- `soroban-sdk` is pinned to 29.0.1 until 30.x has completed a security audit.
- Rust is pinned to 1.93.0 because Stellar CLI 30.0.1 rejects Rust 1.91.0 for
  contract builds.
- Dependencies are reviewed before real-value deployment.
- No real-value deployment will happen without an external security review.
