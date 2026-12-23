//! Postgres connection pool, embedded SQL migrations, and readiness probe.
//!
//! Shares the `sandbox` database, `schema_migrations` table, and advisory lock
//! (`7258311001`) with `backend-go` so both backends can start concurrently without racing.

use std::time::Duration;

use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{Connection, PgPool, Row};

/// Advisory lock id shared with `backend-go` (`internal/platform/db/db.go`).
pub const MIGRATION_LOCK_ID: i64 = 7258311001;

/// Readiness ping timeout.
pub const READY_TIMEOUT: Duration = Duration::from_secs(2);

struct Migration {
    filename: &'static str,
    sql: &'static str,
}

const MIGRATIONS: &[Migration] = &[
    Migration {
        filename: "001_chat.sql",
        sql: include_str!("../migrations/001_chat.sql"),
    },
    Migration {
        filename: "002_chat_nicknames.sql",
        sql: include_str!("../migrations/002_chat_nicknames.sql"),
    },
    Migration {
        filename: "003_drop_message_display_name.sql",
        sql: include_str!("../migrations/003_drop_message_display_name.sql"),
    },
];

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("database url is empty")]
    EmptyUrl,
    #[error("postgres: {0}")]
    Sqlx(#[from] sqlx::Error),
    #[error("migrate {filename}: {source}")]
    Migration {
        filename: &'static str,
        #[source]
        source: sqlx::Error,
    },
    #[error("database readiness timed out")]
    Timeout,
}

/// Opens a Postgres pool, checks connectivity, and applies pending migrations.
pub async fn open(database_url: &str) -> Result<PgPool, DbError> {
    if database_url.trim().is_empty() {
        return Err(DbError::EmptyUrl);
    }
    let opts: PgConnectOptions = database_url.parse()?;
    let pool = PgPoolOptions::new()
        .max_connections(16)
        .acquire_timeout(Duration::from_secs(5))
        .connect_with(opts)
        .await?;

    ping(&pool).await?;
    migrate(&pool).await?;
    Ok(pool)
}

/// Verifies the pool can execute a trivial query within [`READY_TIMEOUT`].
pub async fn ping(pool: &PgPool) -> Result<(), DbError> {
    tokio::time::timeout(READY_TIMEOUT, sqlx::query("SELECT 1").execute(pool))
        .await
        .map_err(|_| DbError::Timeout)??;
    Ok(())
}

/// Applies every embedded migration once in filename order under the shared advisory lock.
pub async fn migrate(pool: &PgPool) -> Result<(), DbError> {
    let mut conn = pool.acquire().await?;

    sqlx::query("SELECT pg_advisory_lock($1)")
        .bind(MIGRATION_LOCK_ID)
        .execute(&mut *conn)
        .await?;

    let result = apply_migrations(&mut conn).await;

    // Always release the session lock on the same connection even if a migration fails.
    let _ = sqlx::query("SELECT pg_advisory_unlock($1)")
        .bind(MIGRATION_LOCK_ID)
        .execute(&mut *conn)
        .await;

    result
}

async fn apply_migrations(conn: &mut sqlx::pool::PoolConnection<sqlx::Postgres>) -> Result<(), DbError> {
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            filename text PRIMARY KEY,
            applied_at timestamptz NOT NULL DEFAULT now()
        )",
    )
    .execute(&mut **conn)
    .await?;

    for migration in MIGRATIONS {
        let row = sqlx::query(
            "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE filename = $1) AS applied",
        )
        .bind(migration.filename)
        .fetch_one(&mut **conn)
        .await?;
        let applied: bool = row.get("applied");
        if applied {
            continue;
        }

        let mut tx = conn.begin().await?;
        // Execute the whole migration script (which may contain multiple SQL statements).
        if let Err(source) = sqlx::raw_sql(migration.sql).execute(&mut *tx).await {
            let _ = tx.rollback().await;
            return Err(DbError::Migration {
                filename: migration.filename,
                source,
            });
        }
        if let Err(source) =
            sqlx::query("INSERT INTO schema_migrations (filename) VALUES ($1)")
                .bind(migration.filename)
                .execute(&mut *tx)
                .await
        {
            let _ = tx.rollback().await;
            return Err(DbError::Migration {
                filename: migration.filename,
                source,
            });
        }
        tx.commit().await?;
    }
    Ok(())
}
