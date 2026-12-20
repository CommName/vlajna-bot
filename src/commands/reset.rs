use std::sync::Arc;

use async_trait::async_trait;

use crate::{
    commands::Command,
    models::{context::Context, message::Message, response::Response},
    repository::agent_repository::AgentRepository,
};

/// `!reset` starts a fresh conversation with the sender's agent.
pub struct ResetCommand {
    pub agent_repository: Arc<Box<dyn AgentRepository + Send + Sync>>,
}

#[async_trait]
impl Command for ResetCommand {
    fn handler(&self) -> &str {
        "reset"
    }

    fn description(&self) -> &str {
        "Starts a new conversation with your agent."
    }

    async fn execute(&self, ctx: &Context, _msg: &Message) -> anyhow::Result<Response> {
        if self.agent_repository.reset_session(ctx.user_id).await? {
            Ok(Response::new("Started a new conversation."))
        } else {
            Ok(Response::new("No agent assigned."))
        }
    }
}
