use askama::Template;
use axum::{
    extract::{Form, Path, State},
    response::{Html, IntoResponse, Redirect},
};
use serde::Deserialize;
use sqlx::{Row, SqlitePool};

struct StorageRow {
    id: i64,
    label: String,
    description: Option<String>,
    created_at: String,
    item_count: i64,
    total_quantity: i64,
}

struct StorageItemRow {
    item_id: i64,
    item_name: String,
    category_name: Option<String>,
    quantity: i64,
}

struct AddableItem {
    id: i64,
    name: String,
}

#[derive(Template)]
#[template(path = "storages/index.html")]
struct IndexTemplate {
    active_page: &'static str,
    storages: Vec<StorageRow>,
}

#[derive(Template)]
#[template(path = "storages/show.html")]
struct ShowTemplate {
    active_page: &'static str,
    storage_id: i64,
    storage_label: String,
    storage_description: Option<String>,
    storage_created_at: String,
    items: Vec<StorageItemRow>,
    addable_items: Vec<AddableItem>,
}

#[derive(Template)]
#[template(path = "storages/edit.html")]
struct EditTemplate {
    active_page: &'static str,
    storage_id: i64,
    storage_label: String,
    storage_description: Option<String>,
}

#[derive(Deserialize)]
pub struct StorageForm {
    label: String,
    description: String,
}

#[derive(Deserialize)]
pub struct AddItemForm {
    item_id: i64,
    quantity: i64,
}

#[derive(Deserialize)]
pub struct QuantityForm {
    quantity: i64,
}

pub async fn index(State(pool): State<SqlitePool>) -> impl IntoResponse {
    let rows = sqlx::query(
        "SELECT s.id, s.label, s.description, s.created_at,
                COUNT(si.id) as item_count,
                COALESCE(SUM(si.quantity), 0) as total_quantity
         FROM storages s
         LEFT JOIN storage_items si ON si.storage_id = s.id
         GROUP BY s.id
         ORDER BY s.label",
    )
    .fetch_all(&pool)
    .await
    .unwrap_or_default();

    let storages = rows
        .iter()
        .map(|r| StorageRow {
            id: r.get("id"),
            label: r.get("label"),
            description: r.get("description"),
            created_at: r.get::<String, _>("created_at").chars().take(16).collect(),
            item_count: r.get("item_count"),
            total_quantity: r.get("total_quantity"),
        })
        .collect();

    Html(IndexTemplate { active_page: "storages", storages }.render().unwrap())
}

pub async fn create(
    State(pool): State<SqlitePool>,
    Form(form): Form<StorageForm>,
) -> impl IntoResponse {
    let label = form.label.trim().to_string();
    let description = non_empty(form.description.trim());
    if !label.is_empty() {
        sqlx::query("INSERT INTO storages (label, description) VALUES (?, ?)")
            .bind(label)
            .bind(description)
            .execute(&pool)
            .await
            .ok();
    }
    Redirect::to("/storages")
}

pub async fn show(
    State(pool): State<SqlitePool>,
    Path(id): Path<i64>,
) -> impl IntoResponse {
    let row = sqlx::query("SELECT id, label, description, created_at FROM storages WHERE id = ?")
        .bind(id)
        .fetch_optional(&pool)
        .await
        .unwrap();

    let Some(row) = row else {
        return Redirect::to("/storages").into_response();
    };

    let (item_rows, addable_rows) = tokio::join!(
        sqlx::query(
            "SELECT i.id as item_id, i.name as item_name, c.name as category_name, si.quantity
             FROM storage_items si
             JOIN items i ON i.id = si.item_id
             LEFT JOIN categories c ON c.id = i.category_id
             WHERE si.storage_id = ?
             ORDER BY i.name",
        )
        .bind(id)
        .fetch_all(&pool),
        sqlx::query(
            "SELECT id, name FROM items
             WHERE id NOT IN (SELECT item_id FROM storage_items WHERE storage_id = ?)
             ORDER BY name",
        )
        .bind(id)
        .fetch_all(&pool),
    );

    let items = item_rows
        .unwrap_or_default()
        .iter()
        .map(|r| StorageItemRow {
            item_id: r.get("item_id"),
            item_name: r.get("item_name"),
            category_name: r.get("category_name"),
            quantity: r.get("quantity"),
        })
        .collect();

    let addable_items = addable_rows
        .unwrap_or_default()
        .iter()
        .map(|r| AddableItem { id: r.get("id"), name: r.get("name") })
        .collect();

    Html(
        ShowTemplate {
            active_page: "storages",
            storage_id: row.get("id"),
            storage_label: row.get("label"),
            storage_description: row.get("description"),
            storage_created_at: row.get::<String, _>("created_at").chars().take(16).collect(),
            items,
            addable_items,
        }
        .render()
        .unwrap(),
    )
    .into_response()
}

