use askama::Template;
use axum::{
    extract::{Form, Path, State},
    response::{Html, IntoResponse, Redirect},
};
use std::collections::HashMap;
use sqlx::{Row, SqlitePool};

struct ItemRow {
    id: i64,
    name: String,
    category_name: Option<String>,
    created_at: String,
    storage_count: i64,
    total_quantity: i64,
}

struct ItemStorageRow {
    storage_id: i64,
    storage_label: String,
    quantity: i64,
}

struct CategoryOption {
    id: i64,
    name: String,
}

struct StorageOption {
    id: i64,
    label: String,
}

struct StorageWithQty {
    id: i64,
    label: String,
    current_qty: i64,
}

#[derive(Template)]
#[template(path = "items/index.html")]
struct IndexTemplate {
    active_page: &'static str,
    items: Vec<ItemRow>,
    categories: Vec<CategoryOption>,
    storages: Vec<StorageOption>,
}

#[derive(Template)]
#[template(path = "items/show.html")]
struct ShowTemplate {
    active_page: &'static str,
    item_id: i64,
    item_name: String,
    item_detail: Option<String>,
    category_name: Option<String>,
    created_at: String,
    storages: Vec<ItemStorageRow>,
}

#[derive(Template)]
#[template(path = "items/edit.html")]
struct EditTemplate {
    active_page: &'static str,
    item_id: i64,
    item_name: String,
    item_detail: Option<String>,
    current_category_id: i64,
    categories: Vec<CategoryOption>,
    storages: Vec<StorageWithQty>,
}

pub async fn index(State(pool): State<SqlitePool>) -> impl IntoResponse {
    let (items, categories, storages) =
        tokio::join!(fetch_items(&pool), fetch_categories(&pool), fetch_storage_options(&pool));
    Html(IndexTemplate { active_page: "items", items, categories, storages }.render().unwrap())
}

pub async fn create(
    State(pool): State<SqlitePool>,
    Form(form): Form<HashMap<String, String>>,
) -> impl IntoResponse {
    let name = form.get("name").map(|s| s.trim().to_string()).unwrap_or_default();
    let detail = form.get("detail").and_then(|s| non_empty(s.trim()));
    let category_id: Option<i64> = form.get("category_id").and_then(|s| s.parse().ok());

    if name.is_empty() {
        return Redirect::to("/items").into_response();
    }

    let result = sqlx::query("INSERT INTO items (name, detail, category_id) VALUES (?, ?, ?)")
        .bind(&name)
        .bind(detail)
        .bind(category_id)
        .execute(&pool)
        .await
        .unwrap();

    let item_id = result.last_insert_rowid();
    insert_storage_items(&pool, item_id, &form).await;

    Redirect::to("/items").into_response()
}

