//! Pure parsing of the Claude Code `stream-json` protocol (one JSON object
//! per line) for the `claude_cli` provider.
//!
//! Nothing in this module spawns a process. [`StreamState`] consumes one
//! frame at a time and fails closed on anything unexpected: a `system/init`
//! frame that reports built-in tools or MCP servers, an assistant `tool_use`
//! block, a non-empty `permission_denials`, an error `result`, or output over
//! the size budgets. Error values carry only fixed text and bounded integers
//! so child-controlled free text never reaches a public error.
//!
//! The frame shapes are real messages recorded from Claude Code 2.1.311; the
//! fixtures under `src/testdata/claude_cli/` are derived from them.

use serde_json::{Value, json};
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};
use zeroclaw_api::model_provider::TokenUsage;

/// Largest accepted single JSON line.
pub(crate) const MAX_FRAME_BYTES: usize = 1_048_576;

/// Largest accepted cumulative stdout for one request.
pub(crate) const MAX_STDOUT_BYTES: usize = 4_194_304;

/// Largest accepted assistant text for one request.
pub(crate) const MAX_ASSISTANT_BYTES: usize = 1_048_576;

/// Permission mode ZeroClaw requests; `system/init` must echo it back.
pub(crate) const EXPECTED_PERMISSION_MODE: &str = "dontAsk";

/// `result.subtype` values documented by Claude Code. Anything else is
/// reported as `unknown` so child-controlled text is never echoed.
const KNOWN_RESULT_SUBTYPES: &[&str] = &[
    "success",
    "error_max_turns",
    "error_during_execution",
    "error_max_budget_usd",
    "error_max_structured_output_retries",
];

/// Why a stream-json exchange was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum StreamError {
    /// A line was not a JSON object.
    InvalidFrame,
    /// One line exceeded [`MAX_FRAME_BYTES`].
    FrameTooLarge,
    /// Cumulative stdout exceeded the budget.
    StdoutLimit { limit: usize },
    /// Assistant text exceeded [`MAX_ASSISTANT_BYTES`].
    AssistantTooLarge,
    /// A frame arrived before `system/init`.
    MissingInit,
    /// `system/init` reported a state ZeroClaw never asks for.
    InitRejected(&'static str),
    /// The model attempted a Claude Code built-in or MCP tool.
    UnexpectedToolUse,
    /// `result.permission_denials` was non-empty.
    PermissionDenied { count: usize },
    /// `result.is_error` was true.
    ResultError { subtype: &'static str },
    /// stdout closed before a `result` frame.
    EndedWithoutResult,
    /// The turn finished without any assistant text.
    EmptyResponse,
    /// Reading from or writing to the child's stdio failed.
    Io,
}

impl std::fmt::Display for StreamError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidFrame => formatter.write_str("Claude CLI produced an invalid frame"),
            Self::FrameTooLarge => write!(
                formatter,
                "Claude CLI frame exceeded the {MAX_FRAME_BYTES}-byte limit"
            ),
            Self::StdoutLimit { limit } => {
                write!(
                    formatter,
                    "Claude CLI output exceeded the {limit}-byte limit"
                )
            }
            Self::AssistantTooLarge => write!(
                formatter,
                "Claude CLI assistant text exceeded the {MAX_ASSISTANT_BYTES}-byte limit"
            ),
            Self::MissingInit => {
                formatter.write_str("Claude CLI sent a frame before its init message")
            }
            Self::InitRejected(reason) => {
                write!(formatter, "Claude CLI init message was refused: {reason}")
            }
            Self::UnexpectedToolUse => formatter
                .write_str("Claude CLI attempted a built-in or MCP tool, which ZeroClaw disables"),
            Self::PermissionDenied { count } => write!(
                formatter,
                "Claude CLI reported {count} permission denial(s); built-in tools are disabled"
            ),
            Self::ResultError { subtype } => {
                write!(formatter, "Claude CLI finished with an error ({subtype})")
            }
            Self::EndedWithoutResult => {
                formatter.write_str("Claude CLI exited before sending a result")
            }
            Self::EmptyResponse => formatter.write_str("Claude CLI returned no assistant text"),
            Self::Io => formatter.write_str("Claude CLI stdio failed"),
        }
    }
}

impl std::error::Error for StreamError {}

/// A finished, validated turn.
#[derive(Debug, Clone)]
pub(crate) struct Completion {
    pub(crate) text: String,
    pub(crate) usage: Option<TokenUsage>,
}

