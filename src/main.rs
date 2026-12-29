use std::{env, sync::Arc, time::Duration};

use secrecy::SecretString;
use tracing_subscriber::EnvFilter;
use vlajna_bot::channel::discord::{self, DiscordChannel};
use vlajna_bot::credits::deepseek::{self, DeepSeek};
use vlajna_bot::*;

#[tokio::main]
async fn main() {
    dotenv::dotenv().ok();
    init_tracing();

    let db = establish_connection()
        .await
        .expect("Failed to establish database connection");

    run_migrations(&db).await;
    let db = Arc::new(db);

    // Login with a bot token from the environment
    let token = env::var("DISCORD_TOKEN").expect("Expected a token in the environment");
    let discord = DiscordChannel::new(token.into());

    let zeroclaw_url =
        env::var("ZEROCLAW_URL").unwrap_or_else(|_| zeroclaw::DEFAULT_URL.to_string());
    let zeroclaw_timeout = env::var("ZEROCLAW_TIMEOUT_SECS")
        .ok()
        .map(|secs| {
            Duration::from_secs(
                secs.parse()
                    .expect("ZEROCLAW_TIMEOUT_SECS must be a number"),
            )
        })
        .unwrap_or(zeroclaw::DEFAULT_TIMEOUT);
    let llm = zeroclaw::ZeroClaw::new(
        &zeroclaw_url,
        env::var("ZEROCLAW_TOKEN").ok().map(SecretString::from),
        zeroclaw_timeout,
    )
    .expect("Invalid ZeroClaw configuration");

    let deepseek = DeepSeek::new(deepseek::DEFAULT_URL).expect("Failed to create DeepSeek client");

    let app: App = AppBuilder {
        owner_discord_id: discord::OWNER_DISCORD_ID,
        llm: Arc::new(llm),
        user_repository: Arc::new(Box::new(
            vlajna_bot::user_repository::PgUserRepositroy::new(Arc::clone(&db)),
        )),
        agent_repository: Arc::new(Box::new(
            vlajna_bot::agent_repository::PgAgentRepository::new(Arc::clone(&db)),
        )),
        user_directory: Arc::new(discord.user_directory()),
        credentials_repository: Arc::new(
            vlajna_bot::credentials_repository::PgCredentialsRepository::new(Arc::clone(&db)),
        ),
        credits_providers: vec![Box::new(deepseek)],
    }
    .build();

    if let Err(why) = discord.run(app).await {
        tracing::error!(error = ?why, "Discord client stopped");
    }
}

/// Logs to stdout. `RUST_LOG` sets the levels; by default this crate logs at
/// `info` and dependencies only at `warn`.
fn init_tracing() {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("warn,vlajna_bot=info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();
}
