//! Asks OpenAI's models over its API with the user's own key from the OpenAI dashboard, for people without a chat CLI.
//! OpenAI bills that key's account per token, and nothing goes through a server of ours. The key is kept with the other
//! providers' keys (`api_keys`) and is sent in a header, never in an address. One streamed request to the Responses
//! API brings the answer back like a CLI's (`chat_cli::Reply`), with summaries of the model's reasoning and token
//! counts. The user may pick the model and how hard it thinks. A kind of model ("terra") means the newest one of it,
//! read from OpenAI's list, so no version is written here. Owner: SETTINGS/AI area.

use crate::ai_files::JobFile;
use crate::chat_cli::{Options, Reply, Run, Usage, TIMEOUT};
use crate::{api_keys, Error, Result};
use futures_util::StreamExt;
use serde_json::{json, Map, Value};
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const BASE: &str = "https://api.openai.com/v1";
/// The kinds of model to use when none is picked, best fit first: Terra is fast, writes well and costs little per token,
/// for names, tags and themes. The choice (src/lib/ai.ts MODELS) offers the first three.
const KINDS: [&str; 4] = ["terra", "luna", "sol", "mini"];
/// How long the model list is kept before it's read again, so a new model is picked up while the app stays open.
const LIST_AGE: Duration = Duration::from_secs(6 * 60 * 60);
const SITE: &str = "OpenAI's API";
/// The name the key is saved under.
const PROVIDER: &str = "openai";
/// The name `chat_cli` knows its options and paste budget by.
const TOOL: &str = "openai-api";

/// A client of its own: a model can reason for a while before its first words, longer than the app's 30-second read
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

/// Checks a key with OpenAI, then saves it.
pub async fn set_key(dir: &Path, key: &str) -> Result<()> {
    let Some(key) = api_keys::shaped(key) else {
        return Err(Error::Invalid("That doesn't look like an OpenAI key. Copy the whole key from the OpenAI dashboard.".into()));
    };
    // listing the models costs nothing and needs no credit
    let resp = client()
        .get(format!("{BASE}/models"))
        .bearer_auth(key)
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .map_err(|e| Error::unreachable(SITE, e.without_url()))?;
    let code = resp.status().as_u16();
    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        // a restricted key may be kept from listing models and still be allowed to ask
        let lower = body.to_lowercase();
        let restricted = code == 403 && (lower.contains("missing scopes") || lower.contains("insufficient permissions"));
        if !restricted {
            return Err(Error::Invalid(match classify(code, &body).1 {
                Problem::Key => "OpenAI didn't accept that key. Copy it again from the OpenAI dashboard.".into(),
                Problem::Other(m) => format!("OpenAI couldn't check the key: {m}"),
                _ => "OpenAI couldn't check the key right now. Try again in a minute.".into(),
            }));
        }
    }
    // a new key may belong to another organization, with other models and permissions
    *listed().lock().unwrap() = None;
    refused().lock().unwrap().clear();
    api_keys::save(dir, PROVIDER, key)
}

enum Problem {
    Key,
    Limit(Option<u64>),
    /// No credit left, or a spend limit reached: OpenAI's words for which.
    Credit(String),
    Busy,
    Model,
    Blocked(String),
    /// The model or the organization can't have a reasoning summary, the reasoning options asked for, or a streamed
    /// answer. The request is sent again without it.
    Summary(String),
    Effort(String),
    Stream(String),
    Other(String),
}

/// Error codes and types that mean the account can't pay for the request.
const BILLING: [&str; 6] = [
    "insufficient_quota",
    "credit_balance_exhausted",
    "billing_hard_limit_reached",
    "billing_not_active",
    "organization_spend_limit_exceeded",
    "project_spend_limit_exceeded",
];

/// What an error answer from OpenAI means: {"error":{"message","type","param","code"}}.
fn classify(code: u16, body: &str) -> (&'static str, Problem) {
    classify_value(code, &serde_json::from_str(body).unwrap_or(Value::Null))
}

