mod handler;
mod message;
mod reactions;
mod user_directory;

use secrecy::{ExposeSecret, SecretString};
use serenity::Client;
use serenity::all::{GatewayIntents, UserId};

pub use user_directory::DiscordUserDirectory;

use crate::app::App;
use handler::DiscordHandler;

/// Discord id of the bot owner, who may run owner-only commands.
pub const OWNER_DISCORD_ID: u64 = 153931496770633728;

/// Connects the app to Discord.
pub struct DiscordChannel {
    token: SecretString,
}

impl DiscordChannel {
    pub fn new(token: SecretString) -> Self {
        DiscordChannel { token }
    }

    /// Reads and writes Discord mentions.
    pub fn user_directory(&self) -> DiscordUserDirectory {
        DiscordUserDirectory
    }

    /// Listens for Discord events and answers them with `app` until the
    /// connection ends.
    pub async fn run(self, app: App) -> anyhow::Result<()> {
        // Gateway intents decide which events the bot is notified about.
        // The bot only talks in direct messages, whose content Discord always
        // sends, so it needs no server-message or message-content intents.
        let intents = GatewayIntents::DIRECT_MESSAGES;

        let handler = DiscordHandler {
            app,
            owner: UserId::new(OWNER_DISCORD_ID),
        };
        let mut client = Client::builder(self.token.expose_secret(), intents)
            .event_handler(handler)
            .await?;

        // A single shard is enough for this bot.
        client.start().await?;
        Ok(())
    }
}
