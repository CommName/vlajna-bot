use std::sync::Arc;

use crate::channel::UserDirectory;
use crate::command_handler::CommandHandler;
use crate::commands::{AgentCommand, CreditsCommand, PingCommand, ResetCommand, ShellCommand};
use crate::credits::CreditsProvider;
use crate::llm::LlmProvider;
use crate::models::{context, message::Message, response::Response};
use crate::repository::agent_repository::AgentRepository;
use crate::repository::credentials_repository::CredentialsRepository;
use crate::repository::user_repository::{UserRepository, get_or_create_user};

const NO_AGENT_REPLY: &str =
    "You don't have an agent assigned yet. Ask the bot owner to set one up.";

/// Answers users' messages, whatever chat platform they came from.
pub struct App {
    command_handler: CommandHandler,
    llm: Arc<dyn LlmProvider + Send + Sync>,
    user_repository: Arc<Box<dyn UserRepository + Send + Sync>>,
    agent_repository: Arc<Box<dyn AgentRepository + Send + Sync>>,
}

pub struct AppBuilder {
    /// Discord id of the user allowed to run owner-only commands.
    pub owner_discord_id: u64,
    pub llm: Arc<dyn LlmProvider + Send + Sync>,
    pub user_repository: Arc<Box<dyn UserRepository + Send + Sync>>,
    pub agent_repository: Arc<Box<dyn AgentRepository + Send + Sync>>,
    pub user_directory: Arc<dyn UserDirectory + Send + Sync>,
    pub credentials_repository: Arc<dyn CredentialsRepository + Send + Sync>,
    /// Providers listed by `!credits`.
    pub credits_providers: Vec<Box<dyn CreditsProvider + Send + Sync>>,
}

impl AppBuilder {
    pub fn build(self) -> App {
        let command_handler = CommandHandler::builder()
            .command(Box::new(PingCommand::default()))
            .command(Box::new(AgentCommand {
                owner_discord_id: self.owner_discord_id,
                user_repository: Arc::clone(&self.user_repository),
                agent_repository: Arc::clone(&self.agent_repository),
                user_directory: self.user_directory,
            }))
            .command(Box::new(ShellCommand::new(self.owner_discord_id)))
            .command(Box::new(CreditsCommand {
                owner_discord_id: self.owner_discord_id,
                credentials_repository: self.credentials_repository,
                providers: self.credits_providers,
            }))
            .command(Box::new(ResetCommand {
                agent_repository: Arc::clone(&self.agent_repository),
            }))
            .build();

        App {
            command_handler,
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
