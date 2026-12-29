//! Client for a ZeroClaw gateway.
//!
//! Uses the `/ws/chat` WebSocket route because it is the one that persists the
//! conversation under `session_id` and loads it back on the next connect.
//! (`POST /webhook` starts every turn with an empty history.)

use std::time::Duration;

use anyhow::{Context as _, anyhow, bail};
use async_trait::async_trait;
use futures_util::{SinkExt, StreamExt};
use secrecy::{ExposeSecret, SecretString};
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::{
    self, Message as WsMessage, client::IntoClientRequest, http::HeaderValue,
};
use url::Url;

use super::LlmProvider;
use crate::models::agent::AgentSession;

pub const DEFAULT_URL: &str = "ws://127.0.0.1:42617";
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(120);

pub struct ZeroClaw {
    base_url: Url,
    token: Option<SecretString>,
    timeout: Duration,
}

impl ZeroClaw {
    /// `base_url` is the gateway address, e.g. `ws://127.0.0.1:42617`.
    /// `http(s)://` is accepted too and converted to `ws(s)://`.
    pub fn new(
        base_url: &str,
        token: Option<SecretString>,
        timeout: Duration,
    ) -> anyhow::Result<Self> {
        let mut base_url =
            Url::parse(base_url).with_context(|| format!("invalid ZeroClaw URL `{base_url}`"))?;
        let scheme = match base_url.scheme() {
            "ws" | "http" => "ws",
            "wss" | "https" => "wss",
            other => bail!("unsupported ZeroClaw URL scheme `{other}`"),
        };
        base_url
            .set_scheme(scheme)
            .map_err(|()| anyhow!("cannot use scheme `{scheme}` for ZeroClaw URL"))?;

        Ok(ZeroClaw {
            base_url,
            token: token.filter(|t| !t.expose_secret().is_empty()),
            timeout,
        })
    }

    fn chat_url(&self, session: &AgentSession) -> Url {
        let mut url = self.base_url.clone();
        url.set_path("/ws/chat");
        url.query_pairs_mut()
            .clear()
            .append_pair("agent", &session.agent_alias)
            .append_pair("session_id", &session.session_id);
        url
    }

    async fn run_turn(&self, session: &AgentSession, content: &str) -> anyhow::Result<String> {
        let mut request = self.chat_url(session).as_str().into_client_request()?;
        if let Some(token) = &self.token {
            let mut value = HeaderValue::from_str(&format!("Bearer {}", token.expose_secret()))?;
            // Keeps the token out of debug output of the request.
            value.set_sensitive(true);
            request.headers_mut().insert("Authorization", value);
        }

        let (mut ws, _) = tokio_tungstenite::connect_async(request)
            .await
            .map_err(describe_connect_error)?;

        ws.send(WsMessage::Text(
            json!({ "type": "message", "content": content }).to_string(),
        ))
        .await?;

        let result = loop {
            let Some(frame) = ws.next().await else {
                break Err(anyhow!("ZeroClaw closed the connection before replying"));
            };
            let text = match frame? {
                WsMessage::Text(text) => text,
                WsMessage::Close(_) => {
                    break Err(anyhow!("ZeroClaw closed the connection before replying"));
                }
                _ => continue,
            };

            match handle_frame(&text) {
                FrameAction::Done(reply) => break Ok(reply),
                FrameAction::Fail(err) => break Err(err),
                FrameAction::Send(frame) => ws.send(WsMessage::Text(frame)).await?,
                FrameAction::Ignore => {}
            }
        };

        // The turn is over either way; a failed close does not change the result.
        let _ = ws.close(None).await;
        result
    }
}

#[async_trait]
impl LlmProvider for ZeroClaw {
    async fn send(&self, session: &AgentSession, content: &str) -> anyhow::Result<String> {
        tokio::time::timeout(self.timeout, self.run_turn(session, content))
            .await
            .map_err(|_| anyhow!("ZeroClaw did not reply within {:?}", self.timeout))?
    }
}

/// Turns the gateway's HTTP rejection (e.g. unknown agent, missing token) into a
/// readable error instead of a bare status code.
fn describe_connect_error(err: tungstenite::Error) -> anyhow::Error {
    match err {
        tungstenite::Error::Http(response) => {
            let body = response
                .body()
                .as_deref()
                .map(String::from_utf8_lossy)
                .unwrap_or_default();
            anyhow!(
                "ZeroClaw refused the connection ({}): {body}",
                response.status()
            )
        }
        other => anyhow!(other).context("could not connect to ZeroClaw"),
    }
}

#[derive(Debug)]
enum FrameAction {
    /// The turn finished with this reply.
    Done(String),
    /// The turn failed.
    Fail(anyhow::Error),
    /// Send this frame back to the gateway and keep reading.
    Send(String),
    /// Progress frame (session_start, chunk, tool_call, ...); keep reading.
    Ignore,
}

