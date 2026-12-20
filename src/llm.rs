pub mod zeroclaw;

use async_trait::async_trait;

use crate::models::agent::AgentSession;

/// Something that can answer a user's message as their agent.
#[async_trait]
pub trait LlmProvider {
    /// Sends `content` into the user's agent session and returns the agent's reply.
    async fn send(&self, session: &AgentSession, content: &str) -> anyhow::Result<String>;
}