/// The same for an error already read. An error in the stream has the same fields, sometimes at the top level, and
/// no HTTP status (`code` 0).
fn classify_value(code: u16, v: &Value) -> (&'static str, Problem) {
    let e = v.get("error").filter(|e| e.is_object()).unwrap_or(v);
    let field = |k: &str| e.get(k).and_then(Value::as_str).unwrap_or("");
    let (message, kind, id, param) = (clip(field("message")), field("type"), field("code"), field("param"));
    let lower = message.to_lowercase();
    let said = if !message.is_empty() {
        message.clone()
    } else if code > 0 {
        format!("OpenAI answered {code}")
    } else {
        "OpenAI stopped with an error.".into()
    };
    // a rate limit message may mention billing too ("You can increase your rate limit by adding a payment method")
    let rate = kind == "rate_limit_error" || matches!(id, "rate_limit_exceeded" | "slow_down");
    let billing = BILLING.contains(&id) || BILLING.contains(&kind) || (!rate && matches!(code, 0 | 402 | 429) && (lower.contains("current quota") || lower.contains("credits")));
    if code == 401 || id == "invalid_api_key" {
        ("key", Problem::Key)
    } else if billing {
        ("credit", Problem::Credit(message))
    } else if code == 429 || rate || id.contains("limit") {
        ("limit", Problem::Limit(wait_in(&lower).map(after)))
    } else if code == 404 || id == "model_not_found" {
        ("failed", Problem::Model)
    } else if matches!(code, 500 | 502 | 503 | 504) || (code == 0 && (kind == "server_error" || matches!(id, "server_error" | "server_is_overloaded" | "service_unavailable_error"))) {
        ("busy", Problem::Busy)
    } else if matches!(id, "invalid_prompt" | "content_filter" | "content_policy_violation") {
        ("blocked", Problem::Blocked(said))
    } else if param == "stream" || lower.contains("verified to stream") {
        // some models stream only for organizations OpenAI has verified
        ("failed", Problem::Stream(said))
    } else if param == "reasoning.summary" || (lower.contains("reasoning") && lower.contains("summar")) {
        // the same goes for reasoning summaries
        ("failed", Problem::Summary(said))
    } else if param.starts_with("reasoning") || lower.contains("reasoning") {
        ("failed", Problem::Effort(said))
    } else {
        ("failed", Problem::Other(said))
    }
}

fn clip(s: &str) -> String {
    s.trim().chars().take(400).collect()
}

/// Unix seconds `secs` from now.
fn after(secs: f64) -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    now + secs.max(0.0).ceil() as u64
}

/// The wait in a rate limit message: "... Please try again in 1.5s. ..."
fn wait_in(message: &str) -> Option<f64> {
    let rest = message.split("try again in ").nth(1)?;
    seconds(rest.split_whitespace().next()?.trim_end_matches(['.', ',']))
}

/// Seconds in a wait OpenAI writes like "1.5s", "120ms" or "6m0s".
fn seconds(s: &str) -> Option<f64> {
    let (mut total, mut number, mut any) = (0.0, String::new(), false);
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_ascii_digit() || c == '.' {
            number.push(c);
            continue;
        }
        let n: f64 = number.parse().ok()?;
        number.clear();
        total += match c {
            'h' => n * 3600.0,
            'm' if chars.peek() == Some(&'s') => {
                chars.next();
                n / 1000.0
            }
            'm' => n * 60.0,
            's' => n,
            _ => return None,
        };
        any = true;
    }
    (any && number.is_empty()).then_some(total)
}

/// When a rate limit lifts, from the headers that come with a 429.
fn retry_after(headers: &reqwest::header::HeaderMap) -> Option<u64> {
    let n = |k: &str| headers.get(k)?.to_str().ok()?.trim().parse::<f64>().ok().filter(|s| s.is_finite());
    n("retry-after-ms").map(|ms| ms / 1000.0).or_else(|| n("retry-after")).map(after)
}

/// The model names OpenAI last listed for the key, and when.
fn listed() -> &'static Mutex<Option<(Instant, Vec<String>)>> {
    static L: Mutex<Option<(Instant, Vec<String>)>> = Mutex::new(None);
    &L
}

