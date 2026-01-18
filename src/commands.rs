mod ping;

pub use ping::PingCommand;
use serenity::async_trait;

#[async_trait]
pub trait Command {
    fn handler(&self) -> &str;

    async fn execute(
        &self,
        ctx: &serenity::prelude::Context,
        msg: &serenity::model::channel::Message,
    );
}
