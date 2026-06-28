use askama::Template;
use axum::{
    extract::{Form, Path, State},
    response::{Html, IntoResponse, Redirect},
};
use serde::Deserialize;
use sqlx::{Row, SqlitePool};

struct CategoryRow {
    id: i64,
    name: String,
    created_at: String,
    item_count: i64,
}

#[derive(Template)]
#[template(path = "categories/index.html")]
struct IndexTemplate {
    active_page: &'static str,
    categories: Vec<CategoryRow>,
}

#[derive(Template)]
#[template(path = "categories/edit.html")]
struct EditTemplate {
    active_page: &'static str,
    category_id: i64,
    category_name: String,
}

#[derive(Deserialize)]
pub struct CategoryForm {
    name: String,
}

pub async fn index(State(pool): State<SqlitePool>) -> impl IntoResponse {
    let rows = sqlx::query(
        "SELECT c.id, c.name, c.created_at, COUNT(i.id) as item_count
         FROM categories c
         LEFT JOIN items i ON i.category_id = c.id
         GROUP BY c.id
         ORDER BY c.name",
    )
    .fetch_all(&pool)
    .await
    .unwrap_or_default();

    let categories = rows
        .iter()
        .map(|r| CategoryRow {
            id: r.get("id"),
            name: r.get("name"),
            created_at: r.get::<String, _>("created_at").chars().take(16).collect(),
            item_count: r.get("item_count"),
        })
        .collect();

    Html(IndexTemplate { active_page: "categories", categories }.render().unwrap())
}

pub async fn create(
    State(pool): State<SqlitePool>,
    Form(form): Form<CategoryForm>,
) -> impl IntoResponse {
    let name = form.name.trim().to_string();
    if !name.is_empty() {
        sqlx::query("INSERT INTO categories (name) VALUES (?)")
            .bind(name)
            .execute(&pool)
            .await
            .ok();
    }
    Redirect::to("/categories")
}

pub async fn edit(
    State(pool): State<SqlitePool>,
    Path(id): Path<i64>,
) -> impl IntoResponse {
    let row = sqlx::query("SELECT id, name FROM categories WHERE id = ?")
        .bind(id)
        .fetch_optional(&pool)
        .await
        .unwrap();

    match row {
        None => Redirect::to("/categories").into_response(),
        Some(r) => Html(
            EditTemplate {
                active_page: "categories",
                category_id: r.get("id"),
                category_name: r.get("name"),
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
    Form(form): Form<CategoryForm>,
) -> impl IntoResponse {
    let name = form.name.trim().to_string();
    if !name.is_empty() {
        sqlx::query("UPDATE categories SET name = ? WHERE id = ?")
            .bind(name)
            .bind(id)
            .execute(&pool)
            .await
            .ok();
    }
    Redirect::to("/categories")
}

pub async fn delete(
    State(pool): State<SqlitePool>,
    Path(id): Path<i64>,
) -> impl IntoResponse {
    sqlx::query("DELETE FROM categories WHERE id = ?")
        .bind(id)
        .execute(&pool)
        .await
        .ok();
    Redirect::to("/categories")
}
