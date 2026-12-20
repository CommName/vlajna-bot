use std::{process::Stdio, time::Duration};

use async_trait::async_trait;

use crate::{
    commands::Command,
    models::{context::Context, message::Message, response::Response},
};

const USAGE: &str = "Usage: !shell <command>";

/// How long a command may run before it is killed.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(60);

/// Output past this many characters is cut, so the reply fits one chat message.
const MAX_OUTPUT_CHARS: usize = 1800;

/// Owner-only: `!shell <command>` runs the command with `sh -c` on the bot's
/// host and replies with its output.
pub struct ShellCommand {
    pub owner_discord_id: u64,
    pub timeout: Duration,
}

impl ShellCommand {
    pub fn new(owner_discord_id: u64) -> Self {
        ShellCommand {
            owner_discord_id,
            timeout: DEFAULT_TIMEOUT,
        }
    }
}

#[async_trait]
impl Command for ShellCommand {
    fn handler(&self) -> &str {
        "shell"
    }

    fn description(&self) -> &str {
        "Owner only. shell <command> runs it in sh and replies with the output."
    }

    async fn execute(&self, ctx: &Context, msg: &Message) -> anyhow::Result<Response> {
        if ctx.discord_id != self.owner_discord_id {
            tracing::warn!(
                discord_id = ctx.discord_id,
                "non-owner tried to run a shell command"
            );
            return Ok(Response::new("Not allowed."));
        }

        let Some(script) = parse_args(&msg.content) else {
            return Ok(Response::new(USAGE));
        };

        tracing::info!(command = %script, "running shell command");

        // Errors are replied rather than returned, so the owner sees them.
        let child = tokio::process::Command::new("sh")
            .arg("-c")
            .arg(script)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn();
        let child = match child {
            Ok(child) => child,
            Err(why) => return Ok(Response::new(format!("Failed to start shell: {why}"))),
        };

        // On timeout the future, and with it the child, is dropped, which kills it.
        let output = match tokio::time::timeout(self.timeout, child.wait_with_output()).await {
            Ok(Ok(output)) => output,
            Ok(Err(why)) => return Ok(Response::new(format!("Failed to run command: {why}"))),
            Err(_) => {
                return Ok(Response::new(format!(
                    "Timed out after {} s; the command was killed.",
                    self.timeout.as_secs_f32()
                )));
            }
        };

        Ok(Response::new(format_output(
            output.status.code(),
            &String::from_utf8_lossy(&output.stdout),
            &String::from_utf8_lossy(&output.stderr),
        )))
    }
}

/// The command in `!shell <command>`, exactly as typed after the first word.
fn parse_args(content: &str) -> Option<&str> {
    let script = content
        .trim_start()
        .split_once(char::is_whitespace)?
        .1
        .trim();
    (!script.is_empty()).then_some(script)
}

/// The exit status, then stdout and stderr in a code block, cut to
/// [`MAX_OUTPUT_CHARS`].
fn format_output(code: Option<i32>, stdout: &str, stderr: &str) -> String {
    let status = match code {
        Some(code) => format!("exit code {code}"),
        None => "killed by signal".to_string(),
    };

    let mut output = format!("{stdout}{stderr}");
    if output.trim().is_empty() {
        output = "(no output)".to_string();
    }
    let total = output.chars().count();
    if total > MAX_OUTPUT_CHARS {
        output = output.chars().take(MAX_OUTPUT_CHARS).collect();
        output += &format!("\n… ({} more characters)", total - MAX_OUTPUT_CHARS);
    }
    // A zero-width space keeps backticks in the output from closing the block.
    let output = output.replace("```", "`\u{200b}``");

    format!("{status}\n```text\n{}\n```", output.trim_end())
}

#[cfg(test)]
mod tests {
    use super::{MAX_OUTPUT_CHARS, ShellCommand, format_output, parse_args};
    use crate::commands::Command;
    use crate::models::{context::Context, message::Message};
    use std::time::Duration;

    const OWNER: u64 = 1;

    fn ctx(discord_id: u64) -> Context {
        Context {
            user_id: uuid::Uuid::nil(),
            discord_id,
        }
    }

    async fn run(command: &ShellCommand, discord_id: u64, content: &str) -> String {
        let msg = Message {
            content: content.to_string(),
        };
        command
            .execute(&ctx(discord_id), &msg)
            .await
            .unwrap()
            .content
    }

    #[test]
    fn keeps_command_as_typed() {
        assert_eq!(parse_args("!shell ls -la"), Some("ls -la"));
        assert_eq!(
            parse_args("!shell  echo 'a  b' | wc -c"),
            Some("echo 'a  b' | wc -c")
        );
        assert_eq!(parse_args("!shell\necho a\necho b"), Some("echo a\necho b"));
    }

    #[test]
    fn rejects_empty_command() {
        assert_eq!(parse_args("!shell"), None);
        assert_eq!(parse_args("!shell   "), None);
    }

    #[tokio::test]
    async fn non_owner_is_refused_and_nothing_runs() {
        let marker = std::env::temp_dir().join(format!("vlajna-shell-{}", uuid::Uuid::new_v4()));
        let command = ShellCommand::new(OWNER);

        let reply = run(&command, 2, &format!("!shell touch {}", marker.display())).await;

        assert_eq!(reply, "Not allowed.");
        assert!(!marker.exists());
    }

    #[tokio::test]
    async fn owner_gets_output_and_exit_code() {
        let command = ShellCommand::new(OWNER);

        let reply = run(&command, OWNER, "!shell echo hi").await;
        assert!(reply.starts_with("exit code 0\n"));
        assert!(reply.contains("hi"));

        let reply = run(&command, OWNER, "!shell echo err >&2; exit 3").await;
        assert!(reply.starts_with("exit code 3\n"));
        assert!(reply.contains("err"));
    }

    #[tokio::test]
    async fn slow_command_times_out() {
        let command = ShellCommand {
            owner_discord_id: OWNER,
            timeout: Duration::from_millis(100),
        };

        let reply = run(&command, OWNER, "!shell sleep 5").await;
        assert!(reply.starts_with("Timed out"));
    }

    #[test]
    fn long_output_is_cut() {
        let reply = format_output(Some(0), &"a".repeat(MAX_OUTPUT_CHARS + 50), "");
        assert!(reply.contains("(50 more characters)"));
        assert!(reply.chars().count() < 2000);
    }

    #[test]
    fn backticks_cannot_close_the_block() {
        let reply = format_output(Some(0), "```oops```", "");
        assert_eq!(reply.matches("```").count(), 2);
    }

    #[test]
    fn empty_output_is_marked() {
        assert_eq!(
            format_output(None, "", ""),
            "killed by signal\n```text\n(no output)\n```"
        );
    }
}