/// `TokenUsage` has no `PartialEq`; tests only need text and counter equality.
#[cfg(test)]
impl PartialEq for Completion {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text && format!("{:?}", self.usage) == format!("{:?}", other.usage)
    }
}

/// One-line `stream-json` user message for stdin (newline-terminated).
pub(crate) fn encode_user_frame(text: &str) -> String {
    let mut line = json!({
        "type": "user",
        "message": { "role": "user", "content": text },
    })
    .to_string();
    line.push('\n');
    line
}

/// Read one `\n`-terminated line of at most `limit` bytes (terminator not
/// included). `Ok(None)` is clean EOF. A longer line yields
/// [`StreamError::FrameTooLarge`] without buffering the rest of it.
pub(crate) async fn read_bounded_line<R>(
    reader: &mut R,
    limit: usize,
) -> Result<Option<Vec<u8>>, ReadLineError>
where
    R: AsyncBufRead + Unpin,
{
    let mut line: Vec<u8> = Vec::new();
    loop {
        let available = reader.fill_buf().await.map_err(|_| ReadLineError::Io)?;
        if available.is_empty() {
            return if line.is_empty() {
                Ok(None)
            } else {
                Ok(Some(line))
            };
        }
        let newline = available.iter().position(|byte| *byte == b'\n');
        let take = newline.unwrap_or(available.len());
        if line.len().saturating_add(take) > limit {
            return Err(ReadLineError::TooLong);
        }
        line.extend_from_slice(&available[..take]);
        let consumed = newline.map_or(take, |index| index + 1);
        reader.consume(consumed);
        if newline.is_some() {
            return Ok(Some(line));
        }
    }
}

/// Failure of [`read_bounded_line`].
#[derive(Debug)]
pub(crate) enum ReadLineError {
    Io,
    TooLong,
}

/// Frame-by-frame validator for one request.
#[derive(Debug)]
pub(crate) struct StreamState {
    stdout_limit: usize,
    stdout_seen: usize,
    init_seen: bool,
    assistant_text: String,
}

impl StreamState {
    pub(crate) fn new(stdout_limit: usize) -> Self {
        Self {
            stdout_limit,
            stdout_seen: 0,
            init_seen: false,
            assistant_text: String::new(),
        }
    }

    /// Account for `bytes` of stdout (including the line terminator).
    pub(crate) fn account_stdout(&mut self, bytes: usize) -> Result<(), StreamError> {
        self.stdout_seen = self.stdout_seen.saturating_add(bytes);
        if self.stdout_seen > self.stdout_limit {
            return Err(StreamError::StdoutLimit {
                limit: self.stdout_limit,
            });
        }
        Ok(())
    }

    /// Consume one raw line. `Ok(Some(_))` means the turn is complete.
    pub(crate) fn push_line(&mut self, line: &[u8]) -> Result<Option<Completion>, StreamError> {
        if line.iter().all(u8::is_ascii_whitespace) {
            return Ok(None);
        }
        if line.len() > MAX_FRAME_BYTES {
            return Err(StreamError::FrameTooLarge);
        }
        let frame: Value = serde_json::from_slice(line).map_err(|_| StreamError::InvalidFrame)?;
        if !frame.is_object() {
            return Err(StreamError::InvalidFrame);
        }
        self.push_frame(&frame)
    }

    /// Consume one parsed frame. `Ok(Some(_))` means the turn is complete.
    pub(crate) fn push_frame(&mut self, frame: &Value) -> Result<Option<Completion>, StreamError> {
        let kind = frame.get("type").and_then(Value::as_str);
        let subtype = frame.get("subtype").and_then(Value::as_str);
        match (kind, subtype) {
            (Some("system"), Some("init")) => {
                check_init(frame)?;
                self.init_seen = true;
                Ok(None)
            }
            (Some("assistant"), _) => {
                self.require_init()?;
                self.push_assistant(frame)?;
                Ok(None)
            }
            (Some("result"), _) => {
                self.require_init()?;
                self.finish(frame).map(Some)
            }
            // `rate_limit_event`, `user` echoes, other `system` subtypes and
            // future frame kinds carry nothing ZeroClaw acts on.
            _ => Ok(None),
        }
    }

