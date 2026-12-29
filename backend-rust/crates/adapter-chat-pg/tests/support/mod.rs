//! The database of the Postgres tests.

use sqlx::{Connection, PgConnection};
use uuid::Uuid;

/// Runs the check on its own database, or not at all without `SANDBOX_TEST_DATABASE_URL`.
pub async fn on_fresh_database<C>(check: impl FnOnce(String) -> C + 'static)
where
    C: Future<Output = ()> + 'static,
{
    let Ok(url) = std::env::var("SANDBOX_TEST_DATABASE_URL") else {
        return;
    };
    // As in Go, the supplied URL is only for administration. Each run owns its
    // database, including the migration history and the fixed Alice/Bob DM.
    let mut test_url = url::Url::parse(&url).expect("parse admin URL");
    assert!(
        !test_url.query_pairs().any(|(key, _)| key == "dbname"),
        "specify the admin database in the URL path"
    );
    let name = format!("sandbox_test_{}", Uuid::new_v4().simple());
    test_url.set_path(&name);
    let mut admin = PgConnection::connect(&url)
        .await
        .expect("connect to admin db");
    sqlx::query(&format!("CREATE DATABASE {name}"))
        .execute(&mut admin)
        .await
        .expect("create test db");

    // Join before propagating a panic so a failed assertion also runs cleanup.
    let local = tokio::task::LocalSet::new();
    let check = local.spawn_local(check(test_url.to_string()));
    let result = local.run_until(check).await;
    sqlx::query(&format!("DROP DATABASE {name} WITH (FORCE)"))
        .execute(&mut admin)
        .await
        .expect("drop test db");
    result.expect("Postgres store contract");
}
