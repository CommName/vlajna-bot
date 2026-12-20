use std::sync::Arc;

use async_trait::async_trait;

use crate::{
    channel::UserDirectory,
    commands::Command,
    models::{context::Context, message::Message, response::Response},
    repository::{
        agent_repository::AgentRepository,
        user_repository::{UserRepository, get_or_create_user},
    },
};

const USAGE: &str = "Usage: !agent <discord id or @mention> <agent alias>";

/// Owner-only: `!agent <user> <alias>` assigns a ZeroClaw agent to a user.
pub struct AgentCommand {
    pub owner_discord_id: u64,
    pub user_repository: Arc<Box<dyn UserRepository + Send + Sync>>,
    pub agent_repository: Arc<Box<dyn AgentRepository + Send + Sync>>,
    pub user_directory: Arc<dyn UserDirectory + Send + Sync>,
}

#[async_trait]
impl Command for AgentCommand {
    fn handler(&self) -> &str {
        "agent"
    }

    fn description(&self) -> &str {
        "Owner only. agent <@user or id> <alias> assigns an agent to a user."
    }

    async fn execute(&self, ctx: &Context, msg: &Message) -> anyhow::Result<Response> {
        if ctx.discord_id != self.owner_discord_id {
            return Ok(Response::new("Not allowed."));
        }

        let Some((target, alias)) = parse_args(&msg.content) else {
            return Ok(Response::new(USAGE));
        };

        let Some(discord_id) = self.user_directory.resolve(target) else {
            return Ok(Response::new(USAGE));
        };

        let user_id =
            get_or_create_user(self.user_repository.as_ref().as_ref(), discord_id).await?;
        self.agent_repository.set_agent(user_id, alias).await?;
        Ok(Response::new(format!(
            "{} now talks to agent `{alias}` (new session).",
            self.user_directory.mention(discord_id)
        )))
    }
}

/// Splits `!agent <user> <alias>` into the user, as typed, and the alias.
fn parse_args(content: &str) -> Option<(&str, &str)> {
    let mut parts = content.split_whitespace().skip(1);
    let (target, alias, None) = (parts.next()?, parts.next()?, parts.next()) else {
        return None;
    };
    Some((target, alias))
}

#[cfg(test)]
mod tests {
    use super::parse_args;

    #[test]
    fn splits_user_and_alias() {
        assert_eq!(
            parse_args("!agent @someone vlajna"),
            Some(("@someone", "vlajna"))
        );
        assert_eq!(
            parse_args("!agent <@!123>   vlajna"),
            Some(("<@!123>", "vlajna"))
        );
    }

    #[test]
    fn rejects_wrong_number_of_args() {
        assert_eq!(parse_args("!agent"), None);
        assert_eq!(parse_args("!agent 123"), None);
        assert_eq!(parse_args("!agent 123 vlajna extra"), None);
    }
}
