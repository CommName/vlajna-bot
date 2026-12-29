pub mod deepseek;

use async_trait::async_trait;
use secrecy::SecretString;

/// A service whose remaining credit can be looked up with an API key.
#[async_trait]
pub trait CreditsProvider {
    /// Name of the provider, as stored in `api_credentials.provider`.
    fn name(&self) -> &str;

    /// The account's balances, one per currency.
    async fn balances(&self, api_key: &SecretString) -> anyhow::Result<Vec<Balance>>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Balance {
    pub currency: String,
    /// Decimal amount exactly as the provider reports it.
    pub amount: String,
}
