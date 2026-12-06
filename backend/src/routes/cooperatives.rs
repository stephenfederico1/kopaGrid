use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use uuid::Uuid;

use crate::error::ApiError;
use crate::models::{Cooperative, CreateCooperativeRequest, UpdateCooperativeRequest};
use crate::routes::{Paginated, Pagination};
use crate::state::AppState;

pub async fn list(
    State(state): State<AppState>,
    Query(pagination): Query<Pagination>,
) -> Result<Json<Paginated<Cooperative>>, ApiError> {
    let (limit, offset) = pagination.bounds();
    let items = sqlx::query_as::<_, Cooperative>(
        "SELECT id, name, slug, stellar_network, cooperative_symbol, \
         membership_contract_id, treasury_contract_id, financing_contract_id, \
         treasury_token_address, created_at, updated_at \
         FROM cooperatives ORDER BY created_at DESC LIMIT $1 OFFSET $2",
    )
    .bind(limit)
    .bind(offset)
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(Paginated::new(items, limit, offset)))
}

pub async fn create(
    State(state): State<AppState>,
    Json(request): Json<CreateCooperativeRequest>,
) -> Result<(StatusCode, Json<Cooperative>), ApiError> {
    request.validate().map_err(ApiError::validation)?;

    let cooperative = sqlx::query_as::<_, Cooperative>(
        "INSERT INTO cooperatives \
         (id, name, slug, stellar_network, cooperative_symbol, \
          membership_contract_id, treasury_contract_id, financing_contract_id, \
          treasury_token_address) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) \
         RETURNING id, name, slug, stellar_network, cooperative_symbol, \
         membership_contract_id, treasury_contract_id, financing_contract_id, \
         treasury_token_address, created_at, updated_at",
    )
    .bind(Uuid::new_v4())
    .bind(request.name.trim())
    .bind(request.slug.trim())
    .bind(request.stellar_network.trim())
    .bind(request.cooperative_symbol.trim())
    .bind(request.membership_contract_id.as_deref())
    .bind(request.treasury_contract_id.as_deref())
    .bind(request.financing_contract_id.as_deref())
    .bind(request.treasury_token_address.as_deref())
    .fetch_one(&state.pool)
    .await?;

    Ok((StatusCode::CREATED, Json(cooperative)))
}

pub async fn get(
    State(state): State<AppState>,
    Path(cooperative_id): Path<Uuid>,
) -> Result<Json<Cooperative>, ApiError> {
    let cooperative = sqlx::query_as::<_, Cooperative>(
        "SELECT id, name, slug, stellar_network, cooperative_symbol, \
         membership_contract_id, treasury_contract_id, financing_contract_id, \
         treasury_token_address, created_at, updated_at \
         FROM cooperatives WHERE id = $1",
    )
    .bind(cooperative_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or(ApiError::NotFound("cooperative"))?;

    Ok(Json(cooperative))
}

pub async fn update(
    State(state): State<AppState>,
    Path(cooperative_id): Path<Uuid>,
    Json(request): Json<UpdateCooperativeRequest>,
) -> Result<Json<Cooperative>, ApiError> {
    request.validate().map_err(ApiError::validation)?;

    let cooperative = sqlx::query_as::<_, Cooperative>(
        "UPDATE cooperatives SET \
         name = COALESCE($2, name), \
         stellar_network = COALESCE($3, stellar_network), \
         membership_contract_id = COALESCE($4, membership_contract_id), \
         treasury_contract_id = COALESCE($5, treasury_contract_id), \
         financing_contract_id = COALESCE($6, financing_contract_id), \
         treasury_token_address = COALESCE($7, treasury_token_address), \
         updated_at = now() \
         WHERE id = $1 \
         RETURNING id, name, slug, stellar_network, cooperative_symbol, \
         membership_contract_id, treasury_contract_id, financing_contract_id, \
         treasury_token_address, created_at, updated_at",
    )
    .bind(cooperative_id)
    .bind(request.name.as_deref().map(str::trim))
    .bind(request.stellar_network.as_deref().map(str::trim))
    .bind(request.membership_contract_id.as_deref())
    .bind(request.treasury_contract_id.as_deref())
    .bind(request.financing_contract_id.as_deref())
    .bind(request.treasury_token_address.as_deref())
    .fetch_optional(&state.pool)
    .await?
    .ok_or(ApiError::NotFound("cooperative"))?;

    Ok(Json(cooperative))
}
