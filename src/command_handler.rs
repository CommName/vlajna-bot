use super::commands::{AgentCommand, Command, PingCommand, ResetCommand};
use crate::channel::UserDirectory;
use crate::models::{context::Context, message::Message, response::Response};
use crate::repository::{agent_repository::AgentRepository, user_repository::UserRepository};
use std::collections::HashMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub struct CommandHandler {
    #[serde(default = "default_command_prefix")]
    prefix: String,
    #[serde(skip)]
    commands: HashMap<String, BoxedCommand>,
}

type BoxedCommand = Box<dyn Command + Send + Sync>;

impl CommandHandler {
    pub fn new(
        owner_discord_id: u64,
        user_repository: Arc<Box<dyn UserRepository + Send + Sync>>,
        agent_repository: Arc<Box<dyn AgentRepository + Send + Sync>>,
        user_directory: Arc<dyn UserDirectory + Send + Sync>,
    ) -> Self {
        let commands: Vec<BoxedCommand> = vec![
            Box::new(PingCommand::default()),
            Box::new(AgentCommand {
                owner_discord_id,
                user_repository,
                agent_repository: Arc::clone(&agent_repository),
                user_directory,
            }),
            Box::new(ResetCommand { agent_repository }),
        ];

        CommandHandler {
            prefix: default_command_prefix(),
            commands: commands
                .into_iter()
                .map(|command| (command.handler().to_string(), command))
                .collect(),
        }
    }
}

fn default_command_prefix() -> String {
    "!".into()
}

impl CommandHandler {
    pub fn get_prefix(&self) -> &str {
        &self.prefix
    }

    /// Runs the command named in `msg`. Returns `None` if the message is not a
    /// known command.
    pub async fn handle_command(
        &self,
        ctx: &Context,
        msg: &Message,
    ) -> anyhow::Result<Option<Response>> {
        let Some(rest) = msg.content.strip_prefix(&self.prefix) else {
            return Ok(None);
        };
        let command_name = rest.split_whitespace().next().unwrap_or("");
        match self.commands.get(command_name) {
            Some(command) => command.execute(ctx, msg).await.map(Some),
            None => Ok(None),
        }
    }
}
