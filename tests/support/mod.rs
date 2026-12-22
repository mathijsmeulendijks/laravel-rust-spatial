//! A test application on a new database.

#![allow(dead_code, reason = "each test uses some of these")]

use laravel::config::database::{ConnectionConfig, Database};
use laravel::db::{AssertSqlSafe, DatabaseManager};
use laravel::testing::prelude::*;

/// The variables that name a server where the tests may create databases.
pub const POSTGIS: &str = "LARAVEL_TEST_POSTGIS_URL";
pub const MYSQL: &str = "LARAVEL_TEST_MYSQL_URL";
pub const MARIADB: &str = "LARAVEL_TEST_MARIADB_URL";

/// An application on a new PostGIS database.
pub async fn app(database: &str) -> laravel::Result<Application> {
    Ok(app_on([create(POSTGIS, database).await?]))
}

/// An application with these connections, called `0`, `1`, and so on. The first is the default.
pub fn app_on<const N: usize>(connections: [ConnectionConfig; N]) -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_config(move |settings, _| {
            settings.database.default = "0".into();
            for (name, connection) in connections.iter().enumerate() {
                settings.database.add_connection(name.to_string(), connection.clone());
            }
        })
        .create()
}

/// A connection to a new database on the server that `variable` names.
pub async fn create(variable: &str, database: &str) -> laravel::Result<ConnectionConfig> {
    let url = std::env::var(variable).unwrap_or_else(|_| panic!("{variable} names a disposable server"));
    let (server, _) = url.rsplit_once('/').expect("the URL names a database");
    let connection = DatabaseManager::new(&Database::default(), "/tmp").connect(ConnectionConfig::new(url.clone()))?;
    let force = if variable == POSTGIS { " with (force)" } else { "" };
    for sql in [
        format!("drop database if exists {database}{force}"),
        format!("create database {database}"),
    ] {
        connection.query(AssertSqlSafe(sql)).statement().await?;
    }
    connection.close().await;
    Ok(ConnectionConfig::new(format!("{server}/{database}")))
}
