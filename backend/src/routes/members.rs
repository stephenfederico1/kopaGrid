use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use uuid::Uuid;

use crate::error::ApiError;
use crate::models::{CreateMemberRequest, Member, UpdateMemberRequest};
use crate::routes::{ensure_cooperative, Paginated, Pagination};
use crate::state::AppState;

const MEMBER_COLUMNS: &str = "id, cooperative_id, stellar_address, display_name, \
    role, status, created_at, updated_at";

pub async fn list(
    State(state): State<AppState>,
    Path(cooperative_id): Path<Uuid>,
    Query(pagination): Query<Pagination>,
) -> Result<Json<Paginated<Member>>, ApiError> {
    ensure_cooperative(&state.pool, cooperative_id).await?;
    let (limit, offset) = pagination.bounds();

    let items = sqlx::query_as::<_, Member>(&format!(
        "SELECT {MEMBER_COLUMNS} FROM members \
         WHERE cooperative_id = $1 ORDER BY created_at ASC LIMIT $2 OFFSET $3"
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
    Json(request): Json<CreateMemberRequest>,
) -> Result<(StatusCode, Json<Member>), ApiError> {
    ensure_cooperative(&state.pool, cooperative_id).await?;
    request.validate().map_err(ApiError::validation)?;

    let member = sqlx::query_as::<_, Member>(&format!(
        "INSERT INTO members \
         (id, cooperative_id, stellar_address, display_name, role, status) \
         VALUES ($1, $2, $3, $4, $5, $6) RETURNING {MEMBER_COLUMNS}"
    ))
    .bind(Uuid::new_v4())
    .bind(cooperative_id)
    .bind(request.stellar_address.trim())
    .bind(request.display_name.trim())
    .bind(request.role.trim())
    .bind(request.status.trim())
    .fetch_one(&state.pool)
    .await?;

    Ok((StatusCode::CREATED, Json(member)))
}

pub async fn update(
    State(state): State<AppState>,
    Path((cooperative_id, member_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<UpdateMemberRequest>,
) -> Result<Json<Member>, ApiError> {
    request.validate().map_err(ApiError::validation)?;

    let member = sqlx::query_as::<_, Member>(&format!(
        "UPDATE members SET \
         display_name = COALESCE($3, display_name), \
         role = COALESCE($4, role), \
         status = COALESCE($5, status), \
         updated_at = now() \
         WHERE id = $1 AND cooperative_id = $2 RETURNING {MEMBER_COLUMNS}"
    ))
    .bind(member_id)
    .bind(cooperative_id)
    .bind(request.display_name.as_deref().map(str::trim))
    .bind(request.role.as_deref().map(str::trim))
    .bind(request.status.as_deref().map(str::trim))
    .fetch_optional(&state.pool)
    .await?
    .ok_or(ApiError::NotFound("member"))?;

    Ok(Json(member))
}