/// The models the key can use.
async fn list_models(key: &str) -> std::result::Result<Vec<String>, Problem> {
    if let Some((at, ids)) = listed().lock().unwrap().clone() {
        if at.elapsed() < LIST_AGE {
            return Ok(ids);
        }
    }
    let unreachable = |e: reqwest::Error| Problem::Other(format!("Couldn't reach OpenAI: {}", e.without_url()));
    let resp = client().get(format!("{BASE}/models")).bearer_auth(key).timeout(Duration::from_secs(20)).send().await.map_err(unreachable)?;
    let code = resp.status().as_u16();
    if code == 403 {
        // a restricted key (`set_key`)
        return Err(Problem::Other("This key isn't allowed to list OpenAI's models. Pick Other model and type a model's name.".into()));
    }
    if !resp.status().is_success() {
        return Err(classify(code, &resp.text().await.unwrap_or_default()).1);
    }
    let v: Value = resp.json().await.map_err(unreachable)?;
    let ids: Vec<String> = items(&v, "data").filter_map(|m| Some(m.get("id")?.as_str()?.to_string())).collect();
    *listed().lock().unwrap() = Some((Instant::now(), ids.clone()));
    Ok(ids)
}

/// The newest plain model of the first of `kinds` there is: the highest version of "gpt-<version>-terra". Dated snapshots
/// and other kinds of model are left out.
fn pick_model(ids: &[String], kinds: &[&str]) -> Option<String> {
    ids.iter()
        .filter_map(|id| {
            let (version, kind) = id.strip_prefix("gpt-")?.split_once('-')?;
            let rank = kinds.iter().position(|k| *k == kind)?;
            let version: Vec<u32> = version.split('.').map(|n| n.parse().ok()).collect::<Option<_>>()?;
            Some((std::cmp::Reverse(rank), version, id))
        })
        .max()
        .map(|(_, _, id)| id.clone())
}

/// What a model wouldn't do for this key: give a reasoning summary or stream its answer. OpenAI keeps both from
/// organizations it hasn't verified on some models. Remembered so each request doesn't ask again.
#[derive(Clone, Copy, Default)]
struct Refused {
    summary: bool,
    stream: bool,
}

fn refused() -> &'static Mutex<Vec<(String, Refused)>> {
    static R: Mutex<Vec<(String, Refused)>> = Mutex::new(Vec::new());
    &R
}

fn remember(model: &str, no: Refused) {
    let mut list = refused().lock().unwrap();
    list.retain(|(m, _)| m != model);
    list.push((model.to_string(), no));
}

type Emit<'a> = &'a (dyn Fn(&str, bool) + Sync);
type Think<'a> = &'a (dyn Fn(&str) + Sync);

/// Asks OpenAI with the saved key, with as many of `files` as fit pasted after the request, on the model and effort
/// level in `opts` (the newest Terra by default). `emit` gets each piece of the answer as it comes, `think` the summaries of
/// the model's reasoning.
#[allow(clippy::too_many_arguments)]
pub async fn ask(dir: &Path, prompt: &str, system: &str, files: &[JobFile], opts: &Options, run: &Run, emit: Emit<'_>, think: Think<'_>) -> Reply {
    let Some(key) = api_keys::load(dir, PROVIDER) else { return Reply::failed("key", "No OpenAI key is saved.") };
    let request = crate::ai_files::inlined(prompt, files, crate::chat_cli::paste_budget(TOOL));
    let prompt = request.as_str();
    let effort = opts.effort(TOOL);
    let picked = opts.model();
    // a whole model name is asked as it is: if OpenAI doesn't have it, they hear so
    if let Some(m) = picked.filter(|m| !KINDS.contains(m)) {
        return ask_model(&key, m, effort, prompt, system, run, emit, think).await.unwrap_or_else(into_reply);
    }
    let one = picked.map(|m| [m]);
    let kinds: &[&str] = one.as_ref().map_or(&KINDS, |k| k);
    let mut ids = tokio::select! {
        l = list_models(&key) => match l {
            Ok(ids) => ids,
            Err(p) => return into_reply(p),
        },
        _ = run.until_stopped() => return Reply::failed("stopped", "Stopped"),
    };
    // a listed model may still be closed to this key's project: the next one is asked, and the list forgets it
    while let Some(model) = pick_model(&ids, kinds) {
        let reply = ask_model(&key, &model, effort, prompt, system, run, emit, think).await;
        if !matches!(reply, Err(Problem::Model)) {
            return reply.unwrap_or_else(into_reply);
        }
        ids.retain(|id| *id != model);
        if let Some((_, kept)) = listed().lock().unwrap().as_mut() {
            kept.retain(|id| *id != model);
        }
    }
    Reply::failed("failed", "OpenAI has no model this key can use.")
}

