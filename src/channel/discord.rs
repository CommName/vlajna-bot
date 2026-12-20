mod handler;
mod message;
mod user_directory;

use serenity::Client;
use serenity::all::{GatewayIntents, UserId};

pub use user_directory::DiscordUserDirectory;

use crate::app::App;
use handler::DiscordHandler;

/// Discord id of the bot owner, who may run owner-only commands.
pub const OWNER_DISCORD_ID: u64 = 153931496770633728;

/// Connects the app to Discord.
pub struct DiscordChannel {
    token: String,
}

impl DiscordChannel {
    pub fn new(token: &str) -> Self {
        DiscordChannel {
            token: token.to_string(),
        }
    }

    /// Reads and writes Discord mentions.
    pub fn user_directory(&self) -> DiscordUserDirectory {
        DiscordUserDirectory
    }

    /// Listens for Discord events and answers them with `app` until the
    /// connection ends.
    pub async fn run(self, app: App) -> anyhow::Result<()> {
        // Gateway intents decide which events the bot is notified about.
        let intents = GatewayIntents::GUILD_MESSAGES
            | GatewayIntents::DIRECT_MESSAGES
            | GatewayIntents::MESSAGE_CONTENT;

        let handler = DiscordHandler {
            app,
            owner: UserId::new(OWNER_DISCORD_ID),
        };
        let mut client = Client::builder(&self.token, intents)
            .event_handler(handler)
            .await?;

        // A single shard is enough for this bot.
        client.start().await?;
        Ok(())
    }
}
