use anyhow::Result;
use rig::prelude::*;
use rig::providers::groq::{self, Client};
use rig::{completion::Prompt, providers::groq::LLAMA_3_1_8B_INSTANT};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub struct Groq {
    token: String,
}

impl Groq {
    pub fn new(token: String) -> Self {
        Groq { token }
    }

    pub async fn complete_message(&self, message: &str) -> Result<String> {
        let client: Client = groq::Client::new(self.token.clone()).unwrap();
        let agent = client
            .agent(LLAMA_3_1_8B_INSTANT)
            .preamble(super::PROMPT)
            .build();

        let response = agent.prompt(message).await?;
        Ok(response)
    }
}
