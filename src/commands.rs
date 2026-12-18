mod agent;
mod ping;
mod reset;
mod set_data;

pub use agent::AgentCommand;
pub use ping::PingCommand;
pub use reset::ResetCommand;
use serenity::async_trait;

use crate::models::{context::Context, message::Message, response::Response};

#[async_trait]
pub trait Command {
    fn handler(&self) -> &str;

    async fn execute(&self, ctx: &Context, msg: &Message) -> anyhow::Result<Response>;
}
