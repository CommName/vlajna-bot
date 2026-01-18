use serde::{Deserialize, Serialize};
use serenity::all::{CreateMessage, UserId};
use serenity::async_trait;
use serenity::model::channel::Message;
use serenity::prelude::*;

use crate::command_handler::CommandHandler;

#[derive(Serialize, Deserialize)]
pub struct App {
    #[serde(rename = "command", default)]
    command_handler: CommandHandler,

    // TODO change deserialization from u32
    #[serde(default = "app_owner_id")]
    app_owner: UserId,

    llm: crate::llm::groq::Groq,
}

fn app_owner_id() -> UserId {
    UserId::new(153931496770633728)
}

impl App {}

#[async_trait]
impl EventHandler for App {
    async fn message(&self, ctx: Context, msg: Message) {
        if msg.author.bot {
            return;
        }

        if msg.content.starts_with(self.command_handler.get_prefix()) {
            self.command_handler.handle_command(&ctx, &msg).await;
        } else {
            match self.llm.complete_message(&msg.content).await {
                Ok(response) => {
                    if let Err(why) = msg.channel_id.say(&ctx.http, response).await {
                        println!("Error sending message: {why:?}");
                    }
                }
                Err(why) => {
                    println!("Error generating response: {why:?}");
                }
            }
        }
    }

    async fn ready(&self, ctx: Context, ready: serenity::model::gateway::Ready) {
        println!("{} is up and running!", ready.user.name);
        let builder = CreateMessage::new().content(format!("{} is now online!", ready.user.name));
        match self.app_owner.direct_message(&ctx, builder).await {
            Ok(_) => println!("Sent a DM to the bot owner."),
            Err(why) => println!("Error sending DM: {why:?}"),
        }
    }
}
