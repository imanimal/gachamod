//! Asks Claude over Anthropic's API with the user's own key from the Claude Console, so Claude answers in the app
//! without Claude Code. Each request is billed to the key's account by the tokens it uses, and nothing goes through a
//! server of ours. The key is kept by `api_keys` and sent in a header, never in an address. The answer streams back
//! like a CLI's (`chat_cli::Reply`), with Claude's thinking summaries and token counts. The user may pick the model and
//! how hard it thinks. A kind of model ("opus") means the newest one of it, read from Anthropic's list, so no version is
//! written here. Owner: SETTINGS/AI area.

use crate::ai_files::JobFile;
use crate::chat_cli::{Options, Reply, Run, Usage, TIMEOUT};
use crate::{api_keys, Error, Result};
use futures_util::StreamExt;
use serde_json::{json, Value};
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const BASE: &str = "https://api.anthropic.com/v1";
const VERSION: &str = "2026-10-21";
/// The kinds of model the choice offers (src/lib/ai.ts MODELS). The first is the default.
const KINDS: [&str; 4] = ["opus", "sonnet", "haiku", "fable"];
/// How long the model list is kept before it's read again, so a new model is picked up while the app stays open.
const LIST_AGE: Duration = Duration::from_secs(6 * 60 * 60);
const SITE: &str = "Anthropic's API";
/// Server-side refusal fallbacks: a request the model declines runs again on a model Anthropic picks, in the same call.
const FALLBACK_BETA: &str = "server-side-fallback-2026-07-01";
const PROVIDER: &str = "claude";

/// A client of its own: a model can think for a while before its first words, longer than the app's 30-second read
/// timeout allows.
fn client() -> &'static reqwest::Client {
    static C: OnceLock<reqwest::Client> = OnceLock::new();
    C.get_or_init(|| {
        reqwest::Client::builder()
            .user_agent(crate::user_agent())
            .connect_timeout(Duration::from_secs(15))
            .read_timeout(Duration::from_secs(180))
            .build()
            .unwrap_or_default()
    })
}

/// Checks a key with Anthropic, then saves it.
pub async fn set_key(dir: &Path, key: &str) -> Result<()> {
    let Some(key) = api_keys::shaped(key) else {
        return Err(Error::Invalid("That doesn't look like a Claude API key. Copy the whole key from the Claude Console.".into()));
    };
    let resp = client()
        .get(format!("{BASE}/models?limit=1"))
        .header("x-api-key", key)
        .header("anthropic-version", VERSION)
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .map_err(|e| Error::unreachable(SITE, e.without_url()))?;
    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(Error::Invalid(match classify(status.as_u16(), &body, None).1 {
            Problem::Key => "Anthropic didn't accept that key. Copy it again from the Claude Console.".into(),
            Problem::Other(m) => format!("Anthropic couldn't check the key: {m}"),
            _ => "Anthropic couldn't check the key right now. Try again in a minute.".into(),
        }));
    }
    // a new key's account may have other models
    *listed().lock().unwrap() = None;
    api_keys::save(dir, PROVIDER, key)
}

/// The model names Anthropic last listed for the key, newest first, and when.
fn listed() -> &'static Mutex<Option<(Instant, Vec<String>)>> {
    static L: Mutex<Option<(Instant, Vec<String>)>> = Mutex::new(None);
    &L
}

/// The model to ask for a picked `name`: the newest of a kind ("opus"), or the name itself when it's a whole one.
async fn resolve(key: &str, name: &str) -> std::result::Result<String, Problem> {
    if !KINDS.contains(&name) {
        return Ok(name.to_string());
    }
    let kept = listed().lock().unwrap().clone().filter(|(at, _)| at.elapsed() < LIST_AGE);
    let ids = match kept {
        Some((_, ids)) => ids,
        None => {
            let unreachable = |e: reqwest::Error| Problem::Other(format!("Couldn't reach Anthropic: {}", e.without_url()));
            let resp = client()
                .get(format!("{BASE}/models?limit=1000"))
                .header("x-api-key", key)
                .header("anthropic-version", VERSION)
                .timeout(Duration::from_secs(20))
                .send()
                .await
                .map_err(unreachable)?;
            let code = resp.status().as_u16();
            if !resp.status().is_success() {
                return Err(classify(code, &resp.text().await.unwrap_or_default(), None).1);
            }
            let v: Value = resp.json().await.map_err(unreachable)?;
            let ids: Vec<String> = v.get("data").and_then(Value::as_array).into_iter().flatten().filter_map(|m| Some(m.get("id")?.as_str()?.to_string())).collect();
            *listed().lock().unwrap() = Some((Instant::now(), ids.clone()));
            ids
        }
    };
    newest(&ids, name).ok_or(Problem::Model)
}

