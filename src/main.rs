mod auth;
mod error;
mod handlers;

use std::{env, str::FromStr, sync::Arc};

use axum::{
    routing::{get, post, put},
    Router,
};
use sqlx::{
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
    SqlitePool,
};
use tower_http::cors::CorsLayer;

use handlers::*;

use chrono::Utc;

pub struct AppState {
    pub db: SqlitePool,
    pub jwt_secret: String,
    pub tz: chrono_tz::Tz,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt::init();


    let db_url = env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite://presence.db".into());
    let jwt_secret = env::var("JWT_SECRET").expect("JWT_SECRET must be set");
    let tz: chrono_tz::Tz = env::var("APP_TZ")
        .unwrap_or_else(|_| "Asia/Jakarta".into())
        .parse()
        .map_err(|_| "APP_TZ is not a valid IANA timezone")?;

    let opts = SqliteConnectOptions::from_str(&db_url)?
        .create_if_missing(true)
        .foreign_keys(true);
    let db = SqlitePoolOptions::new().max_connections(5).connect_with(opts).await?;
    sqlx::migrate!("./migrations").run(&db).await?;

    seed_admin(&db).await?;

    let state = Arc::new(AppState { db, jwt_secret, tz });
    let bg = state.clone();
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(60));
        loop {
            let now = Utc::now().with_timezone(&bg.tz);
            tick.tick().await;
                let result = sqlx::query("UPDATE attendance SET status = 'present', confirmed_at = ?1 WHERE status = 'pending' AND date < ?2")
                .bind(now.to_rfc3339())
                .bind(now.date_naive().to_string())
                .execute(&bg.db)
                .await;

                if let Err(e) = result {
                    tracing::error!("Auto-approve failed: {e}")
                }
        }
    });

    let app = Router::new()
        .route("/auth/login", post(login))
        // student
        .route("/me/today", get(my_today))
        .route("/me/attendance", get(my_history))
        .route("/schedules/:id/checkin", post(check_in))
        // shared reads
        .route("/subjects", get(list_subjects))
        .route("/admin/schedules/:id", put(update_schedule).delete(delete_schedule))
        .route("/subjects/:id/schedules", get(list_schedules))
        // admin
        .route("/admin/users", post(create_user))
        .route("/admin/subjects", post(create_subject))
        .route("/admin/subjects/:id/schedules", post(add_schedule))
        .route("/admin/subjects/:id/enroll", post(enroll))
        .route("/admin/attendance", get(roster).put(set_attendance))
        .layer(CorsLayer::permissive()) // tighten to your webapp origin before deploying
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await?;
    tracing::info!("listening on {}", listener.local_addr()?);
    axum::serve(listener, app).await?;
    Ok(())
}

/// Creates the first admin from ADMIN_EMAIL / ADMIN_PASSWORD when no users exist.
async fn seed_admin(db: &SqlitePool) -> Result<(), Box<dyn std::error::Error>> {
    let (count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM users").fetch_one(db).await?;
    if count > 0 {
        return Ok(());
    }
    if let (Ok(email), Ok(password)) = (env::var("ADMIN_EMAIL"), env::var("ADMIN_PASSWORD")) {
        let hash = auth::hash_password(&password).map_err(|_| "failed to hash admin password")?;
        sqlx::query(
            "INSERT INTO users (name, email, password_hash, role) VALUES ('Admin', ?1, ?2, 'admin')",
        )
        .bind(email.trim().to_lowercase())
        .bind(hash)
        .execute(db)
        .await?;
        tracing::info!("seeded admin account {email}");
    }
    Ok(())
}