pub async fn show(
    State(pool): State<SqlitePool>,
    Path(id): Path<i64>,
) -> impl IntoResponse {
    let row = sqlx::query(
        "SELECT i.id, i.name, i.detail, i.created_at, c.name as category_name
         FROM items i
         LEFT JOIN categories c ON c.id = i.category_id
         WHERE i.id = ?",
    )
    .bind(id)
    .fetch_optional(&pool)
    .await
    .unwrap();

    let Some(row) = row else {
        return Redirect::to("/items").into_response();
    };

    let storage_rows = sqlx::query(
        "SELECT s.id as storage_id, s.label as storage_label, si.quantity
         FROM storage_items si
         JOIN storages s ON s.id = si.storage_id
         WHERE si.item_id = ?
         ORDER BY s.label",
    )
    .bind(id)
    .fetch_all(&pool)
    .await
    .unwrap_or_default();

    let storages = storage_rows
        .iter()
        .map(|r| ItemStorageRow {
            storage_id: r.get("storage_id"),
            storage_label: r.get("storage_label"),
            quantity: r.get("quantity"),
        })
        .collect();

    Html(
        ShowTemplate {
            active_page: "items",
            item_id: row.get("id"),
            item_name: row.get("name"),
            item_detail: row.get("detail"),
            category_name: row.get("category_name"),
            created_at: row.get::<String, _>("created_at").chars().take(16).collect(),
            storages,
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
    let row = sqlx::query("SELECT id, name, detail, category_id FROM items WHERE id = ?")
        .bind(id)
        .fetch_optional(&pool)
        .await
        .unwrap();

    let Some(row) = row else {
        return Redirect::to("/items").into_response();
    };

    let (categories, storages) =
        tokio::join!(fetch_categories(&pool), fetch_storages_with_qty(&pool, id));

    let current_category_id: i64 = row.get::<Option<i64>, _>("category_id").unwrap_or(0);

    Html(
        EditTemplate {
            active_page: "items",
            item_id: row.get("id"),
            item_name: row.get("name"),
            item_detail: row.get("detail"),
            current_category_id,
            categories,
            storages,
        }
        .render()
        .unwrap(),
    )
    .into_response()
}

pub async fn update(
    State(pool): State<SqlitePool>,
    Path(id): Path<i64>,
    Form(form): Form<HashMap<String, String>>,
) -> impl IntoResponse {
    let name = form.get("name").map(|s| s.trim().to_string()).unwrap_or_default();
    let detail = form.get("detail").and_then(|s| non_empty(s.trim()));
    let category_id: Option<i64> = form.get("category_id").and_then(|s| s.parse().ok());

    if name.is_empty() {
        return Redirect::to("/items").into_response();
    }

    sqlx::query(
        "UPDATE items SET name = ?, detail = ?, category_id = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?",
    )
    .bind(&name)
    .bind(detail)
    .bind(category_id)
    .bind(id)
    .execute(&pool)
    .await
    .ok();

    sqlx::query("DELETE FROM storage_items WHERE item_id = ?")
        .bind(id)
        .execute(&pool)
        .await
        .ok();

    insert_storage_items(&pool, id, &form).await;

    Redirect::to("/items").into_response()
}

pub async fn delete(
    State(pool): State<SqlitePool>,
    Path(id): Path<i64>,
) -> impl IntoResponse {
    sqlx::query("DELETE FROM items WHERE id = ?")
        .bind(id)
        .execute(&pool)
        .await
        .ok();
    Redirect::to("/items")
}

async fn insert_storage_items(pool: &SqlitePool, item_id: i64, form: &HashMap<String, String>) {
    for (key, value) in form {
        let Some(id_str) = key.strip_prefix("qty_") else { continue };
        let (Ok(storage_id), Ok(qty)) = (id_str.parse::<i64>(), value.parse::<i64>()) else {
            continue
        };
        if qty > 0 {
            sqlx::query(
                "INSERT INTO storage_items (storage_id, item_id, quantity) VALUES (?, ?, ?)",
            )
            .bind(storage_id)
            .bind(item_id)
            .bind(qty)
            .execute(pool)
            .await
            .ok();
        }
    }
}

async fn fetch_items(pool: &SqlitePool) -> Vec<ItemRow> {
    let rows = sqlx::query(
        "SELECT i.id, i.name, i.created_at, c.name as category_name,
                COUNT(si.id) as storage_count,
                COALESCE(SUM(si.quantity), 0) as total_quantity
         FROM items i
         LEFT JOIN categories c ON c.id = i.category_id
         LEFT JOIN storage_items si ON si.item_id = i.id
         GROUP BY i.id
         ORDER BY i.name",
    )
    .fetch_all(pool)
    .await
    .unwrap_or_default();

    rows.iter()
        .map(|r| ItemRow {
            id: r.get("id"),
            name: r.get("name"),
            category_name: r.get("category_name"),
            created_at: r.get::<String, _>("created_at").chars().take(16).collect(),
            storage_count: r.get("storage_count"),
            total_quantity: r.get("total_quantity"),
        })
        .collect()
}

async fn fetch_categories(pool: &SqlitePool) -> Vec<CategoryOption> {
    let rows = sqlx::query("SELECT id, name FROM categories ORDER BY name")
        .fetch_all(pool)
        .await
        .unwrap_or_default();

    rows.iter()
        .map(|r| CategoryOption { id: r.get("id"), name: r.get("name") })
        .collect()
}

async fn fetch_storage_options(pool: &SqlitePool) -> Vec<StorageOption> {
    let rows = sqlx::query("SELECT id, label FROM storages ORDER BY label")
        .fetch_all(pool)
        .await
        .unwrap_or_default();

    rows.iter()
        .map(|r| StorageOption { id: r.get("id"), label: r.get("label") })
        .collect()
}

async fn fetch_storages_with_qty(pool: &SqlitePool, item_id: i64) -> Vec<StorageWithQty> {
    let rows = sqlx::query(
        "SELECT s.id, s.label, COALESCE(si.quantity, 0) as current_qty
         FROM storages s
         LEFT JOIN storage_items si ON si.storage_id = s.id AND si.item_id = ?
         ORDER BY s.label",
    )
    .bind(item_id)
    .fetch_all(pool)
    .await
    .unwrap_or_default();

    rows.iter()
        .map(|r| StorageWithQty {
            id: r.get("id"),
            label: r.get("label"),
            current_qty: r.get("current_qty"),
        })
        .collect()
}

fn non_empty(s: &str) -> Option<String> {
    if s.is_empty() { None } else { Some(s.to_string()) }
}
