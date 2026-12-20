use crate::channel::UserDirectory;

/// Reads Discord mentions and writes them back in replies.
pub struct DiscordUserDirectory;

impl UserDirectory for DiscordUserDirectory {
    /// Reads a raw id (`123`) or a mention (`<@123>` / `<@!123>`).
    fn resolve(&self, target: &str) -> Option<u64> {
        let id = target
            .strip_prefix("<@")
            .and_then(|s| s.strip_suffix('>'))
            .map(|s| s.strip_prefix('!').unwrap_or(s))
            .unwrap_or(target);
        id.parse().ok()
    }

    fn mention(&self, discord_id: u64) -> String {
        format!("<@{discord_id}>")
    }
}

#[cfg(test)]
mod tests {
    use super::DiscordUserDirectory;
    use crate::channel::UserDirectory;

    #[test]
    fn parses_raw_id_and_mentions() {
        assert_eq!(DiscordUserDirectory.resolve("123"), Some(123));
        assert_eq!(DiscordUserDirectory.resolve("<@123>"), Some(123));
        assert_eq!(DiscordUserDirectory.resolve("<@!123>"), Some(123));
    }

    #[test]
    fn rejects_names() {
        assert_eq!(DiscordUserDirectory.resolve("@someone"), None);
        assert_eq!(DiscordUserDirectory.resolve("<@abc>"), None);
    }
}