/// The newest model of a kind. Anthropic lists the newest first; names with more than a version in them (a preview, a
/// special build) are left out.
fn newest(ids: &[String], kind: &str) -> Option<String> {
    ids.iter()
        .find(|id| {
            let version = id.strip_prefix("claude-").and_then(|r| r.strip_prefix(kind)).and_then(|r| r.strip_prefix('-'));
            version.is_some_and(|v| v.split('-').all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())))
        })
        .cloned()
}

#[derive(Debug)]
enum Problem {
    Key,
    Limit(Option<u64>),
    Busy,
    Model,
    Credit,
    Other(String),
}

/// What an error answer from Anthropic means: {"type":"error","error":{"type","message"}}. `retry`: the retry-after
/// header's seconds.
fn classify(code: u16, body: &str, retry: Option<u64>) -> (&'static str, Problem) {
    let v: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let kind = v.pointer("/error/type").and_then(Value::as_str).unwrap_or("");
    let message = v.pointer("/error/message").and_then(Value::as_str).unwrap_or("").to_string();
    let lower = message.to_lowercase();
    if code == 401 || kind == "authentication_error" {
        ("key", Problem::Key)
    } else if lower.contains("credit balance") || lower.contains("billing") {
        ("credit", Problem::Credit)
    } else if code == 429 || kind == "rate_limit_error" {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        ("limit", Problem::Limit(retry.map(|s| now + s)))
    } else if code == 404 || kind == "not_found_error" {
        ("failed", Problem::Model)
    } else if matches!(code, 500 | 502 | 503 | 504 | 529) || kind == "overloaded_error" || kind == "api_error" {
        ("busy", Problem::Busy)
    } else {
        let m = if message.is_empty() { format!("Anthropic answered {code}") } else { message.chars().take(400).collect() };
        ("failed", Problem::Other(m))
    }
}

fn into_reply(p: Problem) -> Reply {
    match p {
        Problem::Key => Reply::failed("key", "Anthropic didn't accept the Claude key."),
        Problem::Limit(at) => Reply { resets_at: at, ..Reply::failed("limit", "The Claude key hit the rate limit.") },
        Problem::Busy => Reply::failed("busy", "Claude is overloaded right now."),
        Problem::Model => Reply::failed("failed", "Anthropic has no such Claude model for this key."),
        Problem::Credit => Reply::failed("credit", "The Claude key's account has no credit left."),
        Problem::Other(m) => Reply::failed("failed", m),
    }
}

type Emit<'a> = &'a (dyn Fn(&str, bool) + Sync);
type Think<'a> = &'a (dyn Fn(&str) + Sync);

/// Asks Claude with the saved key, with as many of `files` as fit pasted after the request, on the model and thinking
/// level in `opts`. `emit` gets each piece of the answer as it comes, `think` its thinking summaries.
#[allow(clippy::too_many_arguments)]
pub async fn ask(dir: &Path, prompt: &str, system: &str, files: &[JobFile], opts: &Options, run: &Run, emit: Emit<'_>, think: Think<'_>) -> Reply {
    let Some(key) = api_keys::load(dir, PROVIDER) else { return Reply::failed("key", "No Claude key is saved.") };
    let request = crate::ai_files::inlined(prompt, files, crate::chat_cli::paste_budget("claude-api"));
    let model = tokio::select! {
        m = resolve(&key, opts.model().unwrap_or(KINDS[0])) => match m {
            Ok(m) => m,
            Err(p) => return into_reply(p),
        },
        _ = run.until_stopped() => return stopped(String::new()),
    };
    let effort = opts.effort("claude-api");
    // a model may refuse the fallbacks, or adaptive thinking and effort: it's asked again without what it named
    let (mut full, mut fallbacks) = (true, true);
    loop {
        let reply = stream(&key, &model, full, fallbacks, effort, &request, system, run, emit, think).await;
        let said = match &reply {
            Err(Problem::Other(m)) => m.to_lowercase(),
            _ => String::new(),
        };
        if fallbacks && said.contains("fallback") {
            fallbacks = false;
        } else if full && ["thinking", "effort", "output_config"].iter().any(|w| said.contains(w)) {
            full = false;
        } else {
            return reply.unwrap_or_else(into_reply);
        }
    }
}

