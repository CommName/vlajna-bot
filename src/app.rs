use std::sync::Arc;

use serenity::all::{CreateMessage, UserId};
use serenity::async_trait;
use serenity::prelude::*;

use crate::command_handler::CommandHandler;
use crate::llm::LlmProvider;
use crate::models::{context, message::Message, response::Response};
use crate::repository::agent_repository::AgentRepository;
use crate::repository::user_repository::{UserRepository, get_or_create_user};

/// Discord rejects messages longer than this many characters.
const DISCORD_MESSAGE_LIMIT: usize = 2000;

const NO_AGENT_REPLY: &str =
    "You don't have an agent assigned yet. Ask the bot owner to set one up.";

pub struct App {
    command_handler: CommandHandler,
    // TODO change deserialization from u32
    app_owner: UserId,
    llm: Arc<dyn LlmProvider + Send + Sync>,
    user_repository: Arc<Box<dyn UserRepository + Send + Sync>>,
    agent_repository: Arc<Box<dyn AgentRepository + Send + Sync>>,
}

fn app_owner_id() -> UserId {
    UserId::new(153931496770633728)
}

pub struct AppBuilder {
    pub llm: Arc<dyn LlmProvider + Send + Sync>,
    pub user_repository: Arc<Box<dyn UserRepository + Send + Sync>>,
    pub agent_repository: Arc<Box<dyn AgentRepository + Send + Sync>>,
}

impl AppBuilder {
    pub fn build(self) -> App {
        let app_owner = app_owner_id();
        App {
            command_handler: CommandHandler::new(
                app_owner.get(),
                Arc::clone(&self.user_repository),
                Arc::clone(&self.agent_repository),
            ),
            app_owner,
            llm: self.llm,
            user_repository: self.user_repository,
            agent_repository: self.agent_repository,
        }
    }
}

impl App {
    /// Returns the internal user id for `discord_id`, creating the user if needed.
    pub async fn get_or_create_user(&self, discord_id: u64) -> anyhow::Result<uuid::Uuid> {
        get_or_create_user(self.user_repository.as_ref().as_ref(), discord_id).await
    }

    /// Produces the reply for `msg`, or `None` if the bot should stay silent.
    pub async fn handle_message(
        &self,
        ctx: &context::Context,
        msg: &Message,
    ) -> anyhow::Result<Option<Response>> {
        if msg.content.starts_with(self.command_handler.get_prefix()) {
            return self.command_handler.handle_command(ctx, msg).await;
        }

        let Some(session) = self.agent_repository.get_agent_session(ctx.user_id).await? else {
            return Ok(Some(Response::new(NO_AGENT_REPLY)));
        };

        let reply = self.llm.send(&session, &msg.content).await?;
        Ok(Some(Response::new(reply)))
    }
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
impl EventHandler for App {
    async fn message(&self, ctx: Context, msg: serenity::model::channel::Message) {
        if msg.author.bot {
            return;
        }

        let discord_id = msg.author.id.get();
        let user_id = match self.get_or_create_user(discord_id).await {
            Ok(user_id) => user_id,
            Err(why) => {
                println!("Error loading user: {why:?}");
                return;
            }
        };

        // The agent can take a while; show that the bot is working on it.
        if let Err(why) = msg.channel_id.broadcast_typing(&ctx.http).await {
            println!("Error sending typing indicator: {why:?}");
        }

        let app_ctx = context::Context {
            user_id,
            discord_id,
        };
        match self.handle_message(&app_ctx, &Message::from(&msg)).await {
            Ok(Some(response)) => {
                for piece in split_for_discord(&response.content) {
                    if let Err(why) = msg.channel_id.say(&ctx.http, piece).await {
                        println!("Error sending message: {why:?}");
                        break;
                    }
                }
            }
            Ok(None) => {}
            Err(why) => println!("Error handling message: {why:?}"),
        }
    }

    async fn ready(&self, ctx: Context, ready: serenity::model::gateway::Ready) {
        println!("{} is up and running!", ready.user.name);
        let builder = CreateMessage::new().content(format!("{} is now online!", ready.user.name));
        match self.app_owner.direct_message(&ctx, builder).await {
            Ok(_) => println!("Sent a DM to the bot owner."),
            Err(why) => println!("Error sending DM: {why:?}"),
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
