pub mod cooperatives;
pub mod financing;
pub mod health;
pub mod members;
pub mod treasury;

use axum::routing::{get, patch};
use axum::Router;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

use crate::error::ApiError;
use crate::state::AppState;

pub fn api_routes() -> Router<AppState> {
    Router::new()
        .route(
            "/cooperatives",
            get(cooperatives::list).post(cooperatives::create),
        )
        .route(
            "/cooperatives/{cooperative_id}",
            get(cooperatives::get).patch(cooperatives::update),
        )
        .route(
            "/cooperatives/{cooperative_id}/members",
            get(members::list).post(members::create),
        )
        .route(
            "/cooperatives/{cooperative_id}/members/{member_id}",
            patch(members::update),
        )
        .route(
            "/cooperatives/{cooperative_id}/financing-requests",
            get(financing::list).post(financing::create),
        )
        .route(
            "/cooperatives/{cooperative_id}/financing-requests/{request_id}",
            patch(financing::update),
        )
        .route(
            "/cooperatives/{cooperative_id}/treasury-proposals",
            get(treasury::list).post(treasury::create),
        )
        .route(
            "/cooperatives/{cooperative_id}/treasury-proposals/{proposal_id}",
            patch(treasury::update),
        )
}

#[derive(Debug, Deserialize)]
pub struct Pagination {
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

impl Pagination {
    pub fn bounds(&self) -> (i64, i64) {
        let limit = self.limit.unwrap_or(50).clamp(1, 200);
        let offset = self.offset.unwrap_or(0).max(0);
        (limit, offset)
    }
}

#[derive(Debug, Serialize)]
pub struct Paginated<T> {
    pub items: Vec<T>,
    pub limit: i64,
    pub offset: i64,
}

impl<T> Paginated<T> {
    pub fn new(items: Vec<T>, limit: i64, offset: i64) -> Self {
        Self {
            items,
            limit,
            offset,
        }
    }
}

pub async fn ensure_cooperative(pool: &PgPool, cooperative_id: Uuid) -> Result<(), ApiError> {
    let exists: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM cooperatives WHERE id = $1)")
            .bind(cooperative_id)
            .fetch_one(pool)
            .await?;

    if exists {
        Ok(())
    } else {
        Err(ApiError::NotFound("cooperative"))
    }
}
