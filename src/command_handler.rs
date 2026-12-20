use super::commands::Command;
use crate::models::{context::Context, message::Message, response::Response};
use std::collections::HashMap;

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub struct CommandHandler {
    #[serde(default = "default_command_prefix")]
    prefix: String,
    #[serde(skip)]
    commands: HashMap<String, BoxedCommand>,
}

pub type BoxedCommand = Box<dyn Command + Send + Sync>;

impl CommandHandler {
    pub fn builder() -> CommandHandlerBuilder {
        CommandHandlerBuilder::default()
    }
}

/// Collects the commands a [`CommandHandler`] will answer to.
pub struct CommandHandlerBuilder {
    prefix: String,
    commands: HashMap<String, BoxedCommand>,
}

impl Default for CommandHandlerBuilder {
    fn default() -> Self {
        CommandHandlerBuilder {
            prefix: default_command_prefix(),
            commands: HashMap::new(),
        }
    }
}

impl CommandHandlerBuilder {
    /// Adds `command`. It replaces any command added earlier under the same name.
    pub fn command(mut self, command: BoxedCommand) -> Self {
        self.commands.insert(command.handler().to_string(), command);
        self
    }

    pub fn build(self) -> CommandHandler {
        CommandHandler {
            prefix: self.prefix,
            commands: self.commands,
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

#[cfg(test)]
mod tests {
    use super::CommandHandler;
    use crate::commands::PingCommand;
    use crate::models::{context::Context, message::Message};

    fn ctx() -> Context {
        Context {
            user_id: uuid::Uuid::nil(),
            discord_id: 1,
        }
    }

    fn msg(content: &str) -> Message {
        Message {
            content: content.to_string(),
        }
    }

    #[tokio::test]
    async fn runs_only_added_commands() {
        let handler = CommandHandler::builder()
            .command(Box::new(PingCommand::default()))
            .build();

        let reply = handler.handle_command(&ctx(), &msg("!ping")).await.unwrap();
        assert!(reply.unwrap().content.starts_with("Pong!"));
        assert!(
            handler
                .handle_command(&ctx(), &msg("!nope"))
                .await
                .unwrap()
                .is_none()
        );
    }
}
