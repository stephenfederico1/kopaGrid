//! KopaGrid HTTP API.
//!
//! The API is a coordination and indexing layer. Soroban contracts remain the
//! source of truth for membership, treasury approvals, and financing state;
//! PostgreSQL mirrors that state for fast reads and operational workflows.

pub mod config;
pub mod db;
pub mod error;
pub mod models;
pub mod routes;
pub mod state;
pub mod validation;

use axum::http::{header, HeaderValue};
use axum::Router;
use state::AppState;
use tower_http::cors::{AllowOrigin, Any, CorsLayer};
use tower_http::trace::TraceLayer;

pub fn build_router(state: AppState) -> Router {
    let cors = cors_layer(&state);

    Router::new()
        .route("/health", axum::routing::get(routes::health::live))
        .route("/health/ready", axum::routing::get(routes::health::ready))
        .nest("/api/v1", routes::api_routes())
        .layer(TraceLayer::new_for_http())
        .layer(cors)
        .with_state(state)
}

fn cors_layer(state: &AppState) -> CorsLayer {
    let allow_any = state
        .config
        .cors_allowed_origins
        .iter()
        .any(|origin| origin == "*");

    let layer = CorsLayer::new()
        .allow_methods(Any)
        .allow_headers(Any)
        .expose_headers([header::CONTENT_TYPE]);

    if allow_any {
        layer.allow_origin(Any)
    } else {
        let origins: Vec<HeaderValue> = state
            .config
            .cors_allowed_origins
            .iter()
            .filter_map(|origin| origin.parse::<HeaderValue>().ok())
            .collect();
        layer.allow_origin(AllowOrigin::list(origins))
    }
}
