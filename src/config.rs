pub struct Config {
    pub bind_addr: String,
    pub database_url: String,
    pub public_key_path: String,
    pub issuer: String,
    pub audience: String,
    pub db_max_connections: u32,
}

fn required(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("Il manque la variable {name}"))
}

fn optional(name: &str, default: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| default.into())
}

impl Config {
    pub fn from_env() -> Self {
        Config {
            bind_addr: optional("BIND_ADDR", "127.0.0.1:8080"),
            database_url: required("DATABASE_URL"),
            public_key_path: optional("PUBLIC_KEY_PATH", "public.pem"),
            issuer: optional("JWT_ISSUER", "auth-service"),
            audience: optional("JWT_AUDIENCE", "tasks-api"),
            db_max_connections: optional("DB_MAX_CONNECTIONS", "5")
                .parse()
                .expect("DB_MAX_CONNECTIONS doit être un entier"),
        }
    }
}
