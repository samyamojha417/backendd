mod auth;
mod items;
mod middleware;
mod models;

use auth::{get_me, login, signup};
use axum::{
    extract::State,
    http::StatusCode,
    middleware::from_fn_with_state,
    response::Json,
    routing::{get, post, put},
    Router,
};
use items::{create_item, delete_item, list_items, update_item};
use middleware::{rate_limit_auth, RateLimiter};
use models::AppState;
use serde_json::{json, Value};
use sqlx::postgres::PgPoolOptions;
use std::{env, net::SocketAddr};
use tower_http::{cors::CorsLayer, trace::TraceLayer};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();

    tracing_subscriber::registry()
        .with(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "my_rust_backend=info,tower_http=debug".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let database_url = env::var("DATABASE_URL")
        .expect("DATABASE_URL must be set");
    let jwt_secret = env::var("JWT_SECRET")
        .unwrap_or_else(|_| "apex_arena_super_secret_jwt_key_2026".to_string());
    let port = env::var("PORT").unwrap_or_else(|_| "8080".to_string());

    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(&database_url)
        .await
        .expect("Failed to connect to PostgreSQL");

    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("Failed to run database migrations");

    tracing::info!("Connected to PostgreSQL and applied migrations.");

    let state = AppState {
        db: pool,
        jwt_secret,
    };

    let cors = CorsLayer::permissive();
    let auth_limiter = RateLimiter::new(300, 60);

    let auth_routes = Router::new()
        .route("/auth/signup", post(signup))
        .route("/auth/login", post(login))
        .route_layer(from_fn_with_state(auth_limiter, rate_limit_auth));

    let app = Router::new()
        .route("/health", get(health_check))
        .route("/auth/me", get(get_me))
        .route("/items", post(create_item).get(list_items))
        .route("/items/{id}", put(update_item).delete(delete_item))
        .merge(auth_routes)
        .with_state(state)
        .layer(TraceLayer::new_for_http())
        .layer(cors)
        .layer(axum::middleware::map_response(allow_private_network));

    let addr = format!("0.0.0.0:{}", port);
    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
    tracing::info!("Server running on http://{}", addr);

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
    .unwrap();
}

async fn allow_private_network(mut res: axum::response::Response) -> axum::response::Response {
    res.headers_mut().insert(
        axum::http::HeaderName::from_static("access-control-allow-private-network"),
        axum::http::HeaderValue::from_static("true"),
    );
    res
}

async fn health_check(State(state): State<AppState>) -> Result<Json<Value>, StatusCode> {
    sqlx::query("SELECT 1")
        .execute(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(json!({
        "status": "ok",
        "database": "connected"
    })))
}