use serenity::all::{CreateMessage, UserId};
use serenity::async_trait;
use serenity::prelude::*;

use super::reactions::random_acknowledgement;
use crate::app::App;
use crate::models::{context, message::Message};

/// Discord rejects messages longer than this many characters.
const DISCORD_MESSAGE_LIMIT: usize = 2000;

/// Passes Discord events to the app and sends its replies back.
pub struct DiscordHandler {
    pub app: App,
    pub owner: UserId,
}

/// Splits `text` into pieces Discord will accept, preferring to break at newlines.
fn split_for_discord(text: &str) -> Vec<String> {
    let mut pieces = Vec::new();
    let mut current = String::new();
    let mut current_len = 0;

    for line in text.split_inclusive('\n') {
        for ch in line.chars() {
            if current_len == DISCORD_MESSAGE_LIMIT {
                pieces.push(std::mem::take(&mut current));
                current_len = 0;
            }
            current.push(ch);
            current_len += 1;
        }
        // Past half the limit, end the piece at this line break rather than
        // risk cutting the next line in the middle.
        if current_len > DISCORD_MESSAGE_LIMIT / 2 {
            pieces.push(std::mem::take(&mut current));
            current_len = 0;
        }
    }
    pieces.push(current);
    pieces.retain(|piece| !piece.trim().is_empty());
    pieces
}

#[async_trait]
impl EventHandler for DiscordHandler {
    async fn message(&self, ctx: Context, msg: serenity::model::channel::Message) {
        // Only answer direct messages; ignore bots and anything sent in a server.
        if msg.author.bot || msg.guild_id.is_some() {
            return;
        }

        // Acknowledge the message before doing any work on it.
        if let Err(why) = msg.react(&ctx.http, random_acknowledgement()).await {
            tracing::warn!(error = ?why, "failed to react to message");
        }

        let discord_id = msg.author.id.get();
        let user_id = match self.app.get_or_create_user(discord_id).await {
            Ok(user_id) => user_id,
            Err(why) => {
                tracing::error!(error = ?why, "failed to load user");
                return;
            }
        };

        // The agent can take a while; show the bot as typing until it is done.
        // Discord clears the indicator after about 10 seconds, so it is resent
        // in the background until `typing` is stopped or dropped.
        let typing = msg.channel_id.start_typing(&ctx.http);

        let app_ctx = context::Context {
            user_id,
            discord_id,
        };
        let result = self
            .app
            .handle_message(&app_ctx, &Message::from(&msg))
            .await;
        // Stop before replying, so the indicator doesn't reappear after the reply.
        typing.stop();

        match result {
            Ok(Some(response)) => {
                for piece in split_for_discord(&response.content) {
                    if let Err(why) = msg.channel_id.say(&ctx.http, piece).await {
                        tracing::error!(error = ?why, "failed to send message");
                        break;
                    }
                }
            }
            Ok(None) => {}
            Err(why) => tracing::error!(error = ?why, "failed to handle message"),
        }
    }

    async fn ready(&self, ctx: Context, ready: serenity::model::gateway::Ready) {
        tracing::info!(bot = %ready.user.name, "connected to Discord");
        let builder = CreateMessage::new().content(format!("{} is now online!", ready.user.name));
        match self.owner.direct_message(&ctx, builder).await {
            Ok(_) => tracing::info!("sent startup DM to the bot owner"),
            Err(why) => tracing::warn!(error = ?why, "failed to DM the bot owner"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{DISCORD_MESSAGE_LIMIT, split_for_discord};

    #[test]
    fn short_text_is_one_piece() {
        assert_eq!(split_for_discord("hello"), vec!["hello"]);
    }

    #[test]
    fn empty_text_sends_nothing() {
        assert!(split_for_discord("  \n").is_empty());
    }

    #[test]
    fn long_text_is_split_within_limit_without_losing_characters() {
        let text = format!("{}\n{}", "a".repeat(1500), "ć".repeat(3000));
        let pieces = split_for_discord(&text);
        assert!(pieces.len() >= 3);
        assert!(
            pieces
                .iter()
                .all(|p| p.chars().count() <= DISCORD_MESSAGE_LIMIT)
        );
        assert_eq!(pieces.concat(), text);
    }

    #[test]
    fn prefers_breaking_at_newlines() {
        let text = format!("{}\n{}", "a".repeat(1500), "b".repeat(1000));
        let pieces = split_for_discord(&text);
        assert_eq!(
            pieces,
            vec![format!("{}\n", "a".repeat(1500)), "b".repeat(1000)]
        );
    }
}
