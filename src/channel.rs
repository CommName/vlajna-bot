pub mod discord;

/// Reads and writes references to users in a chat platform's messages.
pub trait UserDirectory {
    /// Returns the Discord id in `target`, written the way a user would type
    /// it (a mention or a raw id), or `None` if it is not one.
    fn resolve(&self, target: &str) -> Option<u64>;

    /// How to refer to the user with `discord_id` in a reply.
    fn mention(&self, discord_id: u64) -> String;
}
