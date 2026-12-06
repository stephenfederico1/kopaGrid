use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use uuid::Uuid;

use crate::error::ApiError;
use crate::models::{
    CreateTreasuryProposalRequest, TreasuryProposal, UpdateTreasuryProposalRequest,
};
use crate::routes::{ensure_cooperative, Paginated, Pagination};
use crate::state::AppState;

const COLUMNS: &str = "id, cooperative_id, on_chain_proposal_id, proposer_address, \
    recipient_address, amount_units, memo, status, approvals, created_at, updated_at";

pub async fn list(
    State(state): State<AppState>,
    Path(cooperative_id): Path<Uuid>,
    Query(pagination): Query<Pagination>,
) -> Result<Json<Paginated<TreasuryProposal>>, ApiError> {
    ensure_cooperative(&state.pool, cooperative_id).await?;
    let (limit, offset) = pagination.bounds();

    let items = sqlx::query_as::<_, TreasuryProposal>(&format!(
        "SELECT {COLUMNS} FROM treasury_proposals \
         WHERE cooperative_id = $1 ORDER BY on_chain_proposal_id ASC \
         LIMIT $2 OFFSET $3"
    ))
    .bind(cooperative_id)
    .bind(limit)
    .bind(offset)
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(Paginated::new(items, limit, offset)))
}

pub async fn create(
    State(state): State<AppState>,
    Path(cooperative_id): Path<Uuid>,
    Json(request): Json<CreateTreasuryProposalRequest>,
) -> Result<(StatusCode, Json<TreasuryProposal>), ApiError> {
    ensure_cooperative(&state.pool, cooperative_id).await?;
    request.validate().map_err(ApiError::validation)?;

    let proposal = sqlx::query_as::<_, TreasuryProposal>(&format!(
        "INSERT INTO treasury_proposals \
         (id, cooperative_id, on_chain_proposal_id, proposer_address, \
          recipient_address, amount_units, memo, status, approvals) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) RETURNING {COLUMNS}"
    ))
    .bind(Uuid::new_v4())
    .bind(cooperative_id)
    .bind(request.on_chain_proposal_id)
    .bind(request.proposer_address.trim())
    .bind(request.recipient_address.trim())
    .bind(request.amount_units)
    .bind(request.memo.as_deref())
    .bind(request.status.trim())
    .bind(&request.approvals)
    .fetch_one(&state.pool)
    .await?;

    Ok((StatusCode::CREATED, Json(proposal)))
}

pub async fn update(
    State(state): State<AppState>,
    Path((cooperative_id, proposal_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<UpdateTreasuryProposalRequest>,
) -> Result<Json<TreasuryProposal>, ApiError> {
    request.validate().map_err(ApiError::validation)?;

    let proposal = sqlx::query_as::<_, TreasuryProposal>(&format!(
        "UPDATE treasury_proposals SET \
         status = COALESCE($3, status), \
         approvals = COALESCE($4, approvals), \
         updated_at = now() \
         WHERE id = $1 AND cooperative_id = $2 RETURNING {COLUMNS}"
    ))
    .bind(proposal_id)
    .bind(cooperative_id)
    .bind(request.status.as_deref().map(str::trim))
    .bind(request.approvals)
    .fetch_optional(&state.pool)
    .await?
    .ok_or(ApiError::NotFound("treasury proposal"))?;

    Ok(Json(proposal))
}
