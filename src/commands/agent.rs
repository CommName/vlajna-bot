use std::sync::Arc;

use serenity::async_trait;

use crate::{
    commands::Command,
    models::{context::Context, message::Message, response::Response},
    repository::{
        agent_repository::AgentRepository,
        user_repository::{UserRepository, get_or_create_user},
    },
};

const USAGE: &str = "Usage: !agent <discord id or @mention> <agent alias>";

/// Owner-only: `!agent <discord_id> <alias>` assigns a ZeroClaw agent to a user.
pub struct AgentCommand {
    pub owner_discord_id: u64,
    pub user_repository: Arc<Box<dyn UserRepository + Send + Sync>>,
    pub agent_repository: Arc<Box<dyn AgentRepository + Send + Sync>>,
}

#[async_trait]
impl Command for AgentCommand {
    fn handler(&self) -> &str {
        "agent"
    }

    async fn execute(&self, ctx: &Context, msg: &Message) -> anyhow::Result<Response> {
        if ctx.discord_id != self.owner_discord_id {
            return Ok(Response::new("Not allowed."));
        }

        let Some((discord_id, alias)) = parse_args(&msg.content) else {
            return Ok(Response::new(USAGE));
        };

        let user_id =
            get_or_create_user(self.user_repository.as_ref().as_ref(), discord_id).await?;
        self.agent_repository.set_agent(user_id, alias).await?;
        Ok(Response::new(format!(
            "<@{discord_id}> now talks to agent `{alias}` (new session)."
        )))
    }
}

/// Parses `!agent <id> <alias>`, where the id may be raw (`123`) or a mention
/// (`<@123>` / `<@!123>`).
fn parse_args(content: &str) -> Option<(u64, &str)> {
    let mut parts = content.split_whitespace().skip(1);
    let (target, alias, None) = (parts.next()?, parts.next()?, parts.next()) else {
        return None;
    };

    let id = target
        .strip_prefix("<@")
        .and_then(|s| s.strip_suffix('>'))
        .map(|s| s.strip_prefix('!').unwrap_or(s))
        .unwrap_or(target);

    Some((id.parse().ok()?, alias))
}

#[cfg(test)]
mod tests {
    use super::parse_args;

    #[test]
    fn parses_raw_id_and_mentions() {
        assert_eq!(parse_args("!agent 123 vlajna"), Some((123, "vlajna")));
        assert_eq!(parse_args("!agent <@123> vlajna"), Some((123, "vlajna")));
        assert_eq!(parse_args("!agent <@!123>   vlajna"), Some((123, "vlajna")));
    }

    #[test]
    fn rejects_bad_input() {
        assert_eq!(parse_args("!agent"), None);
        assert_eq!(parse_args("!agent 123"), None);
        assert_eq!(parse_args("!agent abc vlajna"), None);
        assert_eq!(parse_args("!agent 123 vlajna extra"), None);
    }
}
