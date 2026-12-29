use std::time::Duration;

use anyhow::Context;
use async_trait::async_trait;
use secrecy::{ExposeSecret, SecretString};
use serde::Deserialize;

use super::{Balance, CreditsProvider};

pub const DEFAULT_URL: &str = "https://api.deepseek.com";
const TIMEOUT: Duration = Duration::from_secs(15);

/// Reads the balance shown on <https://platform.deepseek.com/usage>, through
/// the public API.
pub struct DeepSeek {
    base_url: String,
    client: reqwest::Client,
}

#[derive(Deserialize)]
struct BalanceResponse {
    balance_infos: Vec<BalanceInfo>,
}

#[derive(Deserialize)]
struct BalanceInfo {
    currency: String,
    total_balance: String,
}

impl DeepSeek {
    pub fn new(base_url: &str) -> anyhow::Result<Self> {
        Ok(DeepSeek {
            base_url: base_url.trim_end_matches('/').to_string(),
            client: reqwest::Client::builder().timeout(TIMEOUT).build()?,
        })
    }
}

#[async_trait]
impl CreditsProvider for DeepSeek {
    fn name(&self) -> &str {
        "deepseek"
    }

    async fn balances(&self, api_key: &SecretString) -> anyhow::Result<Vec<Balance>> {
        let response: BalanceResponse = self
            .client
            .get(format!("{}/user/balance", self.base_url))
            .bearer_auth(api_key.expose_secret())
            .send()
            .await?
            .error_for_status()?
            .json()
            .await
            .context("unexpected balance response")?;

        Ok(response
            .balance_infos
            .into_iter()
            .map(|info| Balance {
                currency: info.currency,
                amount: info.total_balance,
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::DeepSeek;
    use crate::credits::{Balance, CreditsProvider};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// Answers one request with `status` and `body`; the task returns the request.
    async fn serve(
        status: &'static str,
        body: &'static str,
    ) -> (String, tokio::task::JoinHandle<String>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let task = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                request.push(stream.read_u8().await.unwrap());
            }
            let response = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(response.as_bytes()).await.unwrap();
            String::from_utf8(request).unwrap()
        });
        (url, task)
    }

    #[tokio::test]
    async fn reads_balances_with_the_api_key() {
        let (url, request) = serve(
            "200 OK",
            r#"{"is_available":true,"balance_infos":[{"currency":"USD","total_balance":"110.00","granted_balance":"10.00","topped_up_balance":"100.00"}]}"#,
        )
        .await;

        let balances = DeepSeek::new(&url)
            .unwrap()
            .balances(&"key".into())
            .await
            .unwrap();

        assert_eq!(
            balances,
            vec![Balance {
                currency: "USD".to_string(),
                amount: "110.00".to_string(),
            }]
        );
        let request = request.await.unwrap().to_lowercase();
        assert!(request.starts_with("get /user/balance "));
        assert!(request.contains("authorization: bearer key\r\n"));
    }

    #[tokio::test]
    async fn rejected_key_is_an_error() {
        let (url, _request) = serve("401 Unauthorized", "{}").await;
        let error = DeepSeek::new(&url).unwrap().balances(&"key".into()).await;
        assert!(error.unwrap_err().to_string().contains("401"));
    }
}
