mod auth;
pub use auth::create_user;
mod budget;
mod health;
mod state;
mod sync;

use axum::extract::DefaultBodyLimit;
use axum::http::{header, HeaderValue, Method};
use axum::routing::{delete, get, patch, post};
use axum::Router;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::trace::TraceLayer;

use crate::AppState;

/// The largest request body: a whole workspace or one import chunk.
const BODY_LIMIT: usize = 16 * 1024 * 1024;

pub fn router(state: AppState) -> Router {
    let api = Router::new()
        .route("/auth/signup", post(auth::signup))
        .route("/auth/login", post(auth::login))
        .route("/auth/refresh", post(auth::refresh))
        .route("/auth/logout", post(auth::logout))
        .route("/auth/me", get(auth::me))
        .route("/state", get(state::get_state).put(state::put_state))
        .route("/state/ws", get(state::ws))
        .route(
            "/accounts",
            get(budget::list_accounts).post(budget::create_account),
        )
        .route("/accounts/{id}", patch(budget::update_account))
        .route(
            "/accounts/{id}/transactions",
            delete(budget::delete_account_transactions),
        )
        .route(
            "/category-groups",
            get(budget::list_category_groups).post(budget::create_category_group),
        )
        .route(
            "/category-groups/{id}",
            patch(budget::update_category_group),
        )
        .route(
            "/envelopes",
            get(budget::list_envelopes).post(budget::create_envelope),
        )
        .route("/envelopes/{id}", patch(budget::update_envelope))
        .route(
            "/transactions",
            get(budget::list_transactions).post(budget::create_transaction),
        )
        .route("/transactions/import", post(budget::import_transactions))
        .route(
            "/transactions/existing-hashes",
            post(budget::existing_hashes),
        )
        .route(
            "/transactions/{id}",
            patch(budget::update_transaction).delete(budget::delete_transaction),
        )
        .route("/allocations", get(budget::list_allocations))
        .route("/budget/monthly-totals", get(budget::monthly_totals))
        .route("/budget/account-totals", get(budget::account_totals))
        .route(
            "/paycheck",
            get(budget::get_paycheck).put(budget::save_paycheck),
        )
        .route("/sync/ynab", get(sync::get_status).post(sync::post_sync));

    Router::new()
        .nest("/api", api)
        .route("/healthz", get(health::healthz))
        .route("/readyz", get(health::readyz))
        .layer(DefaultBodyLimit::max(BODY_LIMIT))
        .layer(cors(&state.config.cors_origins))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

fn cors(origins: &[String]) -> CorsLayer {
    let origins: Vec<HeaderValue> = origins.iter().filter_map(|o| o.parse().ok()).collect();
    CorsLayer::new()
        .allow_origin(AllowOrigin::list(origins))
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
        ])
        .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE])
}
