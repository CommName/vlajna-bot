mod agent;
mod credits;
mod ping;
mod reset;
mod set_data;
mod shell;

pub use agent::AgentCommand;
use async_trait::async_trait;
pub use credits::CreditsCommand;
pub use ping::PingCommand;
pub use reset::ResetCommand;
pub use shell::ShellCommand;

use crate::models::{context::Context, message::Message, response::Response};

#[async_trait]
pub trait Command {
    fn handler(&self) -> &str;

    /// One line telling users what the command does and how to call it.
    fn description(&self) -> &str;

    async fn execute(&self, ctx: &Context, msg: &Message) -> anyhow::Result<Response>;
}