    /// Called when stdout reaches EOF without a `result` frame.
    pub(crate) fn end_of_stream(&self) -> StreamError {
        if self.init_seen {
            StreamError::EndedWithoutResult
        } else {
            StreamError::MissingInit
        }
    }

    fn require_init(&self) -> Result<(), StreamError> {
        if self.init_seen {
            Ok(())
        } else {
            Err(StreamError::MissingInit)
        }
    }

    fn push_assistant(&mut self, frame: &Value) -> Result<(), StreamError> {
        let blocks = frame
            .pointer("/message/content")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or_default();
        for block in blocks {
            match block.get("type").and_then(Value::as_str) {
                Some("text") => {
                    if let Some(text) = block.get("text").and_then(Value::as_str) {
                        if self.assistant_text.len().saturating_add(text.len())
                            > MAX_ASSISTANT_BYTES
                        {
                            return Err(StreamError::AssistantTooLarge);
                        }
                        self.assistant_text.push_str(text);
                    }
                }
                Some("tool_use" | "server_tool_use" | "mcp_tool_use") => {
                    return Err(StreamError::UnexpectedToolUse);
                }
                // `thinking`, `redacted_thinking` and unknown blocks carry no
                // answer text.
                _ => {}
            }
        }
        Ok(())
    }

    fn finish(&mut self, frame: &Value) -> Result<Completion, StreamError> {
        if frame.get("is_error").and_then(Value::as_bool) != Some(false) {
            let subtype = frame
                .get("subtype")
                .and_then(Value::as_str)
                .and_then(|raw| KNOWN_RESULT_SUBTYPES.iter().find(|known| **known == raw))
                .copied()
                .unwrap_or("unknown");
            return Err(StreamError::ResultError { subtype });
        }
        let denials = frame
            .get("permission_denials")
            .and_then(Value::as_array)
            .map_or(0, Vec::len);
        if denials > 0 {
            return Err(StreamError::PermissionDenied { count: denials });
        }
        let result_text = frame
            .get("result")
            .and_then(Value::as_str)
            .filter(|text| !text.is_empty());
        let text = match result_text {
            Some(text) if text.len() > MAX_ASSISTANT_BYTES => {
                return Err(StreamError::AssistantTooLarge);
            }
            Some(text) => text.to_string(),
            None => std::mem::take(&mut self.assistant_text),
        };
        if text.trim().is_empty() {
            return Err(StreamError::EmptyResponse);
        }
        Ok(Completion {
            text,
            usage: frame.get("usage").and_then(parse_usage),
        })
    }
}

/// `system/init` must show a locked-down session: no built-in tools, no MCP
/// servers, and the permission mode ZeroClaw asked for. Missing keys are
/// refused too, so a protocol change cannot silently loosen the check.
fn check_init(frame: &Value) -> Result<(), StreamError> {
    match frame.get("tools").and_then(Value::as_array) {
        None => return Err(StreamError::InitRejected("tools list missing")),
        Some(tools) if !tools.is_empty() => {
            return Err(StreamError::InitRejected("built-in tools are enabled"));
        }
        Some(_) => {}
    }
    match frame.get("mcp_servers").and_then(Value::as_array) {
        None => return Err(StreamError::InitRejected("mcp_servers list missing")),
        Some(servers) if !servers.is_empty() => {
            return Err(StreamError::InitRejected("MCP servers are configured"));
        }
        Some(_) => {}
    }
    if frame.get("permissionMode").and_then(Value::as_str) != Some(EXPECTED_PERMISSION_MODE) {
        return Err(StreamError::InitRejected("unexpected permission mode"));
    }
    Ok(())
}

/// Map a `result.usage` object to ZeroClaw's [`TokenUsage`]. `input_tokens`
/// is the total prompt size (uncached + cache read + cache write), per the
/// `TokenUsage` contract.
fn parse_usage(usage: &Value) -> Option<TokenUsage> {
    let field = |name: &str| usage.get(name).and_then(Value::as_u64);
    let uncached = field("input_tokens");
    let cache_read = field("cache_read_input_tokens");
    let cache_creation = field("cache_creation_input_tokens");
    let output = field("output_tokens");
    if uncached.is_none() && output.is_none() {
        return None;
    }
    let input = [uncached, cache_read, cache_creation]
        .into_iter()
        .flatten()
        .fold(0_u64, u64::saturating_add);
    Some(TokenUsage {
        input_tokens: Some(input),
        output_tokens: output,
        cached_input_tokens: cache_read,
        cache_creation_input_tokens: cache_creation,
    })
}

