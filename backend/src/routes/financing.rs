use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use uuid::Uuid;

use crate::error::ApiError;
use crate::models::{
    CreateFinancingRequestRequest, FinancingRequest, UpdateFinancingRequestRequest,
};
use crate::routes::{ensure_cooperative, Paginated, Pagination};
use crate::state::AppState;

const COLUMNS: &str = "id, cooperative_id, on_chain_request_id, borrower_address, \
    amount_units, purpose, term_days, status, approved_by, disbursement_ref, \
    created_at, updated_at";

pub async fn list(
    State(state): State<AppState>,
    Path(cooperative_id): Path<Uuid>,
    Query(pagination): Query<Pagination>,
) -> Result<Json<Paginated<FinancingRequest>>, ApiError> {
    ensure_cooperative(&state.pool, cooperative_id).await?;
    let (limit, offset) = pagination.bounds();

    let items = sqlx::query_as::<_, FinancingRequest>(&format!(
        "SELECT {COLUMNS} FROM financing_requests \
         WHERE cooperative_id = $1 ORDER BY on_chain_request_id ASC \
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
    Json(request): Json<CreateFinancingRequestRequest>,
) -> Result<(StatusCode, Json<FinancingRequest>), ApiError> {
    ensure_cooperative(&state.pool, cooperative_id).await?;
    request.validate().map_err(ApiError::validation)?;

    let record = sqlx::query_as::<_, FinancingRequest>(&format!(
        "INSERT INTO financing_requests \
         (id, cooperative_id, on_chain_request_id, borrower_address, amount_units, \
          purpose, term_days, status, approved_by, disbursement_ref) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) RETURNING {COLUMNS}"
    ))
    .bind(Uuid::new_v4())
    .bind(cooperative_id)
    .bind(request.on_chain_request_id)
    .bind(request.borrower_address.trim())
    .bind(request.amount_units)
    .bind(request.purpose.trim())
    .bind(request.term_days)
    .bind(request.status.trim())
    .bind(&request.approved_by)
    .bind(request.disbursement_ref.as_deref())
    .fetch_one(&state.pool)
    .await?;

    Ok((StatusCode::CREATED, Json(record)))
}

pub async fn update(
    State(state): State<AppState>,
    Path((cooperative_id, request_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<UpdateFinancingRequestRequest>,
) -> Result<Json<FinancingRequest>, ApiError> {
    request.validate().map_err(ApiError::validation)?;

    let record = sqlx::query_as::<_, FinancingRequest>(&format!(
        "UPDATE financing_requests SET \
         status = COALESCE($3, status), \
         approved_by = COALESCE($4, approved_by), \
         disbursement_ref = COALESCE($5, disbursement_ref), \
         updated_at = now() \
         WHERE id = $1 AND cooperative_id = $2 RETURNING {COLUMNS}"
    ))
    .bind(request_id)
    .bind(cooperative_id)
    .bind(request.status.as_deref().map(str::trim))
    .bind(request.approved_by)
    .bind(request.disbursement_ref.as_deref())
    .fetch_optional(&state.pool)
    .await?
    .ok_or(ApiError::NotFound("financing request"))?;

    Ok(Json(record))
}
