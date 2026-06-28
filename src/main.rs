use axum::{Router, routing::get};

mod db;
mod routes;

#[tokio::main]
async fn main() {
    let pool = db::create_pool().await.expect("Failed to connect to database");
    sqlx::migrate!().run(&pool).await.expect("Failed to run migrations");

    let app = Router::new()
        .route("/", get(routes::home::index))
        .route("/categories", get(routes::categories::index).post(routes::categories::create))
        .route("/categories/{id}/edit", get(routes::categories::edit).post(routes::categories::update))
        .route("/categories/{id}/delete", axum::routing::post(routes::categories::delete))
        .route("/storages", get(routes::storages::index).post(routes::storages::create))
        .route("/storages/{id}", get(routes::storages::show))
        .route("/storages/{id}/edit", get(routes::storages::edit).post(routes::storages::update))
        .route("/storages/{id}/delete", axum::routing::post(routes::storages::delete))
        .route("/storages/{id}/items", axum::routing::post(routes::storages::add_item))
        .route("/storages/{id}/items/{item_id}/quantity", axum::routing::post(routes::storages::update_item_quantity))
        .route("/storages/{id}/items/{item_id}/delete", axum::routing::post(routes::storages::remove_item))
        .route("/items", get(routes::items::index).post(routes::items::create))
        .route("/items/{id}", get(routes::items::show))
        .route("/items/{id}/edit", get(routes::items::edit).post(routes::items::update))
        .route("/items/{id}/delete", axum::routing::post(routes::items::delete))
        .with_state(pool);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    println!("Listening on http://localhost:3000");
    axum::serve(listener, app).await.unwrap();
}
