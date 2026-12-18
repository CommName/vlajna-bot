use uuid::Uuid;

/// Information about who sent the message.
pub struct Context {
    pub user_id: Uuid,
    pub discord_id: u64,
}
