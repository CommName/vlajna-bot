/// The ZeroClaw agent a user talks to, and the session holding their conversation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentSession {
    pub agent_alias: String,
    pub session_id: String,
}
