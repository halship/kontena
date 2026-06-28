use askama::Template;
use axum::{
    extract::State,
    response::{Html, IntoResponse},
};
use sqlx::SqlitePool;

#[derive(Template)]
#[template(path = "home.html")]
struct HomeTemplate {
    active_page: &'static str,
    storage_count: i64,
    item_count: i64,
    category_count: i64,
    total_quantity: i64,
}

pub async fn index(State(pool): State<SqlitePool>) -> impl IntoResponse {
    let storage_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM storages")
        .fetch_one(&pool)
        .await
        .unwrap_or(0);

    let item_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM items")
        .fetch_one(&pool)
        .await
        .unwrap_or(0);

    let category_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM categories")
        .fetch_one(&pool)
        .await
        .unwrap_or(0);

    let total_quantity: i64 =
        sqlx::query_scalar("SELECT COALESCE(SUM(quantity), 0) FROM storage_items")
            .fetch_one(&pool)
            .await
            .unwrap_or(0);

    let html = HomeTemplate {
        active_page: "home",
        storage_count,
        item_count,
        category_count,
        total_quantity,
    }
    .render()
    .unwrap();

    Html(html)
}
