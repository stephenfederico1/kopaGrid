//! API integration tests.
//!
//! These tests require a reachable PostgreSQL instance and use `sqlx::test`
//! to create an isolated database per test.

use std::sync::Arc;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::response::Response;
use http_body_util::BodyExt;
use kopagrid_api::build_router;
use kopagrid_api::config::Config;
use kopagrid_api::state::AppState;
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;

fn test_state(pool: PgPool) -> AppState {
    AppState {
        pool,
        config: Arc::new(Config {
            database_url: String::new(),
            host: "127.0.0.1".into(),
            port: 0,
            database_max_connections: 5,
            run_migrations: false,
            cors_allowed_origins: vec!["*".into()],
        }),
    }
}

fn strkey(prefix: char) -> String {
    let mut value = String::with_capacity(56);
    value.push(prefix);
    value.push_str(&"A".repeat(55));
    value
}

async fn json(response: Response) -> Value {
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

fn json_request(method: &str, uri: &str, body: &Value) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn health_and_cooperative_workflow(pool: PgPool) {
    let app = build_router(test_state(pool));

    let response = app
        .clone()
        .oneshot(Request::get("/health").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(json(response).await["status"], "ok");

    let contract = strkey('C');
    let account = strkey('G');
    let payload = json!({
        "name": "Nairobi Market Cooperative",
        "slug": "nairobi-market",
        "stellar_network": "testnet",
        "cooperative_symbol": "nairobi_market",
        "treasury_token_address": contract,
    });

    let response = app
        .clone()
        .oneshot(json_request("POST", "/api/v1/cooperatives", &payload))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);
    let cooperative = json(response).await;
    let cooperative_id = cooperative["id"].as_str().unwrap().to_string();
    assert_eq!(cooperative["slug"], "nairobi-market");

    let response = app
        .clone()
        .oneshot(
            Request::get("/api/v1/cooperatives")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let list = json(response).await;
    assert_eq!(list["items"].as_array().unwrap().len(), 1);
    assert_eq!(list["limit"], 50);

    // Duplicate slug is a conflict, not a 500.
    let response = app
        .clone()
        .oneshot(json_request("POST", "/api/v1/cooperatives", &payload))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CONFLICT);

    let member_payload = json!({
        "stellar_address": account,
        "display_name": "Amina",
        "role": "treasurer",
        "status": "active",
    });
    let response = app
        .clone()
        .oneshot(json_request(
            "POST",
            &format!("/api/v1/cooperatives/{cooperative_id}/members"),
            &member_payload,
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);
    let member = json(response).await;
    let member_id = member["id"].as_str().unwrap().to_string();
    assert_eq!(member["role"], "treasurer");

    let response = app
        .clone()
        .oneshot(json_request(
            "PATCH",
            &format!("/api/v1/cooperatives/{cooperative_id}/members/{member_id}"),
            &json!({ "role": "approver" }),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(json(response).await["role"], "approver");

    let financing_payload = json!({
        "on_chain_request_id": 1,
        "borrower_address": account,
        "amount_units": 25_000_000,
        "purpose": "Purchase certified seed stock",
        "term_days": 180,
        "status": "pending",
    });
    let response = app
        .clone()
        .oneshot(json_request(
            "POST",
            &format!("/api/v1/cooperatives/{cooperative_id}/financing-requests"),
            &financing_payload,
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);
    let financing = json(response).await;
    let request_id = financing["id"].as_str().unwrap().to_string();
    assert_eq!(financing["amount_units"], 25_000_000);

    let response = app
        .clone()
        .oneshot(json_request(
            "PATCH",
            &format!("/api/v1/cooperatives/{cooperative_id}/financing-requests/{request_id}"),
            &json!({ "status": "approved", "approved_by": [account] }),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(json(response).await["status"], "approved");

    let proposal_payload = json!({
        "on_chain_proposal_id": 1,
        "proposer_address": account,
        "recipient_address": strkey('G'),
        "amount_units": 10_000_000,
        "memo": "Seed stock grant",
        "status": "pending",
    });
    let response = app
        .oneshot(json_request(
            "POST",
            &format!("/api/v1/cooperatives/{cooperative_id}/treasury-proposals"),
            &proposal_payload,
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);
}

#[sqlx::test(migrations = "./migrations")]
async fn rejects_invalid_payloads(pool: PgPool) {
    let app = build_router(test_state(pool));

    let response = app
        .clone()
        .oneshot(json_request(
            "POST",
            "/api/v1/cooperatives",
            &json!({
                "name": "Bad",
                "slug": "Not A Slug",
                "cooperative_symbol": "bad",
            }),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);

    let response = app
        .oneshot(
            Request::get("/api/v1/cooperatives/00000000-0000-0000-0000-000000000000")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}