fn handle_frame(text: &str) -> FrameAction {
    let Ok(frame) = serde_json::from_str::<Value>(text) else {
        tracing::debug!(frame = %text, "ignoring non-JSON ZeroClaw frame");
        return FrameAction::Ignore;
    };

    match frame["type"].as_str().unwrap_or_default() {
        "done" => FrameAction::Done(
            frame["full_response"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
        ),
        "error" => FrameAction::Fail(anyhow!(
            "ZeroClaw error {}: {}",
            frame["code"].as_str().unwrap_or("UNKNOWN"),
            frame["message"].as_str().unwrap_or_default()
        )),
        // Nobody in Discord can approve tool use, so refuse; the agent carries on without it.
        "approval_request" => FrameAction::Send(
            json!({
                "type": "approval_response",
                "request_id": frame["request_id"],
                "decision": "deny",
            })
            .to_string(),
        ),
        other => {
            tracing::debug!(frame = %other, "ignoring ZeroClaw frame");
            FrameAction::Ignore
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session() -> AgentSession {
        AgentSession {
            agent_alias: "my agent".into(),
            session_id: "0b6c1f2e-1111-4222-8333-944455556666".into(),
        }
    }

    #[test]
    fn builds_chat_url_with_encoded_query() {
        let client = ZeroClaw::new("http://127.0.0.1:42617/", None, DEFAULT_TIMEOUT).unwrap();
        assert_eq!(
            client.chat_url(&session()).as_str(),
            "ws://127.0.0.1:42617/ws/chat?agent=my+agent&session_id=0b6c1f2e-1111-4222-8333-944455556666"
        );
    }

    #[test]
    fn rejects_unknown_scheme() {
        assert!(ZeroClaw::new("ftp://localhost", None, DEFAULT_TIMEOUT).is_err());
    }

    #[test]
    fn empty_token_means_no_token() {
        let client = ZeroClaw::new(DEFAULT_URL, Some("".into()), DEFAULT_TIMEOUT).unwrap();
        assert!(client.token.is_none());
    }

    #[test]
    fn done_frame_returns_full_response() {
        let action = handle_frame(r#"{"type":"done","full_response":"hello","tokens_used":3}"#);
        assert!(matches!(action, FrameAction::Done(reply) if reply == "hello"));
    }

    #[test]
    fn error_frame_fails_with_code_and_message() {
        let action =
            handle_frame(r#"{"type":"error","code":"AGENT_INIT_FAILED","message":"boom"}"#);
        let FrameAction::Fail(err) = action else {
            panic!("expected failure, got {action:?}");
        };
        assert_eq!(err.to_string(), "ZeroClaw error AGENT_INIT_FAILED: boom");
    }

    #[test]
    fn approval_request_is_denied() {
        let action =
            handle_frame(r#"{"type":"approval_request","request_id":"r-1","tool":"shell"}"#);
        let FrameAction::Send(reply) = action else {
            panic!("expected a reply frame, got {action:?}");
        };
        let reply: Value = serde_json::from_str(&reply).unwrap();
        assert_eq!(
            reply,
            json!({"type":"approval_response","request_id":"r-1","decision":"deny"})
        );
    }

    /// Plays a ZeroClaw gateway for one turn and returns what the client sent.
    #[allow(clippy::result_large_err)] // the handshake callback signature is fixed by tungstenite
    async fn fake_gateway(
        listener: tokio::net::TcpListener,
        frames: Vec<Value>,
    ) -> (String, Option<String>, Vec<Value>) {
        use tokio_tungstenite::tungstenite::handshake::server::{Request, Response};

        let (stream, _) = listener.accept().await.unwrap();
        let mut uri = String::new();
        let mut auth = None;
        let mut ws = tokio_tungstenite::accept_hdr_async(stream, |req: &Request, res: Response| {
            uri = req.uri().to_string();
            auth = req
                .headers()
                .get("Authorization")
                .map(|v| v.to_str().unwrap().to_string());
            Ok(res)
        })
        .await
        .unwrap();

        let mut received = Vec::new();
        let mut read = |text: String| received.push(serde_json::from_str::<Value>(&text).unwrap());
        if let Some(Ok(WsMessage::Text(text))) = ws.next().await {
            read(text);
        }
        for frame in frames {
            let wants_answer = frame["type"] == "approval_request";
            ws.send(WsMessage::Text(frame.to_string())).await.unwrap();
            if wants_answer && let Some(Ok(WsMessage::Text(text))) = ws.next().await {
                read(text);
            }
        }
        (uri, auth, received)
    }

    #[tokio::test]
    async fn runs_a_turn_against_a_gateway() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(fake_gateway(
            listener,
            vec![
                json!({"type":"session_start","session_id":"s","resumed":true,"message_count":2}),
                json!({"type":"chunk","content":"Zdravo"}),
                json!({"type":"approval_request","request_id":"r-7"}),
                json!({"type":"done","full_response":"Zdravo, Milane!"}),
            ],
        ));

        let client = ZeroClaw::new(&url, Some("secret".into()), DEFAULT_TIMEOUT).unwrap();
        let reply = client.send(&session(), "kako se zovem?").await.unwrap();
        let (uri, auth, received) = server.await.unwrap();

        assert_eq!(reply, "Zdravo, Milane!");
        assert_eq!(
            uri,
            "/ws/chat?agent=my+agent&session_id=0b6c1f2e-1111-4222-8333-944455556666"
        );
        assert_eq!(auth.as_deref(), Some("Bearer secret"));
        assert_eq!(
            received,
            vec![
                json!({"type":"message","content":"kako se zovem?"}),
                json!({"type":"approval_response","request_id":"r-7","decision":"deny"}),
            ]
        );
    }

    #[tokio::test]
    async fn times_out_when_gateway_never_replies() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        let _server = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let _ws = tokio_tungstenite::accept_async(stream).await.unwrap();
            tokio::time::sleep(Duration::from_secs(5)).await;
        });

        let client = ZeroClaw::new(&url, None, Duration::from_millis(200)).unwrap();
        let err = client.send(&session(), "hi").await.unwrap_err();
        assert!(err.to_string().contains("did not reply"), "{err}");
    }

    #[test]
    fn progress_and_garbage_frames_are_ignored() {
        for frame in [
            r#"{"type":"session_start","session_id":"x","resumed":true,"message_count":4}"#,
            r#"{"type":"chunk","content":"hel"}"#,
            "not json",
        ] {
            assert!(matches!(handle_frame(frame), FrameAction::Ignore));
        }
    }
}
