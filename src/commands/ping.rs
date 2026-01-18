use super::Command;
use chrono::{DateTime, Utc};
use serenity::async_trait;

pub struct PingCommand {
    created: DateTime<Utc>,
}

impl Default for PingCommand {
    fn default() -> Self {
        PingCommand {
            created: Utc::now(),
        }
    }
}

#[async_trait]
impl Command for PingCommand {
    fn handler(&self) -> &str {
        "ping"
    }

    async fn execute(
        &self,
        ctx: &serenity::prelude::Context,
        msg: &serenity::model::channel::Message,
    ) {
        if let Err(why) = msg
            .channel_id
            .say(
                &ctx.http,
                format!(
                    "Pong! Vlajna Bot has been up and running for {} seconds",
                    (Utc::now() - self.created).num_seconds()
                ),
            )
            .await
        {
            println!("Error sending message: {why:?}");
        }
    }
}
