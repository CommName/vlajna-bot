use std::sync::Arc;

use async_trait::async_trait;
use secrecy::SecretString;

#[async_trait]
pub trait CredentialsRepository {
    /// The API key stored for `provider`, if there is one.
    async fn get_api_key(&self, provider: &str) -> anyhow::Result<Option<SecretString>>;
}

pub struct PgCredentialsRepository {
    pool: Arc<sqlx::Pool<sqlx::Postgres>>,
}

impl PgCredentialsRepository {
    pub fn new(pool: Arc<sqlx::Pool<sqlx::Postgres>>) -> Self {
        PgCredentialsRepository { pool }
    }
}

#[async_trait]
impl CredentialsRepository for PgCredentialsRepository {
    async fn get_api_key(&self, provider: &str) -> anyhow::Result<Option<SecretString>> {
        let api_key = sqlx::query_scalar!(
            "SELECT api_key FROM api_credentials WHERE provider = $1",
            provider
        )
        .fetch_optional(&*self.pool)
        .await?;
        Ok(api_key.map(SecretString::from))
    }
}