fn body(model: &str, full: bool, fallbacks: bool, effort: Option<&str>, prompt: &str, system: &str) -> Value {
    let mut body = json!({
        "model": model,
        "max_tokens": 64000,
        "stream": true,
        "system": system,
        "messages": [{ "role": "user", "content": prompt }],
    });
    if full {
        // summaries, so the helper window can show what it's thinking about
        body["thinking"] = json!({ "type": "adaptive", "display": "summarized" });
        if let Some(e) = effort {
            body["output_config"] = json!({ "effort": e });
        }
    }
    if fallbacks {
        body["fallbacks"] = json!("default");
    }
    body
}

/// What the stream said so far besides the answer.
#[derive(Default)]
struct Seen {
    usage: Usage,
    stop: Option<String>,
    /// Why Claude refused, when it did ("cyber").
    category: Option<String>,
}

enum Piece<'a> {
    Text(&'a str),
    Think(&'a str),
    Failed(Problem),
    Nothing,
}

/// One event of the stream, by its "type".
fn read<'a>(v: &'a Value, seen: &mut Seen) -> Piece<'a> {
    let n = |p: &str| v.pointer(p).and_then(Value::as_u64);
    match v.get("type").and_then(Value::as_str).unwrap_or("") {
        "message_start" => {
            seen.usage.model = v.pointer("/message/model").and_then(Value::as_str).map(String::from).or(seen.usage.model.take());
            let fresh = n("/message/usage/input_tokens").unwrap_or(0);
            let read = n("/message/usage/cache_read_input_tokens").unwrap_or(0);
            let written = n("/message/usage/cache_creation_input_tokens").unwrap_or(0);
            seen.usage.input = Some(fresh + read + written);
            seen.usage.cached = Some(read);
            Piece::Nothing
        }
        "content_block_delta" => match v.pointer("/delta/type").and_then(Value::as_str) {
            Some("text_delta") => v.pointer("/delta/text").and_then(Value::as_str).filter(|t| !t.is_empty()).map_or(Piece::Nothing, Piece::Text),
            Some("thinking_delta") => v.pointer("/delta/thinking").and_then(Value::as_str).filter(|t| !t.is_empty()).map_or(Piece::Nothing, Piece::Think),
            _ => Piece::Nothing,
        },
        "message_delta" => {
            if let Some(s) = v.pointer("/delta/stop_reason").and_then(Value::as_str) {
                seen.stop = Some(s.to_string());
            }
            if let Some(c) = v.pointer("/delta/stop_details/category").and_then(Value::as_str) {
                seen.category = Some(c.to_string());
            }
            seen.usage.output = n("/usage/output_tokens").or(seen.usage.output);
            Piece::Nothing
        }
        "error" => {
            let kind = v.pointer("/error/type").and_then(Value::as_str).unwrap_or("");
            let code = match kind {
                "overloaded_error" => 529,
                "rate_limit_error" => 429,
                "authentication_error" => 401,
                "api_error" => 500,
                _ => 400,
            };
            Piece::Failed(classify(code, &v.to_string(), None).1)
        }
        _ => Piece::Nothing,
    }
}

fn stopped(text: String) -> Reply {
    Reply { text, ..Reply::failed("stopped", "Stopped") }
}

