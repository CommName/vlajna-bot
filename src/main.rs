use std::{env, sync::Arc, time::Duration};

use serenity::{Client, all::GatewayIntents};
use vlajna_bot::*;

#[tokio::main]
async fn main() {
    dotenv::dotenv().ok();

    let db = establish_connection()
        .await
        .expect("Failed to establish database connection");

    run_migrations(&db).await;
    let db = Arc::new(db);

    // Login with a bot token from the environment
    let token = env::var("DISCORD_TOKEN").expect("Expected a token in the environment");
    // Set gateway intents, which decides what events the bot will be notified about
    let intents = GatewayIntents::GUILD_MESSAGES
        | GatewayIntents::DIRECT_MESSAGES
        | GatewayIntents::MESSAGE_CONTENT;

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
        env::var("ZEROCLAW_TOKEN").ok(),
        zeroclaw_timeout,
    )
    .expect("Invalid ZeroClaw configuration");

    let app: App = AppBuilder {
        llm: Arc::new(llm),
        user_repository: Arc::new(Box::new(
            vlajna_bot::user_repository::PgUserRepositroy::new(Arc::clone(&db)),
        )),
        agent_repository: Arc::new(Box::new(
            vlajna_bot::agent_repository::PgAgentRepository::new(Arc::clone(&db)),
        )),
    }
    .build();

    // Create a new instance of the Client, logging in as a bot.
    let mut client = Client::builder(&token, intents)
        .event_handler(app)
        .await
        .expect("Err creating client");

    // Start listening for events by starting a single shard
    if let Err(why) = client.start().await {
        println!("Client error: {why:?}");
    }
}