/// Send one user message and read frames until the turn's `result`.
///
/// `stdin` stays open until the result arrives (closing it earlier would end
/// the session before the reply) and is closed when this function returns.
pub(crate) async fn exchange<W, R>(
    mut stdin: W,
    stdout: R,
    user_text: &str,
    stdout_limit: usize,
) -> Result<Completion, StreamError>
where
    W: AsyncWrite + Unpin,
    R: AsyncRead + Unpin,
{
    stdin
        .write_all(encode_user_frame(user_text).as_bytes())
        .await
        .map_err(|_| StreamError::Io)?;
    stdin.flush().await.map_err(|_| StreamError::Io)?;

    let mut reader = BufReader::new(stdout);
    let mut state = StreamState::new(stdout_limit);
    loop {
        let line = match read_bounded_line(&mut reader, MAX_FRAME_BYTES).await {
            Ok(Some(line)) => line,
            Ok(None) => return Err(state.end_of_stream()),
            Err(ReadLineError::TooLong) => return Err(StreamError::FrameTooLarge),
            Err(ReadLineError::Io) => return Err(StreamError::Io),
        };
        // +1 for the consumed line terminator.
        state.account_stdout(line.len() + 1)?;
        if let Some(completion) = state.push_line(&line)? {
            return Ok(completion);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SUCCESS: &str = include_str!("../testdata/claude_cli/success.jsonl");
    const XML_TOOL_CALL: &str = include_str!("../testdata/claude_cli/xml_tool_call.jsonl");
    const TOOL_USE_DENIED: &str = include_str!("../testdata/claude_cli/tool_use_denied.jsonl");

    fn run(fixture: &str) -> Result<Completion, StreamError> {
        let mut state = StreamState::new(MAX_STDOUT_BYTES);
        for line in fixture.lines() {
            state.account_stdout(line.len() + 1)?;
            if let Some(done) = state.push_line(line.as_bytes())? {
                return Ok(done);
            }
        }
        Err(state.end_of_stream())
    }

    fn frames(fixture: &str) -> Vec<Value> {
        fixture
            .lines()
            .map(|line| serde_json::from_str(line).expect("fixture line is JSON"))
            .collect()
    }

    fn run_frames(frames: &[Value]) -> Result<Completion, StreamError> {
        let mut state = StreamState::new(MAX_STDOUT_BYTES);
        for frame in frames {
            if let Some(done) = state.push_frame(frame)? {
                return Ok(done);
            }
        }
        Err(state.end_of_stream())
    }

    #[test]
    fn recorded_success_turn_yields_text_and_usage() {
        let done = run(SUCCESS).expect("recorded turn succeeds");
        assert_eq!(done.text, "PONG");
        let usage = done.usage.expect("usage present");
        // 2 uncached + 0 cache read + 573 cache creation.
        assert_eq!(usage.input_tokens, Some(575));
        assert_eq!(usage.output_tokens, Some(5));
        assert_eq!(usage.cached_input_tokens, Some(0));
        assert_eq!(usage.cache_creation_input_tokens, Some(573));
    }

    #[test]
    fn recorded_xml_tool_call_text_passes_through_unparsed() {
        let done = run(XML_TOOL_CALL).expect("recorded turn succeeds");
        assert!(
            done.text
                .starts_with("<tool_call>\n{\"name\": \"word_count\"")
        );
        assert!(done.text.contains("</tool_call>"));
        assert!(done.text.contains("こんにちは"));
    }

    #[test]
    fn recorded_builtin_tool_use_is_refused() {
        // Real frames from the tools-enabled run; ZeroClaw never enables
        // those tools, so a tool_use block must fail closed.
        assert_eq!(run(TOOL_USE_DENIED), Err(StreamError::UnexpectedToolUse));
    }

    #[test]
    fn permission_denials_in_result_are_refused() {
        let mut all = frames(SUCCESS);
        let result = all.last_mut().expect("result frame");
        result["permission_denials"] = json!([{ "tool_name": "Bash" }]);
        assert_eq!(
            run_frames(&all),
            Err(StreamError::PermissionDenied { count: 1 })
        );
    }

    #[test]
    fn error_result_reports_known_subtype_only() {
        let mut all = frames(SUCCESS);
        let result = all.last_mut().expect("result frame");
        result["is_error"] = json!(true);
        result["subtype"] = json!("error_during_execution");
        result["result"] = json!("secret child text");
        let error = run_frames(&all).expect_err("is_error fails");
        assert_eq!(
            error,
            StreamError::ResultError {
                subtype: "error_during_execution"
            }
        );
        assert!(!error.to_string().contains("secret"));

        let result = all.last_mut().expect("result frame");
        result["subtype"] = json!("attacker controlled text");
        let error = run_frames(&all).expect_err("is_error fails");
        assert_eq!(error, StreamError::ResultError { subtype: "unknown" });
        assert!(!error.to_string().contains("attacker"));
    }

    #[test]
    fn missing_is_error_is_treated_as_error() {
        let mut all = frames(SUCCESS);
        all.last_mut()
            .and_then(Value::as_object_mut)
            .expect("result frame")
            .remove("is_error");
        assert!(matches!(
            run_frames(&all),
            Err(StreamError::ResultError { .. })
        ));
    }

    #[test]
    fn init_with_tools_or_mcp_or_wrong_mode_is_refused() {
        let base = frames(SUCCESS);
        let mutate = |key: &str, value: Value| {
            let mut all = base.clone();
            all[0][key] = value;
            run_frames(&all)
        };
        assert_eq!(
            mutate("tools", json!(["Bash"])),
            Err(StreamError::InitRejected("built-in tools are enabled"))
        );
        assert_eq!(
            mutate(
                "mcp_servers",
                json!([{ "name": "x", "status": "connected" }])
            ),
            Err(StreamError::InitRejected("MCP servers are configured"))
        );
        assert_eq!(
            mutate("permissionMode", json!("bypassPermissions")),
            Err(StreamError::InitRejected("unexpected permission mode"))
        );
        for key in ["tools", "mcp_servers", "permissionMode"] {
            let mut all = base.clone();
            all[0].as_object_mut().expect("init object").remove(key);
            assert!(
                matches!(run_frames(&all), Err(StreamError::InitRejected(_))),
                "missing {key} must be refused"
            );
        }
    }

    #[test]
    fn frames_before_init_are_refused() {
        let all = frames(SUCCESS);
        assert_eq!(run_frames(&all[1..]), Err(StreamError::MissingInit));
    }

    #[test]
    fn stream_ending_early_is_reported() {
        let all = frames(SUCCESS);
        assert_eq!(run_frames(&all[..2]), Err(StreamError::EndedWithoutResult));
        assert_eq!(run_frames(&[]), Err(StreamError::MissingInit));
    }

    #[test]
    fn invalid_lines_are_refused_without_echoing_them() {
        let mut state = StreamState::new(MAX_STDOUT_BYTES);
        let error = state
            .push_line(b"not json: sk-secret")
            .expect_err("non-JSON line fails");
        assert_eq!(error, StreamError::InvalidFrame);
        assert!(!error.to_string().contains("secret"));
        assert_eq!(state.push_line(b"[1,2,3]"), Err(StreamError::InvalidFrame));
        assert_eq!(state.push_line(b"   "), Ok(None));
    }

    #[test]
    fn unknown_frames_are_ignored() {
        let mut state = StreamState::new(MAX_STDOUT_BYTES);
        assert_eq!(state.push_line(br#"{"type":"stream_event"}"#), Ok(None));
        assert_eq!(
            state.push_line(br#"{"type":"system","subtype":"status"}"#),
            Ok(None)
        );
    }

    #[test]
    fn oversized_frame_and_stdout_budget_are_enforced() {
        let mut state = StreamState::new(MAX_STDOUT_BYTES);
        let huge = vec![b'x'; MAX_FRAME_BYTES + 1];
        assert_eq!(state.push_line(&huge), Err(StreamError::FrameTooLarge));

        let mut state = StreamState::new(64);
        assert_eq!(state.account_stdout(64), Ok(()));
        assert_eq!(
            state.account_stdout(1),
            Err(StreamError::StdoutLimit { limit: 64 })
        );
    }

    #[test]
    fn oversized_assistant_text_is_refused() {
        let mut all = frames(SUCCESS);
        all[1]["message"]["content"][0]["text"] = json!("x".repeat(MAX_ASSISTANT_BYTES + 1));
        assert_eq!(run_frames(&all), Err(StreamError::AssistantTooLarge));
    }

    #[test]
    fn empty_result_falls_back_to_assistant_text_then_errors() {
        let mut all = frames(SUCCESS);
        all.last_mut().expect("result frame")["result"] = json!("");
        assert_eq!(run_frames(&all).expect("fallback").text, "PONG");

        all[1]["message"]["content"][0]["text"] = json!("  ");
        assert_eq!(run_frames(&all), Err(StreamError::EmptyResponse));
    }

    #[test]
    fn usage_without_counters_is_none() {
        assert!(parse_usage(&json!({})).is_none());
        let usage =
            parse_usage(&json!({ "input_tokens": 3, "output_tokens": 4 })).expect("partial usage");
        assert_eq!(usage.input_tokens, Some(3));
        assert_eq!(usage.cached_input_tokens, None);
    }

    #[test]
    fn user_frame_is_one_json_line() {
        let line = encode_user_frame("line one\nline \"two\"");
        assert!(line.ends_with('\n'));
        assert_eq!(line.matches('\n').count(), 1);
        let value: Value = serde_json::from_str(line.trim_end()).expect("valid JSON");
        assert_eq!(value["type"], "user");
        assert_eq!(value["message"]["role"], "user");
        assert_eq!(value["message"]["content"], "line one\nline \"two\"");
    }

    #[tokio::test]
    async fn bounded_line_reader_splits_and_limits() {
        let data: &[u8] = b"{\"a\":1}\n\nlast-without-newline";
        let mut reader = tokio::io::BufReader::new(data);
        assert_eq!(
            read_bounded_line(&mut reader, 64).await.expect("line 1"),
            Some(b"{\"a\":1}".to_vec())
        );
        assert_eq!(
            read_bounded_line(&mut reader, 64).await.expect("line 2"),
            Some(Vec::new())
        );
        assert_eq!(
            read_bounded_line(&mut reader, 64).await.expect("line 3"),
            Some(b"last-without-newline".to_vec())
        );
        assert_eq!(read_bounded_line(&mut reader, 64).await.expect("eof"), None);

        let long: &[u8] = b"0123456789abcdef\n";
        let mut reader = tokio::io::BufReader::with_capacity(4, long);
        assert!(matches!(
            read_bounded_line(&mut reader, 8).await,
            Err(ReadLineError::TooLong)
        ));
    }

    #[tokio::test]
    async fn exchange_runs_recorded_turn_over_pipes() {
        use tokio::io::AsyncReadExt;
        let (client_stdin, mut peer_stdin) = tokio::io::duplex(65_536);
        let (mut peer_stdout, client_stdout) = tokio::io::duplex(65_536);
        let server = ::zeroclaw_spawn::spawn!(async move {
            let mut received = vec![0_u8; 4096];
            let read = peer_stdin.read(&mut received).await.expect("read request");
            received.truncate(read);
            peer_stdout
                .write_all(SUCCESS.as_bytes())
                .await
                .expect("write fixture");
            received
        });
        let done = exchange(
            client_stdin,
            client_stdout,
            "Reply with exactly: PONG",
            1 << 20,
        )
        .await
        .expect("exchange succeeds");
        assert_eq!(done.text, "PONG");
        let request = server.await.expect("server task");
        let value: Value = serde_json::from_slice(&request).expect("request is one JSON line");
        assert_eq!(value["message"]["content"], "Reply with exactly: PONG");
    }

    #[tokio::test]
    async fn exchange_reports_early_eof_and_oversized_stdout() {
        let (client_stdin, _keep_stdin) = tokio::io::duplex(65_536);
        let (mut peer_stdout, client_stdout) = tokio::io::duplex(65_536);
        let first_two: String = SUCCESS.lines().take(2).map(|l| format!("{l}\n")).collect();
        peer_stdout
            .write_all(first_two.as_bytes())
            .await
            .expect("write");
        drop(peer_stdout);
        assert_eq!(
            exchange(client_stdin, client_stdout, "hi", 1 << 20).await,
            Err(StreamError::EndedWithoutResult)
        );

        let (client_stdin, _keep_stdin) = tokio::io::duplex(65_536);
        let (mut peer_stdout, client_stdout) = tokio::io::duplex(65_536);
        peer_stdout
            .write_all(SUCCESS.as_bytes())
            .await
            .expect("write");
        assert!(matches!(
            exchange(client_stdin, client_stdout, "hi", 128).await,
            Err(StreamError::StdoutLimit { limit: 128 })
        ));
    }
}
