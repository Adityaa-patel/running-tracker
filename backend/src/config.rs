use anyhow::{Context, Result};

#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    pub redis_url: String,
    pub jwt_secret: String,
    pub port: u16,
    pub cors_origin: String,
    pub s3_endpoint: String,
    pub s3_access_key: String,
    pub s3_secret_key: String,
    pub s3_bucket: String,
    pub s3_region: String,
    pub s3_public_url: String,
    pub martin_url: String,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        let jwt_secret = env("JWT_SECRET", "dev-only-change-me");
        if jwt_secret == "dev-only-change-me" {
            tracing::warn!("JWT_SECRET is using the development fallback");
        }

        Ok(Self {
            database_url: env("DATABASE_URL", "postgres://veloce:veloce@localhost:5432/veloce"),
            redis_url: env("REDIS_URL", "redis://localhost:6379"),
            jwt_secret,
            port: env("API_PORT", "8080")
                .parse()
                .context("API_PORT must be a number")?,
            cors_origin: env("CORS_ORIGIN", "http://localhost:5173"),
            s3_endpoint: env("S3_ENDPOINT", "http://localhost:9000"),
            s3_access_key: env("S3_ACCESS_KEY", "veloce"),
            s3_secret_key: env("S3_SECRET_KEY", "veloce-secret"),
            s3_bucket: env("S3_BUCKET", "veloce"),
            s3_region: env("S3_REGION", "us-east-1"),
            s3_public_url: env("S3_PUBLIC_URL", "http://localhost:9000"),
            martin_url: env("MARTIN_URL", "http://localhost:3000"),
        })
    }

    pub fn cookie_secure(&self) -> bool {
        self.cors_origin.split(',').any(|origin| origin.trim().starts_with("https://"))
    }
}

fn env(key: &str, fallback: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| fallback.to_string())
}
