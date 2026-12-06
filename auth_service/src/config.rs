pub struct Config {
    pub bind_addr: String,
    pub database_url: String,
    pub private_key_path: String,
    pub issuer: String,
    pub audience: String,
    pub token_ttl_seconds: u64,
    pub admin_emails: Vec<String>,
    pub google_client_id: String,
    pub google_client_secret: String,
    pub redirect_uri: String,
    pub google_auth_url: String,
    pub google_token_url: String,
    pub google_userinfo_url: String,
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
            bind_addr: optional("BIND_ADDR", "127.0.0.1:8081"),
            database_url: required("DATABASE_URL"),
            private_key_path: optional("PRIVATE_KEY_PATH", "private.pem"),
            issuer: optional("JWT_ISSUER", "auth-service"),
            audience: optional("JWT_AUDIENCE", "tasks-api"),
            token_ttl_seconds: optional("TOKEN_TTL_SECONDS", "300")
                .parse()
                .expect("TOKEN_TTL_SECONDS doit être un entier"),
            admin_emails: optional("ADMIN_EMAILS", "")
                .split(',')
                .map(|email| email.trim().to_lowercase())
                .filter(|email| !email.is_empty())
                .collect(),
            google_client_id: required("GOOGLE_CLIENT_ID"),
            google_client_secret: required("GOOGLE_CLIENT_SECRET"),
            redirect_uri: required("REDIRECT_URI"),
            google_auth_url: optional(
                "GOOGLE_AUTH_URL",
                "https://accounts.google.com/o/oauth2/v2/auth",
            ),
            google_token_url: optional("GOOGLE_TOKEN_URL", "https://oauth2.googleapis.com/token"),
            google_userinfo_url: optional(
                "GOOGLE_USERINFO_URL",
                "https://openidconnect.googleapis.com/v1/userinfo",
            ),
        }
    }
}
