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

/// Built into the handler, since it lists the other commands.
const HELP_COMMAND: &str = "help";
const HELP_DESCRIPTION: &str = "Lists the available commands.";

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
        if command_name == HELP_COMMAND {
            return Ok(Some(Response::new(self.help())));
        }
        match self.commands.get(command_name) {
            Some(command) => command.execute(ctx, msg).await.map(Some),
            None => Ok(None),
        }
    }

    /// The available commands and their descriptions, as a markdown table.
    fn help(&self) -> String {
        let mut rows: Vec<(String, &str)> = self
            .commands
            .values()
            .map(|command| (command.handler(), command.description()))
            .chain([(HELP_COMMAND, HELP_DESCRIPTION)])
            .map(|(name, description)| (format!("{}{name}", self.prefix), description))
            .collect();
        rows.sort();

        // Discord does not render markdown tables, so send it in a code block
        // with padded columns; it is still a valid markdown table.
        format!(
            "```md\n{}```",
            markdown_table(("Command", "Description"), &rows)
        )
    }
}

/// Lays out a two-column markdown table with every column padded to its
/// widest cell.
fn markdown_table(header: (&str, &str), rows: &[(String, &str)]) -> String {
    let width = |cells: &mut dyn Iterator<Item = &str>| {
        cells.map(|cell| cell.chars().count()).max().unwrap_or(0)
    };
    let first = width(&mut rows.iter().map(|r| r.0.as_str()).chain([header.0]));
    let second = width(&mut rows.iter().map(|r| r.1).chain([header.1]));

    let line = |a: &str, b: &str| format!("| {a:<first$} | {b:<second$} |\n");
    let mut table = line(header.0, header.1);
    table += &line(&"-".repeat(first), &"-".repeat(second));
    for (name, description) in rows {
        table += &line(name, description);
    }
    table
}

#[cfg(test)]
mod tests {
    use super::{CommandHandler, markdown_table};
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

    #[tokio::test]
    async fn help_lists_commands_including_itself() {
        let handler = CommandHandler::builder()
            .command(Box::new(PingCommand::default()))
            .build();

        let help = handler.handle_command(&ctx(), &msg("!help")).await.unwrap();
        let help = help.unwrap().content;
        assert!(help.starts_with("```md\n| Command"));
        assert!(help.ends_with("|\n```"));
        assert!(help.contains("| !help "));
        assert!(help.contains("| !ping "));
    }

    #[test]
    fn table_columns_are_padded_to_widest_cell() {
        let rows = vec![
            ("!ping".to_string(), "Pong."),
            ("!a".to_string(), "Longer text."),
        ];
        assert_eq!(
            markdown_table(("Command", "Description"), &rows),
            "| Command | Description  |\n\
             | ------- | ------------ |\n\
             | !ping   | Pong.        |\n\
             | !a      | Longer text. |\n"
        );
    }
}
