use super::commands::Command;
use std::collections::HashMap;

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub struct CommandHandler {
    #[serde(default = "default_command_prefix")]
    prefix: String,
    #[serde(skip)]
    commands: HashMap<String, Box<dyn super::commands::Command + Send + Sync>>,
}

impl Default for CommandHandler {
    fn default() -> Self {
        CommandHandler {
            prefix: default_command_prefix(),
            commands: default_commadns(),
        }
    }
}

fn default_commadns() -> HashMap<String, Box<dyn super::commands::Command + Send + Sync>> {
    let mut commands: HashMap<String, Box<dyn super::commands::Command + Send + Sync>> =
        HashMap::new();
    let ping_command = super::commands::PingCommand::default();
    commands.insert(ping_command.handler().to_string(), Box::new(ping_command));
    commands
}

fn default_command_prefix() -> String {
    "!".into()
}

impl CommandHandler {
    pub fn get_prefix(&self) -> &str {
        &self.prefix
    }

    pub async fn handle_command(
        &self,
        ctx: &serenity::prelude::Context,
        msg: &serenity::model::channel::Message,
    ) {
        if msg.content.starts_with(&self.prefix) {
            let command_name = msg
                .content
                .trim_start_matches(&self.prefix)
                .split_whitespace()
                .next()
                .unwrap_or("");
            if let Some(command) = self.commands.get(command_name) {
                command.execute(ctx, msg).await;
            }
        }
    }
}
