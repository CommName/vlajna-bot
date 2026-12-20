use async_trait::async_trait;
use chrono::NaiveDate;
use std::sync::Arc;

use crate::{
    commands::Command,
    models::{context::Context, message::Message, response::Response},
    repository::user_repository::UserRepository,
};

pub struct SetCommand {
    pub user_repository: Arc<Box<dyn UserRepository + Send + Sync>>,
}

#[async_trait]
impl Command for SetCommand {
    fn handler(&self) -> &str {
        "set"
    }

    fn description(&self) -> &str {
        "set birthdate <YYYY-MM-DD> saves your birthdate."
    }

    async fn execute(&self, ctx: &Context, msg: &Message) -> anyhow::Result<Response> {
        let parametars: Vec<&str> = msg.content.split_whitespace().collect();
        if parametars.len() < 3 {
            return Ok(Response::new("Usage: !set <field> <value>"));
        }

        match parametars[1] {
            "birthdate" => {
                let Ok(date) = NaiveDate::parse_from_str(parametars[2], "%Y-%m-%d") else {
                    return Ok(Response::new("Invalid date, expected YYYY-MM-DD."));
                };
                self.user_repository
                    .set_birthdate(ctx.user_id, date)
                    .await?;
                Ok(Response::new("Birthdate saved."))
            }
            _ => Ok(Response::new("Unknown field.")),
        }
    }
}