pub async fn edit(
    State(pool): State<SqlitePool>,
    Path(id): Path<i64>,
) -> impl IntoResponse {
    let row = sqlx::query("SELECT id, label, description FROM storages WHERE id = ?")
        .bind(id)
        .fetch_optional(&pool)
        .await
        .unwrap();

    match row {
        None => Redirect::to("/storages").into_response(),
        Some(r) => Html(
            EditTemplate {
                active_page: "storages",
                storage_id: r.get("id"),
                storage_label: r.get("label"),
                storage_description: r.get("description"),
            }
            .render()
            .unwrap(),
        )
        .into_response(),
    }
}

pub async fn update(
    State(pool): State<SqlitePool>,
    Path(id): Path<i64>,
    Form(form): Form<StorageForm>,
) -> impl IntoResponse {
    let label = form.label.trim().to_string();
    let description = non_empty(form.description.trim());
    if !label.is_empty() {
        sqlx::query(
            "UPDATE storages SET label = ?, description = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?",
        )
        .bind(label)
        .bind(description)
        .bind(id)
        .execute(&pool)
        .await
        .ok();
    }
    Redirect::to("/storages")
}

pub async fn delete(
    State(pool): State<SqlitePool>,
    Path(id): Path<i64>,
) -> impl IntoResponse {
    sqlx::query("DELETE FROM storages WHERE id = ?")
        .bind(id)
        .execute(&pool)
        .await
        .ok();
    Redirect::to("/storages")
}

pub async fn add_item(
    State(pool): State<SqlitePool>,
    Path(storage_id): Path<i64>,
    Form(form): Form<AddItemForm>,
) -> impl IntoResponse {
    if form.quantity > 0 {
        sqlx::query(
            "INSERT INTO storage_items (storage_id, item_id, quantity) VALUES (?, ?, ?)
             ON CONFLICT(storage_id, item_id) DO UPDATE
             SET quantity = excluded.quantity, updated_at = CURRENT_TIMESTAMP",
        )
        .bind(storage_id)
        .bind(form.item_id)
        .bind(form.quantity)
        .execute(&pool)
        .await
        .ok();
    }
    Redirect::to(&format!("/storages/{}", storage_id))
}

pub async fn update_item_quantity(
    State(pool): State<SqlitePool>,
    Path((storage_id, item_id)): Path<(i64, i64)>,
    Form(form): Form<QuantityForm>,
) -> impl IntoResponse {
    if form.quantity > 0 {
        sqlx::query(
            "UPDATE storage_items SET quantity = ?, updated_at = CURRENT_TIMESTAMP
             WHERE storage_id = ? AND item_id = ?",
        )
        .bind(form.quantity)
        .bind(storage_id)
        .bind(item_id)
        .execute(&pool)
        .await
        .ok();
    }
    Redirect::to(&format!("/storages/{}", storage_id))
}

pub async fn remove_item(
    State(pool): State<SqlitePool>,
    Path((storage_id, item_id)): Path<(i64, i64)>,
) -> impl IntoResponse {
    sqlx::query("DELETE FROM storage_items WHERE storage_id = ? AND item_id = ?")
        .bind(storage_id)
        .bind(item_id)
        .execute(&pool)
        .await
        .ok();
    Redirect::to(&format!("/storages/{}", storage_id))
}

fn non_empty(s: &str) -> Option<String> {
    if s.is_empty() { None } else { Some(s.to_string()) }
}
