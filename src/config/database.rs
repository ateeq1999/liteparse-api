use laravel::config::database::{ConnectionConfig, Database, PostgresOptions};
use laravel::config::{self, Env};

#[config::section]
fn database(env: &Env) -> Database {
    let driver = env.get("DB_CONNECTION").unwrap_or_else(|| "sqlite".to_string());

    let mut database = Database::from_env(env);

    match driver.as_str() {
        "postgres" | "postgresql" => {
            let host = env.get("DB_HOST").unwrap_or_else(|| "localhost".to_string());
            let port = env.get("DB_PORT").unwrap_or_else(|| "5432".to_string()).parse().unwrap_or(5432);
            let database_name = env.get("DB_DATABASE").unwrap_or_else(|| "liteparse".to_string());
            let username = env.get("DB_USERNAME").unwrap_or_else(|| "liteparse".to_string());
            let password: String = env.get("DB_PASSWORD").unwrap_or_default();
            let ssl_mode = env.get("DB_SSL_MODE").unwrap_or_else(|| "prefer".to_string()).parse().unwrap_or_default();

            let mut options = PostgresOptions::new()
                .host(host)
                .port(port)
                .username(username)
                .database(database_name)
                .ssl_mode(ssl_mode);

            if !password.is_empty() {
                options = options.password(password);
            }

            database.add_connection("default", ConnectionConfig::postgres(options));
        }
        _ => {
            // SQLite is handled by Database::from_env via DATABASE_URL
        }
    }

    database
}