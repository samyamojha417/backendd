use crate::{
    auth::AuthUser,
    models::{AppState, CreateItemPayload, Item, UpdateItemPayload},
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::Json,
};
use serde_json::{json, Value};
use uuid::Uuid;

pub async fn create_item(
    user: AuthUser,
    State(state): State<AppState>,
    Json(payload): Json<CreateItemPayload>,
) -> Result<(StatusCode, Json<Item>), (StatusCode, Json<Value>)> {
    let title = payload.title.trim();
    if title.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "Title cannot be empty" })),
        ));
    }

    let content = payload.content.unwrap_or_default();
    let item_id = Uuid::new_v4();

    let item = sqlx::query_as::<_, Item>(
        "INSERT INTO items (id, user_id, title, content)
         VALUES ($1, $2, $3, $4)
         RETURNING id, user_id, title, content, created_at",
    )
    .bind(item_id)
    .bind(user.user_id)
    .bind(title)
    .bind(&content)
    .fetch_one(&state.db)
    .await
    .map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": "Failed to create item" })),
        )
    })?;

    Ok((StatusCode::CREATED, Json(item)))
}

pub async fn list_items(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<Item>>, (StatusCode, Json<Value>)> {
    let items = sqlx::query_as::<_, Item>(
        "SELECT id, user_id, title, content, created_at
         FROM items
         WHERE user_id = $1
         ORDER BY created_at DESC",
    )
    .bind(user.user_id)
    .fetch_all(&state.db)
    .await
    .map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": "Failed to fetch items" })),
        )
    })?;

    Ok(Json(items))
}

pub async fn update_item(
    user: AuthUser,
    State(state): State<AppState>,
    Path(item_id): Path<Uuid>,
    Json(payload): Json<UpdateItemPayload>,
) -> Result<Json<Item>, (StatusCode, Json<Value>)> {
    let clean_title = match payload.title {
        Some(t) => {
            let trimmed = t.trim().to_string();
            if trimmed.is_empty() {
                return Err((
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "error": "Title cannot be empty" })),
                ));
            }
            Some(trimmed)
        }
        None => None,
    };

    let item = sqlx::query_as::<_, Item>(
        "UPDATE items
         SET title = COALESCE($1, title),
             content = COALESCE($2, content)
         WHERE id = $3 AND user_id = $4
         RETURNING id, user_id, title, content, created_at",
    )
    .bind(clean_title)
    .bind(payload.content)
    .bind(item_id)
    .bind(user.user_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": "Failed to update item" })),
        )
    })?
    .ok_or_else(|| {
        (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "Item not found" })),
        )
    })?;

    Ok(Json(item))
}

pub async fn delete_item(
    user: AuthUser,
    State(state): State<AppState>,
    Path(item_id): Path<Uuid>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let result = sqlx::query("DELETE FROM items WHERE id = $1 AND user_id = $2")
        .bind(item_id)
        .bind(user.user_id)
        .execute(&state.db)
        .await
        .map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": "Failed to delete item" })),
            )
        })?;

    if result.rows_affected() == 0 {
        return Err((
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "Item not found" })),
        ));
    }

    Ok(Json(json!({
        "deleted": true,
        "id": item_id
    })))
}