/// One model, asked again in a plainer way when it refuses a reasoning summary, the reasoning options or streaming.
#[allow(clippy::too_many_arguments)]
async fn ask_model(key: &str, model: &str, effort: Option<&str>, prompt: &str, system: &str, run: &Run, emit: Emit<'_>, think: Think<'_>) -> std::result::Result<Reply, Problem> {
    let known = refused().lock().unwrap().iter().find(|(m, _)| m == model).map(|(_, r)| *r);
    let mut no = known.unwrap_or_default();
    let mut plain = false;
    loop {
        let body = body(model, system, prompt, if plain { None } else { effort }, !plain && !no.summary, !no.stream);
        let r = post(key, &body, run, emit, think).await;
        match &r {
            Err(Problem::Stream(_)) if !no.stream => no.stream = true,
            Err(Problem::Summary(_)) if !no.summary && !plain => no.summary = true,
            // the model takes no reasoning options, or not this effort level: it reasons as it does by default
            Err(Problem::Summary(_) | Problem::Effort(_)) if !plain => plain = true,
            _ => return r,
        }
        remember(model, no);
    }
}

/// The request: the rules as instructions and the request as input, with reasoning options when there are any.
fn body(model: &str, system: &str, prompt: &str, effort: Option<&str>, summary: bool, stream: bool) -> Value {
    let mut body = json!({
        "model": model,
        "input": prompt,
        "stream": stream,
        // each request stands alone, so OpenAI needn't keep it for a later one
        "store": false,
    });
    if !system.is_empty() {
        body["instructions"] = json!(system);
    }
    let mut reasoning = Map::new();
    if let Some(e) = effort {
        reasoning.insert("effort".into(), json!(e));
    }
    // with no reasoning there is nothing to sum up
    if summary && effort != Some("none") {
        reasoning.insert("summary".into(), json!("auto"));
    }
    if !reasoning.is_empty() {
        body["reasoning"] = Value::Object(reasoning);
    }
    body
}

fn into_reply(p: Problem) -> Reply {
    match p {
        Problem::Key => Reply::failed("key", "OpenAI didn't accept the key."),
        Problem::Limit(at) => Reply { resets_at: at, ..Reply::failed("limit", "OpenAI's rate limit is reached for now.") },
        Problem::Credit(m) if m.is_empty() => Reply::failed("credit", "The OpenAI account has no credit left."),
        Problem::Credit(m) => Reply::failed("credit", m),
        Problem::Busy => Reply::failed("busy", "OpenAI is overloaded right now."),
        Problem::Model => Reply::failed("failed", "OpenAI has no such model, or this key can't use it."),
        Problem::Blocked(m) => Reply::failed("blocked", m),
        Problem::Summary(m) | Problem::Effort(m) | Problem::Stream(m) | Problem::Other(m) => Reply::failed("failed", m),
    }
}

fn stopped(text: String) -> Reply {
    Reply { text, ..Reply::failed("stopped", "Stopped") }
}

