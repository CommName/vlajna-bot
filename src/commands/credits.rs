use std::sync::Arc;

use async_trait::async_trait;

use crate::{
    commands::Command,
    credits::CreditsProvider,
    models::{context::Context, message::Message, response::Response},
    repository::credentials_repository::CredentialsRepository,
};

/// Owner-only: `!credits` lists the remaining credit at every provider.
pub struct CreditsCommand {
    pub owner_discord_id: u64,
    pub credentials_repository: Arc<dyn CredentialsRepository + Send + Sync>,
    pub providers: Vec<Box<dyn CreditsProvider + Send + Sync>>,
}

impl CreditsCommand {
    /// The provider's balances, or why they could not be read. Failures are
    /// replied rather than returned, so one provider cannot hide the others.
    async fn describe(&self, provider: &(dyn CreditsProvider + Send + Sync)) -> String {
        let name = provider.name();
        let api_key = match self.credentials_repository.get_api_key(name).await {
            Ok(Some(api_key)) => api_key,
            Ok(None) => return "no credentials stored".to_string(),
            Err(why) => {
                tracing::error!(provider = name, error = ?why, "failed to load credentials");
                return "failed to load credentials".to_string();
            }
        };

        match provider.balances(&api_key).await {
            Ok(balances) if balances.is_empty() => "no balance reported".to_string(),
            Ok(balances) => balances
                .iter()
                .map(|balance| format!("{} {}", balance.amount, balance.currency))
                .collect::<Vec<_>>()
                .join(", "),
            Err(why) => {
                tracing::error!(provider = name, error = ?why, "failed to read credits");
                format!("failed to read credits: {why}")
            }
        }
    }
}

#[async_trait]
impl Command for CreditsCommand {
    fn handler(&self) -> &str {
        "credits"
    }

    fn description(&self) -> &str {
        "Owner only. Lists the remaining credit at each provider."
    }

    async fn execute(&self, ctx: &Context, _msg: &Message) -> anyhow::Result<Response> {
        if ctx.discord_id != self.owner_discord_id {
            return Ok(Response::new("Not allowed."));
        }

        let mut lines = Vec::new();
        for provider in &self.providers {
            let credits = self.describe(provider.as_ref()).await;
            lines.push(format!("**{}**: {credits}", provider.name()));
        }
        Ok(Response::new(lines.join("\n")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::credits::Balance;
    use secrecy::SecretString;

    const OWNER: u64 = 1;

    struct FakeCredentials;

    #[async_trait]
    impl CredentialsRepository for FakeCredentials {
        async fn get_api_key(&self, provider: &str) -> anyhow::Result<Option<SecretString>> {
            Ok((provider != "nokey").then(|| "key".into()))
        }
    }

    /// Reports the given balances, or fails if there are none to report.
    struct FakeProvider(&'static str, Option<Vec<Balance>>);

    #[async_trait]
    impl CreditsProvider for FakeProvider {
        fn name(&self) -> &str {
            self.0
        }

        async fn balances(&self, _api_key: &SecretString) -> anyhow::Result<Vec<Balance>> {
            self.1.clone().ok_or_else(|| anyhow::anyhow!("boom"))
        }
    }

    fn balance(amount: &str, currency: &str) -> Balance {
        Balance {
            currency: currency.to_string(),
            amount: amount.to_string(),
        }
    }

    async fn run(discord_id: u64) -> String {
        let command = CreditsCommand {
            owner_discord_id: OWNER,
            credentials_repository: Arc::new(FakeCredentials),
            providers: vec![
                Box::new(FakeProvider("broken", None)),
                Box::new(FakeProvider("nokey", Some(vec![]))),
                Box::new(FakeProvider(
                    "works",
                    Some(vec![balance("1.50", "USD"), balance("2.00", "CNY")]),
                )),
            ],
        };
        let ctx = Context {
            user_id: uuid::Uuid::nil(),
            discord_id,
        };
        let msg = Message {
            content: "!credits".to_string(),
        };
        command.execute(&ctx, &msg).await.unwrap().content
    }

    #[tokio::test]
    async fn non_owner_is_refused() {
        assert_eq!(run(2).await, "Not allowed.");
    }

    #[tokio::test]
    async fn owner_sees_every_provider_despite_failures() {
        assert_eq!(
            run(OWNER).await,
            "**broken**: failed to read credits: boom\n\
             **nokey**: no credentials stored\n\
             **works**: 1.50 USD, 2.00 CNY"
        );
    }
}
