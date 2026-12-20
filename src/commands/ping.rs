use super::Command;
use crate::models::{context::Context, message::Message, response::Response};
use async_trait::async_trait;
use chrono::{DateTime, Utc};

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

    fn description(&self) -> &str {
        "Checks the bot is up and shows how long it has been running."
    }

    async fn execute(&self, _ctx: &Context, _msg: &Message) -> anyhow::Result<Response> {
        Ok(Response::new(format!(
            "Pong! Vlajna Bot has been up and running for {} seconds",
            (Utc::now() - self.created).num_seconds()
        )))
    }
}