/// One request. Err only for an error answer before any text; everything after is in the Reply.
async fn post(key: &str, body: &Value, run: &Run, emit: Emit<'_>, think: Think<'_>) -> std::result::Result<Reply, Problem> {
    let send = client().post(format!("{BASE}/responses")).bearer_auth(key).json(body).timeout(TIMEOUT).send();
    let resp = tokio::select! {
        r = send => r,
        _ = run.until_stopped() => return Ok(stopped(String::new())),
    };
    let resp = match resp {
        Ok(r) => r,
        Err(e) if e.is_timeout() => return Ok(Reply::failed("timeout", "No answer in time.")),
        Err(e) => return Ok(Reply::failed("failed", format!("Couldn't reach OpenAI: {}", e.without_url()))),
    };
    let code = resp.status().as_u16();
    if !resp.status().is_success() {
        let wait = retry_after(resp.headers());
        let body = resp.text().await.unwrap_or_default();
        return Err(match classify(code, &body).1 {
            Problem::Limit(at) => Problem::Limit(wait.or(at)),
            p => p,
        });
    }
    emit("", true);
    if !body["stream"].as_bool().unwrap_or(true) {
        return Ok(whole(resp, run, emit, think).await);
    }
    let mut text = String::new();
    let mut refusal = String::new();
    let mut thought = false;
    let mut end: Option<(Usage, Option<String>)> = None;
    let mut pending: Vec<u8> = Vec::new();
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
            Err(e) => return Ok(Reply { text, ..Reply::failed("failed", format!("The connection to OpenAI dropped: {}", e.without_url())) }),
        };
        pending.extend_from_slice(&chunk);
        // whole lines only, so a character split between two chunks is never cut
        while let Some(i) = pending.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = pending.drain(..=i).collect();
            let line = String::from_utf8_lossy(&line);
            let Some(data) = line.trim().strip_prefix("data:") else { continue };
            match event(data.trim()) {
                Event::Text(t) => {
                    text.push_str(&t);
                    emit(&t, false);
                }
                Event::Think(t) => {
                    think(&t);
                    thought = true;
                }
                // each part of a summary is a paragraph of its own
                Event::Part if thought => think("\n\n"),
                Event::Refusal(t) => refusal.push_str(&t),
                Event::Done(usage, cut) => end = Some((usage, cut)),
                Event::Failed(p) => return Ok(Reply { text, ..into_reply(p) }),
                _ => {}
            }
        }
    }
    let Some((usage, cut)) = end else {
        // the stream ended without saying the answer was done
        let why = if text.is_empty() { "OpenAI sent no answer." } else { "The answer from OpenAI broke off." };
        return Ok(Reply { text, ..Reply::failed("failed", why) });
    };
    Ok(finish(Answer { text, refusal, cut, usage, ..Default::default() }))
}

/// A request that wasn't streamed: the whole answer at once.
async fn whole(resp: reqwest::Response, run: &Run, emit: Emit<'_>, think: Think<'_>) -> Reply {
    let v = tokio::select! {
        v = resp.json::<Value>() => v,
        _ = run.until_stopped() => return stopped(String::new()),
    };
    let v = match v {
        Ok(v) => v,
        Err(e) if e.is_timeout() => return Reply::failed("timeout", "No answer in time."),
        Err(e) => return Reply::failed("failed", format!("Couldn't read OpenAI's answer: {}", e.without_url())),
    };
    if let Some(e) = v.get("error").filter(|e| e.is_object()) {
        return into_reply(classify_value(0, e).1);
    }
    let a = read_response(&v);
    if !a.thinking.is_empty() {
        think(&a.thinking);
    }
    if !a.text.is_empty() {
        emit(&a.text, false);
    }
    finish(a)
}

/// What one event of the stream says, from its data line.
enum Event {
    Text(String),
    Think(String),
    /// A new part of a reasoning summary starts.
    Part,
    Refusal(String),
    /// The answer is over: what it used, and why it stopped short if it did.
    Done(Usage, Option<String>),
    Failed(Problem),
    Other,
}

fn event(data: &str) -> Event {
    let Ok(v) = serde_json::from_str::<Value>(data) else { return Event::Other };
    let delta = || v.get("delta").and_then(Value::as_str).filter(|d| !d.is_empty()).map(String::from);
    match v.get("type").and_then(Value::as_str).unwrap_or("") {
        "response.output_text.delta" => delta().map_or(Event::Other, Event::Text),
        "response.reasoning_summary_text.delta" | "response.reasoning_text.delta" => delta().map_or(Event::Other, Event::Think),
        "response.reasoning_summary_part.added" => Event::Part,
        "response.refusal.delta" => delta().map_or(Event::Other, Event::Refusal),
        "response.completed" | "response.incomplete" => {
            let a = read_response(&v["response"]);
            Event::Done(a.usage, a.cut)
        }
        "response.failed" => Event::Failed(classify_value(0, &v["response"]["error"]).1),
        "error" => Event::Failed(classify_value(0, &v).1),
        _ => Event::Other,
    }
}