/// One streamed request. Err only for an error answer before any text; everything after is in the Reply. `full`: with
/// adaptive thinking and the effort level.
#[allow(clippy::too_many_arguments)]
async fn stream(key: &str, model: &str, full: bool, fallbacks: bool, effort: Option<&str>, prompt: &str, system: &str, run: &Run, emit: Emit<'_>, think: Think<'_>) -> std::result::Result<Reply, Problem> {
    let mut req = client()
        .post(format!("{BASE}/messages"))
        .header("x-api-key", key)
        .header("anthropic-version", VERSION)
        .json(&body(model, full, fallbacks, effort, prompt, system))
        .timeout(TIMEOUT);
    if fallbacks {
        req = req.header("anthropic-beta", FALLBACK_BETA);
    }
    let resp = tokio::select! {
        r = req.send() => r,
        _ = run.until_stopped() => return Ok(stopped(String::new())),
    };
    let resp = match resp {
        Ok(r) => r,
        Err(e) if e.is_timeout() => return Ok(Reply::failed("timeout", "No answer in time.")),
        Err(e) => return Ok(Reply::failed("failed", format!("Couldn't reach Anthropic: {}", e.without_url()))),
    };
    let code = resp.status().as_u16();
    if !resp.status().is_success() {
        let retry = resp.headers().get("retry-after").and_then(|h| h.to_str().ok()).and_then(|s| s.trim().parse::<u64>().ok());
        let body = resp.text().await.unwrap_or_default();
        return Err(classify(code, &body, retry).1);
    }
    emit("", true);
    let mut text = String::new();
    let mut pending: Vec<u8> = Vec::new();
    let mut seen = Seen::default();
    let mut bytes = resp.bytes_stream();
    loop {
        let chunk = tokio::select! {
            c = bytes.next() => c,
            _ = run.until_stopped() => return Ok(stopped(text)),
        };
        let Some(chunk) = chunk else { break };
        let chunk = match chunk {
            Ok(c) => c,
            Err(e) if e.is_timeout() => return Ok(Reply { text, ..Reply::failed("timeout", "No answer in time.") }),
            Err(e) => return Ok(Reply { text, ..Reply::failed("failed", format!("The connection to Anthropic dropped: {}", e.without_url())) }),
        };
        pending.extend_from_slice(&chunk);
        // whole lines only, so a character split between two chunks is never cut
        while let Some(i) = pending.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = pending.drain(..=i).collect();
            let line = String::from_utf8_lossy(&line);
            let Some(data) = line.trim().strip_prefix("data:") else { continue };
            let Ok(v) = serde_json::from_str::<Value>(data.trim()) else { continue };
            match read(&v, &mut seen) {
                Piece::Text(t) => {
                    text.push_str(t);
                    emit(t, false);
                }
                Piece::Think(t) => think(t),
                Piece::Failed(p) => return Ok(Reply { text, ..into_reply(p) }),
                Piece::Nothing => {}
            }
        }
    }
    seen.usage.context = match (seen.usage.input, seen.usage.output) {
        (Some(i), Some(o)) => Some(i + o),
        _ => None,
    };
    let usage = seen.usage;
    if seen.stop.as_deref() == Some("refusal") {
        let why = seen.category.map(|c| format!(" ({c})")).unwrap_or_default();
        return Ok(Reply { text, usage, ..Reply::failed("blocked", format!("Claude refused the request{why}.")) });
    }
    if text.trim().is_empty() {
        return Ok(Reply { usage, ..Reply::failed("failed", "Claude sent no answer.") });
    }
    Ok(Reply { text, usage, ..Default::default() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_anthropics_errors() {
        let bad_key = r#"{"type":"error","error":{"type":"authentication_error","message":"invalid x-api-key"}}"#;
        assert_eq!(classify(401, bad_key, None).0, "key");
        let (kind, p) = classify(429, r#"{"type":"error","error":{"type":"rate_limit_error","message":"Number of requests has exceeded your rate limit"}}"#, Some(30));
        assert_eq!(kind, "limit");
        assert!(matches!(p, Problem::Limit(Some(_))));
        let credit = r#"{"type":"error","error":{"type":"invalid_request_error","message":"Your credit balance is too low to access the Anthropic API. Please go to Plans & Billing to upgrade or purchase credits."}}"#;
        assert_eq!(classify(400, credit, None).0, "credit");
        assert_eq!(classify(529, r#"{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#, None).0, "busy");
        assert!(matches!(classify(404, r#"{"type":"error","error":{"type":"not_found_error","message":"model: claude-x"}}"#, None).1, Problem::Model));
        let (kind, p) = classify(400, r#"{"type":"error","error":{"type":"invalid_request_error","message":"thinking.type.disabled is not supported for this model"}}"#, None);
        assert_eq!(kind, "failed");
        assert!(matches!(p, Problem::Other(m) if m.contains("thinking")));
    }

    #[test]
    fn reads_the_stream() {
        let mut seen = Seen::default();
        let lines = [
            r#"{"type":"message_start","message":{"model":"claude-opus-9-1","usage":{"input_tokens":120,"cache_read_input_tokens":4000,"cache_creation_input_tokens":0,"output_tokens":1}}}"#,
            r#"{"type":"content_block_start","index":0,"content_block":{"type":"thinking","thinking":""}}"#,
            r#"{"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"Which mods are Ellen's?"}}"#,
            r#"{"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"Ellen - Maid Outfit"}}"#,
            r#"{"type":"ping"}"#,
            r#"{"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":42}}"#,
        ];
        let (mut text, mut thought) = (String::new(), String::new());
        for l in lines {
            let v: Value = serde_json::from_str(l).unwrap();
            match read(&v, &mut seen) {
                Piece::Text(t) => text.push_str(t),
                Piece::Think(t) => thought.push_str(t),
                Piece::Failed(p) => panic!("unexpected {p:?}"),
                Piece::Nothing => {}
            }
        }
        assert_eq!(text, "Ellen - Maid Outfit");
        assert_eq!(thought, "Which mods are Ellen's?");
        assert_eq!(seen.usage.model.as_deref(), Some("claude-opus-9-1"));
        assert_eq!(seen.usage.input, Some(4120));
        assert_eq!(seen.usage.cached, Some(4000));
        assert_eq!(seen.usage.output, Some(42));
        assert_eq!(seen.stop.as_deref(), Some("end_turn"));

        let v: Value = serde_json::from_str(r#"{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#).unwrap();
        assert!(matches!(read(&v, &mut seen), Piece::Failed(Problem::Busy)));
        let v: Value = serde_json::from_str(r#"{"type":"message_delta","delta":{"stop_reason":"refusal","stop_details":{"type":"refusal","category":"cyber"}},"usage":{"output_tokens":3}}"#).unwrap();
        read(&v, &mut seen);
        assert_eq!(seen.category.as_deref(), Some("cyber"));
    }

    #[test]
    fn asks_plainly_when_options_are_off() {
        let full = body("m", true, true, Some("high"), "Rename these", "rules");
        assert_eq!(full["thinking"]["type"], "adaptive");
        assert_eq!(full["output_config"]["effort"], "high");
        assert_eq!(full["fallbacks"], "default");
        let no_fallbacks = body("m", true, false, Some("high"), "p", "s");
        assert!(no_fallbacks.get("fallbacks").is_none() && no_fallbacks.get("thinking").is_some());
        let plain = body("m", false, false, Some("high"), "p", "s");
        assert!(plain.get("thinking").is_none() && plain.get("output_config").is_none() && plain.get("fallbacks").is_none());
    }

    #[test]
    fn takes_the_newest_model_of_a_kind() {
        // as Anthropic lists them, newest first
        let ids: Vec<String> = ["claude-opus-9-2-preview", "claude-sonnet-9-1", "claude-opus-9-1", "claude-fable-9", "claude-opus-9", "claude-haiku-8-20990101", "claude-8-opus-20980101"].map(String::from).to_vec();
        assert_eq!(newest(&ids, "opus").as_deref(), Some("claude-opus-9-1"));
        assert_eq!(newest(&ids, "sonnet").as_deref(), Some("claude-sonnet-9-1"));
        assert_eq!(newest(&ids, "fable").as_deref(), Some("claude-fable-9"));
        assert_eq!(newest(&ids, "haiku").as_deref(), Some("claude-haiku-8-20990101"));
        assert_eq!(newest(&ids[..1], "opus"), None);
    }
}
