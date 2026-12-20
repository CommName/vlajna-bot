use std::sync::Arc;

use async_trait::async_trait;
use uuid::Uuid;

use crate::models::agent::AgentSession;

#[async_trait]
pub trait AgentRepository {
    async fn get_agent_session(&self, user_id: Uuid) -> anyhow::Result<Option<AgentSession>>;

    /// Assigns `agent_alias` to the user and starts a fresh session, so the new
    /// agent never sees the previous agent's conversation.
    async fn set_agent(&self, user_id: Uuid, agent_alias: &str) -> anyhow::Result<AgentSession>;

    /// Starts a fresh session for the user's current agent. Returns `false` if
    /// the user has no agent assigned.
    async fn reset_session(&self, user_id: Uuid) -> anyhow::Result<bool>;
}

pub struct PgAgentRepository {
    pool: Arc<sqlx::Pool<sqlx::Postgres>>,
}

impl PgAgentRepository {
    pub fn new(pool: Arc<sqlx::Pool<sqlx::Postgres>>) -> Self {
        PgAgentRepository { pool }
    }
}

fn new_session_id() -> String {
    Uuid::new_v4().to_string()
}

#[async_trait]
impl AgentRepository for PgAgentRepository {
    async fn get_agent_session(&self, user_id: Uuid) -> anyhow::Result<Option<AgentSession>> {
        let record = sqlx::query!(
            "SELECT agent_alias, session_id FROM user_agent WHERE user_id = $1",
            user_id
        )
        .fetch_optional(&*self.pool)
        .await?;

        Ok(record.map(|r| AgentSession {
            agent_alias: r.agent_alias,
            session_id: r.session_id,
        }))
    }

    async fn set_agent(&self, user_id: Uuid, agent_alias: &str) -> anyhow::Result<AgentSession> {
        let session_id = new_session_id();
        sqlx::query!(
            "INSERT INTO user_agent (user_id, agent_alias, session_id) VALUES ($1, $2, $3)
             ON CONFLICT (user_id) DO UPDATE
             SET agent_alias = EXCLUDED.agent_alias,
                 session_id = EXCLUDED.session_id,
                 updated_at = now()",
            user_id,
            agent_alias,
            session_id
        )
        .execute(&*self.pool)
        .await?;

        Ok(AgentSession {
            agent_alias: agent_alias.to_string(),
            session_id,
        })
    }

    async fn reset_session(&self, user_id: Uuid) -> anyhow::Result<bool> {
        let result = sqlx::query!(
            "UPDATE user_agent SET session_id = $2, updated_at = now() WHERE user_id = $1",
            user_id,
            new_session_id()
        )
        .execute(&*self.pool)
        .await?;

        Ok(result.rows_affected() > 0)
    }
}
