//! A test application on a new PostGIS database.

use laravel::config::database::{ConnectionConfig, Database};
use laravel::db::{AssertSqlSafe, DatabaseManager};
use laravel::testing::prelude::*;

/// `LARAVEL_TEST_POSTGIS_URL` names a server where the tests may create databases.
pub async fn app(database: &str) -> laravel::Result<Application> {
    let url = std::env::var("LARAVEL_TEST_POSTGIS_URL").expect("LARAVEL_TEST_POSTGIS_URL names a disposable server");
    let (server, _) = url.rsplit_once('/').expect("the URL names a database");
    let connection = DatabaseManager::new(&Database::default(), "/tmp").connect(ConnectionConfig::new(url.clone()))?;
    for sql in [
        format!("drop database if exists {database} with (force)"),
        format!("create database {database}"),
    ] {
        connection.query(AssertSqlSafe(sql)).statement().await?;
    }
    connection.close().await;

    let config = ConnectionConfig::new(format!("{server}/{database}"));
    Ok(Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_config(move |settings, _| {
            settings.database.default = "postgis".into();
            settings.database.add_connection("postgis", config);
        })
        .create())
}