/// A whole response, as a request that wasn't streamed gets it and the stream's last event carries it.
#[derive(Default)]
struct Answer {
    text: String,
    thinking: String,
    refusal: String,
    /// Why it stopped short, when it did: "content_filter" or "max_output_tokens".
    cut: Option<String>,
    usage: Usage,
}

fn items<'a>(v: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    v.get(key).and_then(Value::as_array).into_iter().flatten()
}

fn read_response(r: &Value) -> Answer {
    let n = |p: &str| r.get("usage").and_then(|u| u.pointer(p)).and_then(Value::as_u64);
    let mut a = Answer {
        cut: r.pointer("/incomplete_details/reason").and_then(Value::as_str).map(String::from),
        usage: Usage {
            model: r.get("model").and_then(Value::as_str).map(String::from),
            input: n("/input_tokens"),
            cached: n("/input_tokens_details/cached_tokens"),
            // reasoning tokens are counted in the output already
            output: n("/output_tokens"),
            thinking: n("/output_tokens_details/reasoning_tokens"),
            context: n("/total_tokens"),
            ..Default::default()
        },
        ..Default::default()
    };
    let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    for item in items(r, "output") {
        match item.get("type").and_then(Value::as_str) {
            Some("reasoning") => {
                for part in items(item, "summary") {
                    let t = text(part, "text");
                    if !t.is_empty() && !a.thinking.is_empty() {
                        a.thinking.push_str("\n\n");
                    }
                    a.thinking.push_str(&t);
                }
            }
            Some("message") => {
                for part in items(item, "content") {
                    match part.get("type").and_then(Value::as_str) {
                        Some("output_text") => a.text.push_str(&text(part, "text")),
                        Some("refusal") => a.refusal.push_str(&text(part, "refusal")),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    a
}

/// The Reply for a finished answer: its text, or why there is none.
fn finish(a: Answer) -> Reply {
    if !a.text.trim().is_empty() {
        return Reply { text: a.text, usage: a.usage, ..Default::default() };
    }
    let refusal = a.refusal.trim();
    let r = if !refusal.is_empty() {
        Reply::failed("blocked", format!("OpenAI refused the request: {}", clip(refusal)))
    } else if a.cut.as_deref() == Some("content_filter") {
        Reply::failed("blocked", "OpenAI's content filter stopped the answer.")
    } else {
        Reply::failed("failed", "OpenAI sent no answer.")
    };
    Reply { usage: a.usage, ..r }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_openais_errors() {
        let bad_key = r#"{"error":{"message":"Incorrect API key provided: sk-proj-****abcd. You can find your API key at https://platform.openai.com/account/api-keys.","type":"invalid_request_error","param":null,"code":"invalid_api_key"}}"#;
        assert_eq!(classify(401, bad_key).0, "key");
        let limit = r#"{"error":{"message":"Rate limit reached for gpt-9.1-terra in organization org-abc on tokens per min (TPM): Limit 30000, Used 29500, Requested 1200. Please try again in 1.4s. Visit https://platform.openai.com/account/rate-limits to learn more. You can increase your rate limit by adding a payment method to your account at https://platform.openai.com/account/billing.","type":"tokens","param":null,"code":"rate_limit_exceeded"}}"#;
        let (kind, p) = classify(429, limit);
        assert_eq!(kind, "limit");
        assert!(matches!(p, Problem::Limit(Some(_))));
        // a new key with no credit on the account
        let quota = r#"{"error":{"message":"You exceeded your current quota, please check your plan and billing details.","type":"insufficient_quota","param":null,"code":"insufficient_quota"}}"#;
        let (kind, p) = classify(429, quota);
        assert_eq!(kind, "credit");
        assert!(matches!(p, Problem::Credit(m) if m.contains("quota")));
        assert_eq!(classify(429, r#"{"error":{"message":"Your organization has no prepaid credits remaining.","code":"credit_balance_exhausted"}}"#).0, "credit");
        assert_eq!(classify(500, r#"{"error":{"message":"The server had an error while processing your request.","type":"server_error","param":null,"code":null}}"#).0, "busy");
        assert_eq!(classify(503, "").0, "busy");
        let unknown = r#"{"error":{"message":"The model `gpt-9-nova` does not exist or you do not have access to it.","type":"invalid_request_error","param":null,"code":"model_not_found"}}"#;
        assert!(matches!(classify(404, unknown).1, Problem::Model));
        assert!(matches!(classify(400, unknown).1, Problem::Model));
        let (kind, p) = classify(403, r#"{"error":{"message":"Country, region, or territory not supported","type":"request_forbidden","param":null,"code":"unsupported_country_region_territory"}}"#);
        assert_eq!(kind, "failed");
        assert!(matches!(p, Problem::Other(m) if m.contains("Country")));
        assert_eq!(classify(400, r#"{"error":{"message":"Invalid prompt: your prompt was flagged as potentially violating our usage policy.","code":"invalid_prompt"}}"#).0, "blocked");
    }

    #[test]
    fn knows_what_to_drop_and_ask_again() {
        let summary = r#"{"error":{"message":"Your organization must be verified to generate reasoning summaries.","type":"invalid_request_error","param":"reasoning.summary","code":"unsupported_value"}}"#;
        assert!(matches!(classify(400, summary).1, Problem::Summary(_)));
        let effort = r#"{"error":{"message":"Unsupported value: 'reasoning.effort' does not support 'none' with this model.","type":"invalid_request_error","param":"reasoning.effort","code":"unsupported_value"}}"#;
        assert!(matches!(classify(400, effort).1, Problem::Effort(_)));
        let stream = r#"{"error":{"message":"Your organization must be verified to stream this model.","type":"invalid_request_error","param":"stream","code":"unsupported_value"}}"#;
        assert!(matches!(classify(400, stream).1, Problem::Stream(_)));
    }

    #[test]
    fn reads_waits() {
        assert_eq!(seconds("1.5s"), Some(1.5));
        assert_eq!(seconds("120ms"), Some(0.12));
        assert_eq!(seconds("6m0s"), Some(360.0));
        assert_eq!(seconds("1h2m3s"), Some(3723.0));
        assert_eq!(seconds("soon"), None);
        assert_eq!(wait_in("please try again in 20ms. visit the docs"), Some(0.02));
    }

    #[test]
    fn reads_the_stream() {
        let e = event(r#"{"type":"response.output_text.delta","item_id":"msg_1","output_index":1,"content_index":0,"delta":"Hello","sequence_number":7}"#);
        assert!(matches!(e, Event::Text(t) if t == "Hello"));
        let e = event(r#"{"type":"response.reasoning_summary_text.delta","item_id":"rs_1","output_index":0,"summary_index":0,"delta":"**Reading the names**","sequence_number":3}"#);
        assert!(matches!(e, Event::Think(t) if t == "**Reading the names**"));
        assert!(matches!(event(r#"{"type":"response.reasoning_summary_part.added","item_id":"rs_1","output_index":0,"summary_index":1,"part":{"type":"summary_text","text":""}}"#), Event::Part));
        assert!(matches!(event(r#"{"type":"response.refusal.delta","delta":"I can't help with that."}"#), Event::Refusal(_)));
        assert!(matches!(event(r#"{"type":"response.output_text.delta","delta":""}"#), Event::Other));
        assert!(matches!(event(r#"{"type":"response.created","response":{"id":"resp_1","status":"in_progress"}}"#), Event::Other));
        assert!(matches!(event("[DONE]"), Event::Other));

        let done = r#"{"type":"response.completed","response":{"id":"resp_1","status":"completed","model":"gpt-9.1-terra","usage":{"input_tokens":1200,"input_tokens_details":{"cached_tokens":1024},"output_tokens":300,"output_tokens_details":{"reasoning_tokens":128},"total_tokens":1500}}}"#;
        let Event::Done(u, cut) = event(done) else { panic!("not done") };
        assert_eq!((u.model.as_deref(), u.input, u.cached, u.output, u.thinking, u.context), (Some("gpt-9.1-terra"), Some(1200), Some(1024), Some(300), Some(128), Some(1500)));
        assert_eq!(cut, None);
        let cut = event(r#"{"type":"response.incomplete","response":{"status":"incomplete","incomplete_details":{"reason":"content_filter"}}}"#);
        assert!(matches!(cut, Event::Done(_, Some(r)) if r == "content_filter"));

        let failed = event(r#"{"type":"response.failed","response":{"status":"failed","error":{"code":"server_error","message":"The server had an error."}}}"#);
        assert!(matches!(failed, Event::Failed(Problem::Busy)));
        let no_credit = event(r#"{"type":"error","code":"insufficient_quota","message":"You exceeded your current quota.","param":null,"sequence_number":1}"#);
        assert!(matches!(no_credit, Event::Failed(Problem::Credit(_))));
        let limited = event(r#"{"type":"error","error":{"type":"rate_limit_error","code":"rate_limit_exceeded","message":"Rate limit reached. Please try again in 2s."}}"#);
        assert!(matches!(limited, Event::Failed(Problem::Limit(Some(_)))));
    }

    #[test]
    fn reads_a_whole_response() {
        let r: Value = serde_json::from_str(r#"{"model":"gpt-9.1-terra","status":"completed","output":[
            {"type":"reasoning","id":"rs_1","summary":[{"type":"summary_text","text":"First"},{"type":"summary_text","text":"Second"}]},
            {"type":"message","id":"msg_1","role":"assistant","content":[{"type":"output_text","text":"Kafka (Summer)","annotations":[]}]}
        ],"usage":{"input_tokens":50,"output_tokens":20,"output_tokens_details":{"reasoning_tokens":12},"total_tokens":70}}"#)
        .unwrap();
        let a = read_response(&r);
        assert_eq!((a.text.as_str(), a.thinking.as_str()), ("Kafka (Summer)", "First\n\nSecond"));
        assert_eq!((a.usage.input, a.usage.thinking), (Some(50), Some(12)));
        let reply = finish(a);
        assert!(reply.problem.is_none());

        let refused = finish(Answer { refusal: "I can't help with that.".into(), ..Default::default() });
        assert_eq!(refused.problem, Some("blocked"));
        assert_eq!(finish(Answer { cut: Some("content_filter".into()), ..Default::default() }).problem, Some("blocked"));
        assert_eq!(finish(Answer::default()).problem, Some("failed"));
    }

    #[test]
    fn asks_for_reasoning_only_when_it_can() {
        let b = body("gpt-9.1-terra", "Rules", "Rename these", Some("low"), true, true);
        assert_eq!(b["reasoning"], json!({ "effort": "low", "summary": "auto" }));
        assert_eq!((b["instructions"].as_str(), b["input"].as_str(), b["store"].as_bool()), (Some("Rules"), Some("Rename these"), Some(false)));
        assert_eq!(body("m", "", "p", None, true, true)["reasoning"], json!({ "summary": "auto" }));
        assert_eq!(body("m", "", "p", Some("none"), true, true)["reasoning"], json!({ "effort": "none" }));
        let plain = body("m", "", "p", None, false, false);
        assert!(plain.get("reasoning").is_none() && plain.get("instructions").is_none());
        assert_eq!(plain["stream"], json!(false));
    }

    #[test]
    fn picks_a_model_the_key_has() {
        let pick = |ids: &[&str], kinds: &[&str]| pick_model(&ids.iter().map(|s| s.to_string()).collect::<Vec<_>>(), kinds);
        let ids = ["gpt-9.2-sol", "gpt-8.6-terra", "gpt-9.1-terra-2099-10-14", "gpt-9.1-terra", "gpt-9-luna", "gpt-4o-mini", "dall-e-3"];
        assert_eq!(pick(&ids, &KINDS).as_deref(), Some("gpt-9.1-terra"));
        assert_eq!(pick(&ids, &["sol"]).as_deref(), Some("gpt-9.2-sol"));
        assert_eq!(pick(&["gpt-9.10-luna", "gpt-9.9-luna"], &["luna"]).as_deref(), Some("gpt-9.10-luna"));
        assert_eq!(pick(&["gpt-9.2-sol", "gpt-9-luna", "gpt-8.4-mini"], &KINDS).as_deref(), Some("gpt-9-luna"));
        assert_eq!(pick(&["gpt-9-luna"], &["sol"]), None);
        assert_eq!(pick(&["dall-e-3", "whisper-1"], &KINDS), None);
    }
}
