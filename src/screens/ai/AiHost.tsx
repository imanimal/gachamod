// The AI helper, opened by lib/ai.ts askAi() and mounted once by the app shell. Three steps in one window: say what
// you want (and see exactly what gets shared), get the answer, apply it with Undo. When the picked chatbot's CLI is on
// this PC (Claude Code for Claude), or Gemini has a free key, the helper asks it and the answer streams in; with a
// website it copies the prompt, opens the site and the user pastes the answer back. Also the one-time suggestion card
// after setup. Under the answer, what the run did: the files it read (some at the same time), its thinking, the model
// and the tokens it used. Hidden completely while AI is off, but for making an extension: then the window has no chatbot
// in it, only the prompt to copy and the answer to paste (`byHand`). Owner: SETTINGS/AI area.
import { useEffect, useMemo, useRef, useState, type RefObject } from "react";
import { dialogs, errorText, settings, shell } from "../../lib/api";
import { CLI_NAME, KEYS, aiClaudeCodePref, aiCliPref, aiIntroPref, allowedClis, aiRunPref, aiShowPref, askCli, botOrder, botTool, chatbotLink, chatbotOf, chatbotPref, chatbotTip, cliProblem, cliSignIn, foundCli, foundClis, installedChatbots, isKeyTool, keyOf, keyUnreadable, pickBot, runOpts, runOptsText, useAiKeys, useAiShow, type AiTask, type AppTool, type ChatbotId, type CliId, type CliReply, type CliStatus, type CliUsage } from "../../lib/ai";
import { seconds } from "../../lib/activity";
import { PermSections } from "../extensions/AskExtension";
import { RunOptions } from "./RunOptions";
import { placeFor } from "../../lib/places";
import { ApiKey } from "./ApiKey";
import { onApp } from "../../lib/store";
import { Badge, Button, Chip, Dialog, Spinner, TextField, Waiting, formatCount } from "../../ui/kit";
import { onToastShown, toast } from "../../ui/toast";
import { Icon } from "../../ui/Icon";
import { BY_HAND, CutOff, ReplyError, TASKS, parseReply, type Built, type Preview, type Round } from "./tasks";
import { english, t, tn } from "../../lib/i18n";
import { settingPlace } from "../../lib/where";
import "./ai.css";

export function AiHost() {
  const show = useAiShow();
  const [task, setTask] = useState<{ n: number; task: AiTask } | null>(null);
  useEffect(() => onApp((e) => {
    if (e.type === "ai" && (aiShowPref.get() !== "off" || e.task.kind === BY_HAND)) setTask((cur) => ({ n: (cur?.n ?? 0) + 1, task: e.task }));
  }), []);
  const byHand = show === "off";
  if (byHand && task?.task.kind !== BY_HAND) return null;
  return (
    <>
      {task && <Helper key={task.n} task={task.task} byHand={byHand} onClose={() => setTask(null)} />}
      {!byHand && <AiIntro />}
    </>
  );
}

// ── chatbot choice: ones whose CLI is on this PC first, then ones with an app on this PC, then the rest ──

function useInstalled(): ChatbotId[] {
  const [list, setList] = useState<ChatbotId[]>([]);
  useEffect(() => { let live = true; void installedChatbots().then((l) => { if (live) setList(l); }); return () => { live = false; }; }, []);
  return list;
}

/** The CLIs on this PC the helper may ask: Claude Code only once it's turned on in Settings. */
function useClis(): CliId[] {
  const [list, setList] = useState<CliId[]>([]);
  const claudeCode = aiClaudeCodePref.use();
  useEffect(() => { let live = true; void foundClis().then((l) => { if (live) setList(l); }); return () => { live = false; }; }, []);
  return useMemo(() => allowedClis(list, claudeCode), [list, claudeCode]);
}

function BotPicker({ value, onPick }: { value: ChatbotId | ""; onPick: (id: ChatbotId) => void }) {
  const installed = useInstalled();
  const clis = useClis();
  const useCli = aiCliPref.use();
  const keys = useAiKeys();
  return (
    <div className="ai-bots" role="radiogroup" aria-label={t("Your chatbot")}>
      {botOrder(clis, installed, keys).map((b) => (
        <Chip key={b.id} on={value === b.id} onClick={() => onPick(b.id)}
          title={chatbotTip(b, installed.includes(b.id), botTool(b, clis, keys, useCli))}>
          {b.name}{(installed.includes(b.id) || !!foundCli(b, clis)) && <span className="ai-bot-here">{t("on this PC")}</span>}
        </Chip>
      ))}
    </div>
  );
}

// ── the helper window ──

/** What was typed for each task, kept for the rest of the session so closing the helper (Esc, Close) loses nothing.
 *  Keyed by the whole task, so an answer never lands on another game's or other mods' request. Cleared on Apply, and
 *  only the last DRAFTS_KEPT tasks are kept. */
type Draft = { goal: string; text: string; reply: string; sent: boolean };
const drafts = new Map<string, Draft>();
const DRAFTS_KEPT = 20;

/** What a CLI is doing, for the wait line: "Claude Code is reading kit.css". */
function statusText(s: CliStatus | "think" | null, name: string): string {
  if (s === "think") return t("{name} is thinking", { name });
  if (s?.kind === "read" && s.on) return t("{name} is reading {file}", { name, file: s.on });
  if (s?.kind === "find") return t("{name} is looking through the files", { name });
  if (s?.kind === "search" && s.on) return t("{name} is searching the files for {text}", { name, text: s.on.slice(0, 40) });
  return t("{name} is writing the answer", { name });
}

/** `byHand`: the AI helper is off, so nothing here asks a chatbot. */
function Helper({ task, byHand, onClose }: { task: AiTask; byHand: boolean; onClose: () => void }) {
  const def = TASKS[task.kind] ?? TASKS.custom!;
  const goals = useMemo(() => (typeof def.goals === "function" ? def.goals(task) : def.goals), [def, task]);
  const ask1 = useMemo(() => (typeof def.text === "function" ? def.text(task) : def.text), [def, task]);
  const key = useMemo(() => JSON.stringify(task), [task]);
  const [kept] = useState(() => drafts.get(key));
  const [goal, setGoal] = useState(() => kept?.goal ?? (goals?.some((g) => g.id === task.detail) ? task.detail! : def.defaultGoal ?? ""));
  const [text, setText] = useState(() => kept?.text ?? (task.kind === "theme" || task.kind === "custom" ? task.detail ?? "" : ""));
  const [built, setBuilt] = useState<Built | null>(null);
  const [buildErr, setBuildErr] = useState<string | null>(null);
  // the input the prompt on screen (or the error) was built from: while it isn't the current one, it's building
  const [builtFor, setBuiltFor] = useState<string | null>(null);
  const saved = chatbotPref.use();
  const installed = useInstalled();
  const clis = useClis();
  const useCli = aiCliPref.use();
  const keys = useAiKeys();
  // nothing picked yet: a chatbot that answers here or has an app on this PC, saved once it's used
  const bot = byHand ? "" : pickBot(saved, clis, installed, keys);
  const botInfo = chatbotOf(bot);
  // what answers in the window; undefined means the website
  const tool = byHand ? undefined : botTool(botInfo, clis, keys, useCli);
  // the key that would make this chatbot answer here: its own, or Gemini's free one for a chatbot without a key
  const offerKey = botInfo?.key ?? "gemini";
  const cliName = tool ? CLI_NAME[tool] : "";
  const [reply, setReply] = useState(kept?.reply ?? "");
  const [sent, setSent] = useState(kept?.sent ?? false);
  const [busy, setBusy] = useState(false);
  const [done, setDone] = useState<string[] | null>(null);
  // an answer that goes back with what was wrong with it, and how it goes once the prompt is built: asked here, or
  // copied (and the website opened, when no chat with it is open yet)
  const [round, setRound] = useState<Round | null>(null);
  const [next, setNext] = useState<"send" | "open" | null>(task.problem ? "open" : null);
  const [zip, setZip] = useState<string | null>(null);
  // a CLI writing its answer: `stop` ends it, and closing the window does too
  const [asking, setAsking] = useState(false);
  const stop = useRef<(() => void) | null>(null);
  const [failed, setFailed] = useState<CliReply | null>(null);
  // what a CLI is doing before it writes (reading a file, thinking), cleared once words come
  const [now, setNow] = useState<CliStatus | "think" | null>(null);
  // what the last run did: each tool call, its thinking, what it used and how long it took
  const [steps, setSteps] = useState<CliStatus[]>([]);
  const [thinking, setThinking] = useState("");
  const [usage, setUsage] = useState<CliUsage | null>(null);
  const [took, setTook] = useState<number | null>(null);
  const opts = runOpts(tool ?? "claude", aiRunPref.use());
  useEffect(() => () => stop.current?.(), []);
  const replyBox = useRef<HTMLDivElement>(null);
  const closing = useRef(false);
  useEffect(() => {
    drafts.delete(key);
    if (done || closing.current) return;
    drafts.set(key, { goal, text, reply, sent });
    // the oldest goes first: a reply can be a whole theme
    if (drafts.size > DRAFTS_KEPT) drafts.delete(drafts.keys().next().value!);
  }, [key, goal, text, reply, sent, done]);
  // the newest words stay in view while they come in
  useEffect(() => {
    const box = asking ? replyBox.current?.querySelector("textarea") : null;
    if (box) box.scrollTop = box.scrollHeight;
  }, [reply, asking]);

  const showText = !!ask1 && (!ask1.forGoal || ask1.forGoal === goal);
  // an example picked at random, and a new one each time the box is emptied again
  const examples = ask1?.examples ?? [];
  const pickExample = (not?: string) => { const pool = examples.filter((x) => x !== not); return pool[Math.floor(Math.random() * pool.length)] ?? not ?? ""; };
  const [example, setExample] = useState(() => pickExample());
  const hadText = useRef(!!text);
  useEffect(() => {
    if (text && !hadText.current) hadText.current = true;
    else if (!text && hadText.current) { hadText.current = false; setExample((x) => pickExample(x)); }
  }, [text]);
  const needText = showText && (ask1!.required === true || (ask1!.required === "here" && !!tool)) && !text.trim() && !round && !task.problem;

  // build the prompt as the input changes (it also tells what gets shared before anything is copied). An answer that
  // comes back here gets the longer prompt with reference files; a pasted one stays short. Typing waits for a pause;
  // a goal or chatbot change builds at once. Until the new prompt is in, Ask and Copy wait, so the old one never goes.
  const rich = !!tool;
  const input = JSON.stringify([key, goal, text, rich, round]);
  const building = builtFor !== input;
  const typed = useRef(text);
  useEffect(() => {
    let live = true;
    const pause = typed.current !== text ? 250 : 0;
    typed.current = text;
    const timer = window.setTimeout(() => {
      def.build(task, { goal, text, rich, round }).then((b) => { if (live) { setBuilt(b); setBuildErr(null); setBuiltFor(input); } })
        .catch((e) => { if (live) { setBuilt(null); setBuildErr(errorText(e)); setBuiltFor(input); } });
    }, pause);
    return () => { live = false; window.clearTimeout(timer); };
  }, [def, task, goal, text, rich, round, input]);

  // some answers are checked by the backend: until it says, `read` is empty and `checking` shows
  type Read = { preview?: Preview; error?: string; cut?: boolean };
  const failure = (e: unknown): Read => ({ error: e instanceof ReplyError ? e.message : errorText(e), cut: e instanceof CutOff });
  const first = useMemo((): Read | Promise<Read> => {
    if (!built || asking || (!reply.trim() && !zip)) return {};
    const ok = (preview: Preview): Read => ({ preview, cut: !!preview.cut });
    try {
      const p = zip && built.readZip ? built.readZip(zip) : built.read((built.parse ?? parseReply)(reply));
      return p instanceof Promise ? p.then(ok, failure) : ok(p);
    } catch (e) { return failure(e); }
  }, [reply, zip, built, asking]); // eslint-disable-line react-hooks/exhaustive-deps
  const [later, setLater] = useState<{ of: unknown; read: Read } | null>(null);
  useEffect(() => {
    if (!(first instanceof Promise)) return;
    let live = true;
    void first.then((r) => { if (live) setLater({ of: first, read: r }); });
    return () => { live = false; };
  }, [first]);
  const checking = first instanceof Promise && later?.of !== first;
  const read: Read = first instanceof Promise ? (later?.of === first ? later.read : {}) : first;

  /** Send the answer back with what's wrong with it. */
  const fix = (problem: string) => { setRound({ answer: reply, problem }); setZip(null); setNext("send"); };
  useEffect(() => {
    if (!next || building || !built) return;
    setNext(null);
    if (tool) void ask(); else void send(next === "open" && !byHand);
  }); // eslint-disable-line react-hooks/exhaustive-deps

  // a CLI on this PC or Gemini's key: the answer streams into the reply box, then reads like a pasted one
  const ask = async () => {
    if (!built || building || needText || !tool || stop.current) return;
    if (!saved && bot) void chatbotPref.set(bot);
    setFailed(null);
    setReply("");
    setNow(null);
    setSteps([]);
    setThinking("");
    setUsage(null);
    setTook(null);
    setSent(true);
    const started = Date.now();
    const run = askCli(tool, built.prompt, (words) => { setReply(words); if (words) setNow(null); }, {
      files: built.files,
      onStatus: (s) => { setNow(s); setSteps((l) => [...l, s]); },
      onThink: (x) => { setThinking(x); setNow("think"); },
    });
    stop.current = run.stop;
    setAsking(true);
    try {
      const r = await run.done;
      setReply(r.text);
      setUsage(r.usage ?? null);
      if (r.problem && r.problem !== "stopped") setFailed(r);
    } catch (e) {
      setFailed({ text: "", problem: "failed", error: errorText(e), resetsAt: null });
    } finally {
      stop.current = null;
      setAsking(false);
      setNow(null);
      setTook(Date.now() - started);
    }
  };

  const send = async (open: boolean) => {
    if (!built || building || needText) return;
    if (!saved && bot) void chatbotPref.set(bot);
    let copied = true;
    try { await navigator.clipboard.writeText(built.prompt); } catch { copied = false; }
    const link = open && bot ? chatbotLink(bot, built.prompt) : null;
    if (link) { try { await shell.openUrl(link.url); } catch (e) { toast(errorText(e), true); } }
    if (copied) setReply("");
    const name = botInfo?.id === "other" || !botInfo ? t("your chatbot") : botInfo.name;
    // a chatbot opened with the prompt in its box says it all by itself
    if (!copied && !link?.prefilled) toast(t("Couldn't copy the prompt. Open \"See the prompt\" and copy it from there"), true);
    else if (!link?.prefilled) toast(byHand || (built.readZip && !open) ? t("Copied. Paste it in any chatbot, then copy the whole answer") : t("Prompt copied. Paste it in {name}, then copy the whole answer", { name }));
    setSent(true);
    window.setTimeout(() => replyBox.current?.querySelector("textarea")?.focus(), 60);
  };

  // an answer that was cut off gets the next one after it (closing its open code block first)
  const pasteReply = async () => {
    let add: string;
    try { add = await navigator.clipboard.readText(); } catch { toast(t("Couldn't read the clipboard. Paste with Ctrl+V"), true); return; }
    if (!add.trim()) { toast(t("There's no text to paste. Copy it first"), "info"); return; }
    if (reply.trim() === add.trim()) { toast(t("That's pasted already"), "info"); return; }
    setReply((r) => {
      if (!read.cut || !r.trim() || r.includes(add.trim())) return add;
      const open = (r.match(/^\s*```/gm) ?? []).length % 2 === 1;
      return `${r.trimEnd()}${open ? "\n```" : ""}\n\n${add}`;
    });
  };

  const apply = async () => {
    const p = read.preview;
    if (!p?.apply) return;
    setBusy(true);
    try {
      const lines = await p.apply();
      if (p.finish) { drafts.delete(key); closing.current = true; onClose(); p.finish(); } else setDone(lines);
    } catch (e) { toast(errorText(e), true); } finally { setBusy(false); }
  };

  // Ctrl+Enter: ask (or copy and open), or apply once an answer is in
  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      if (e.key !== "Enter" || !(e.ctrlKey || e.metaKey)) return;
      e.preventDefault();
      if (done) onClose();
      else if (asking) return;
      else if (read.preview?.apply) void apply();
      else if (tool) void ask();
      else void send(!byHand);
    };
    window.addEventListener("keydown", k);
    return () => window.removeEventListener("keydown", k);
  });

  const pickZip = async () => {
    const got = (await dialogs.pickFiles({ title: t("Pick the .zip the chatbot made"), extensions: ["zip"] }))?.[0];
    if (got) { setReply(""); setZip(got); setSent(true); } else if (!("__TAURI_INTERNALS__" in window)) toast(t("Installing from a file works in the app"), true);
  };

  const openLabel = byHand ? t("Copy instructions") : !bot || bot === "other" ? t("Copy the prompt") : t("Copy and open {name}", { name: botInfo?.name ?? "" });

  if (done) {
    return (
      <Dialog title={def.title(task)} icon={byHand ? "wand" : "ai"} size="lg" className="ai-help" onClose={onClose}
        footer={<>
          <Button variant="ghost" icon="copy" onClick={() => { void navigator.clipboard.writeText(done.join("\n")).then(() => toast(t("Copied the list"))); }} title={t("Copy what changed as text")}>{t("Copy the list")}</Button>
          <Button variant="primary" autoFocus onClick={onClose}>{t("Done")}</Button>
        </>}>
        <p><Icon name="check" /> {tn(done.length, "{n} change made. Ctrl+Z undoes all of it.", "{n} changes made. Ctrl+Z undoes all of it.")}</p>
        <ul className="ai-done selectable">{done.map((l, i) => {
          const place = placeFor(l);
          return <li key={i}>{l}{place && <> <Button size="sm" variant="ghost" onClick={() => { onClose(); place.run(); }}>{place.label}</Button></>}</li>;
        })}</ul>
      </Dialog>
    );
  }

  const p = read.preview;
  return (
    <Dialog title={def.title(task)} icon={byHand ? "wand" : "ai"} size="lg" className="ai-help" onClose={onClose}
      footer={<>
        <Button variant="ghost" onClick={onClose}>{t("Close")}</Button>
        {!!built?.readZip && !byHand && bot !== "other" && !asking && !p?.apply && (
          <Button variant="ghost" icon="copy" disabled={!built || building} onClick={() => void send(false)}
            title={t("Copies the guide, what you wrote, and how to answer, for any chatbot")}>{t("Copy instructions")}</Button>
        )}
        {asking
          ? <Button variant="secondary" icon="x" onClick={() => stop.current?.()} title={t("Stops {name} now", { name: cliName })}>{t("Stop")}</Button>
          : p?.apply
          ? <Button variant="primary" icon="check" busy={busy} onClick={() => void apply()} title={p.applyTip ?? t("Apply these changes (Ctrl+Enter). Undo puts them back")}>{p.applyLabel ?? t("Apply")}</Button>
          : tool
          ? <Button variant={sent ? "secondary" : "primary"} icon="ai" disabled={!built || needText} busy={building} onClick={() => void ask()}
              title={tool === "gemini-api" ? t("Sends the prompt to Gemini with your free key (Ctrl+Enter)")
                : isKeyTool(tool) ? t("Sends the prompt to {name} with your API key (Ctrl+Enter)", { name: cliName })
                : t("Sends the prompt to {name} on this PC (Ctrl+Enter)", { name: cliName })}>
              {sent ? t("Ask again") : t("Ask {name}", { name: cliName })}</Button>
          : <Button variant={sent ? "secondary" : "primary"} icon={bot && bot !== "other" ? "external" : "copy"} disabled={!built || needText} busy={building}
              onClick={() => void send(!byHand)} title={byHand ? t("Copies the guide, what you wrote, and how to answer, for any chatbot") : t("Copies the prompt and opens your chatbot (Ctrl+Enter)")}>{sent ? t("Copy again") : openLabel}</Button>}
      </>}>
      <section className="ai-step">
        <h3 className="ai-step-h"><span className="ai-n">1</span>{def.step ?? t("What to ask")}</h3>
        {!!goals?.length && (
          <div className="ai-goals" role="radiogroup" aria-label={t("What to ask")}>
            {goals.map((g) => <Chip key={g.id} on={goal === g.id} onClick={() => setGoal(g.id)} title={g.title}>{g.label}</Chip>)}
          </div>
        )}
        {showText && <TextField label={ask1!.label} value={text} onChange={setText} suggest={example} multiline rows={2} autoFocus />}
        {task.problem && !round && <div className="note t-warn" role="status"><Icon name="warn" /><span className="ai-problem selectable">{task.problem}</span></div>}
        <div className="ai-bot-row">
          {!byHand && <span className="field-l">{t("Your chatbot")}</span>}
          {!byHand && <BotPicker value={bot} onPick={(id) => void chatbotPref.set(id)} />}
          {tool && (
            <details className="ai-more">
              <summary title={t("Pick the model and how long it thinks. Settings, AI helper has the same choice")}>
                {t("Model and thinking")} <span className="hint">{runOptsText(tool, opts)}</span>
              </summary>
              <RunOptions key={tool} tool={tool} />
            </details>
          )}
          {def.note && <span className="hint">{def.note}</span>}
          {!tool && !byHand && !keys.includes(offerKey) && (
            <details className="ai-key-offer">
              <summary>{t("Get answers here instead of pasting")}</summary>
              <ApiKey provider={offerKey} />
            </details>
          )}
        </div>
        {buildErr && !building ? <BuildError text={buildErr} onGo={onClose} /> : (built || building) && (
          <div className={`ai-shares${building ? " is-stale" : ""}`} aria-busy={building || undefined}>
            {building
              ? <span className="hint ai-building" role="status"><Spinner />{t("Building the prompt")}</span>
              : <span className="hint">{tool ? t("Sent to {name} when you ask:", { name: cliName }) : t("Shared when you paste the prompt:")}</span>}
            {built && <>
              <ul>{built.shares.map((s) => <li key={s}>{s}</li>)}</ul>
              <details className="ai-prompt">
                <summary>{t("See the prompt")}</summary>
                <pre className="selectable">{built.prompt}</pre>
              </details>
            </>}
          </div>
        )}
      </section>

      <section className={`ai-step${sent || reply || zip ? "" : " dim"}`} ref={replyBox}>
        <h3 className="ai-step-h"><span className="ai-n">2</span>{tool ? t("{name} answers here", { name: cliName }) : t("Paste the answer")}</h3>
        {asking && tool && <Waiting what={statusText(now, cliName)}
          hold={built?.files?.length
            ? t("Reading the files and writing a long answer, like a whole theme, can take several minutes. Stop ends it.")
            : t("Long answers, like hundreds of mod names or a whole theme, take a minute or two. Stop ends it.")} />}
        <TextField value={reply} onChange={setReply} multiline rows={4} mono
          placeholder={tool ? t("The answer shows here as it's written") : t("The chatbot's whole reply, with the code blocks")} />
        {(!tool || (!!built?.readZip && !asking)) && (
          <div className="row">
            {read.cut
              ? <Button size="sm" icon="paste" onClick={() => void pasteReply()} title={t("Adds the chatbot's next answer after this one")}>{t("Paste the rest")}</Button>
              : <Button size="sm" icon="paste" onClick={() => void pasteReply()} title={t("Paste the chatbot's answer from the clipboard")}>{t("Paste")}</Button>}
            {built?.readZip && <Button size="sm" variant="ghost" icon="archive" onClick={() => void pickZip()} title={t("For a chatbot that hands you a file")}>{t("Pick a .zip")}</Button>}
            {(reply || zip) && <Button size="sm" variant="ghost" icon="x" onClick={() => { setReply(""); setZip(null); }}>{t("Clear")}</Button>}
            {zip && <span className="hint selectable">{zip}</span>}
          </div>
        )}
        {tool && (asking || steps.length > 0 || !!thinking || !!usage) && <RunDetails steps={steps} thinking={thinking} usage={usage} took={took} asking={asking} />}
        {failed && tool && <CliFailure r={failed} name={cliName} tool={tool} onGo={onClose} />}
        {checking && <Waiting what={t("Checking the answer")} />}
        {read.error && !failed && (
          <div className="ai-err" role="alert">
            <p className="selectable">{read.error}</p>
            {def.fixes && !read.cut && <Button size="sm" icon="wand" busy={!!next} onClick={() => fix(english(read.error!))}
              title={tool ? t("Sends the answer and the problem back to {name}", { name: cliName }) : t("Copies the answer and the problem for the chatbot")}>{t("Fix this")}</Button>}
          </div>
        )}
      </section>

      {p && <PreviewView p={p} />}
    </Dialog>
  );
}

/** Tool calls by round: calls in one round were made at the same time. */
function byRound(steps: CliStatus[]): CliStatus[][] {
  const out: CliStatus[][] = [];
  for (const s of steps) {
    const last = out[out.length - 1];
    if (last && last[0]!.round === s.round && s.round > 0) last.push(s);
    else out.push([s]);
  }
  return out;
}

/** One round in words: "Read kit.css, base.css; searched for --accent". */
function roundText(r: CliStatus[]): string {
  const of = (k: CliStatus["kind"]) => r.filter((s) => s.kind === k).map((s) => s.on).filter(Boolean);
  const parts = [
    of("read").length ? t("read {files}", { files: of("read").join(", ") }) : "",
    of("find").length ? t("looked for {files}", { files: of("find").join(", ") }) : "",
    of("search").length ? t("searched for {text}", { text: of("search").join(", ") }) : "",
    of("work").length ? t("used {tools}", { tools: of("work").join(", ") }) : "",
  ].filter(Boolean).join("; ");
  return parts.charAt(0).toLocaleUpperCase() + parts.slice(1);
}

/** Whether the run details were open last time, kept for the session. */
let detailsOpen = false;

/** What a run did and used: a one-line summary that opens to the model, tokens, each step and its thinking. Each tool
 *  reports different things, so a line shows only when its tool said it. */
function RunDetails({ steps, thinking, usage, took, asking }: { steps: CliStatus[]; thinking: string; usage: CliUsage | null; took: number | null; asking: boolean }) {
  const [open, setOpen] = useState(detailsOpen);
  const think = useRef<HTMLPreElement>(null);
  // the newest thoughts stay in view while they come in
  useEffect(() => { if (asking && think.current) think.current.scrollTop = think.current.scrollHeight; }, [thinking, asking]);
  const rounds = byRound(steps);
  const reads = new Set(steps.filter((s) => s.kind === "read").map((s) => s.on)).size;
  const looks = steps.filter((s) => s.kind === "find" || s.kind === "search").length;
  const together = rounds.some((r) => r.length > 1);
  const tokens = (usage?.input ?? 0) + (usage?.output ?? 0);
  const n = (x: number) => formatCount(x);
  const summary = [
    reads > 0 && (together ? t("Read {n} files, some at the same time", { n: reads }) : tn(reads, "Read {n} file", "Read {n} files")),
    looks > 0 && tn(looks, "{n} search", "{n} searches"),
    !!thinking && t("Thought it through"),
    tokens > 0 && t("{n} tokens", { n: n(tokens) }),
    took !== null && seconds(Math.max(1, Math.round(took / 1000))),
  ].filter((x): x is string => !!x);
  const pct = usage?.context && usage.window ? Math.max(1, Math.round((usage.context / usage.window) * 100)) : null;
  return (
    <details className="ai-run" open={open} onToggle={(e) => { detailsOpen = e.currentTarget.open; setOpen(detailsOpen); }}>
      <summary title={t("What the chatbot did: the files it read, the thinking, and the tokens it used")}>
        {summary.length ? summary.join(", ") : t("What it's doing")}
      </summary>
      {(usage || took !== null) && (
        <dl className="ai-run-facts">
          {usage?.model && <><dt>{t("Model")}</dt><dd className="selectable">{usage.model}</dd></>}
          {usage?.context != null && (
            <><dt title={t("The most the model held in mind at once: the prompt, the files it read, and the answer")}>{t("Context")}</dt>
              <dd>{usage.window ? t("{used} of {max} tokens ({pct}%)", { used: n(usage.context), max: n(usage.window), pct: pct! }) : t("{n} tokens", { n: n(usage.context) })}</dd></>
          )}
          {usage?.input != null && (
            <><dt>{t("Read")}</dt>
              <dd>{usage.cached ? t("{n} tokens, {cached} of them from the cache", { n: n(usage.input), cached: n(usage.cached) }) : t("{n} tokens", { n: n(usage.input) })}</dd></>
          )}
          {usage?.output != null && (
            <><dt>{t("Wrote")}</dt>
              <dd>{usage.thinking ? t("{n} tokens, {thinking} of them thinking", { n: n(usage.output), thinking: n(usage.thinking) }) : t("{n} tokens", { n: n(usage.output) })}</dd></>
          )}
          {usage?.turns != null && <><dt title={t("Each round, the model reads what came back and decides what to do next")}>{t("Rounds")}</dt><dd>{usage.turns}</dd></>}
          {took !== null && <><dt>{t("Time")}</dt><dd>{seconds(Math.max(1, Math.round(took / 1000)))}</dd></>}
        </dl>
      )}
      {rounds.length > 0 && (
        <>
          <span className="field-l">{t("Steps")}</span>
          <ol className="ai-run-steps selectable">
            {rounds.map((r, i) => (
              <li key={i}>{r.length > 1 && <span className="ai-run-once" title={t("The model asked for these together and they ran at the same time")}>{t("{n} at once", { n: r.length })}</span>}{roundText(r)}</li>
            ))}
          </ol>
        </>
      )}
      {thinking && (
        <>
          <span className="field-l">{t("Thinking")}</span>
          <pre className="ai-think selectable" ref={think}>{thinking}</pre>
        </>
      )}
    </details>
  );
}

/** Why a CLI or an API key didn't answer, with the button that fixes it when there is one. */
function CliFailure({ r, name, tool, onGo }: { r: CliReply; name: string; tool: AppTool; onGo: () => void }) {
  const { text, hint } = cliProblem(r, name, tool);
  const place = hint ? placeFor(hint) : null;
  const billing = isKeyTool(tool) ? KEYS[keyOf(tool)].billing : undefined;
  return (
    <div className="ai-err" role="alert">
      <p>{text}</p>
      {hint && <p className="hint">{hint}</p>}
      {r.problem === "signin" && !isKeyTool(tool) && (
        <Button size="sm" icon="external" onClick={() => void cliSignIn(tool as CliId).catch((e) => toast(errorText(e), true))}
          title={t("Opens {name} in a separate window to sign in", { name })}>{t("Sign in")}</Button>
      )}
      {r.problem === "node" && <Button size="sm" icon="external" onClick={() => void shell.openUrl("https://nodejs.org/")}>{t("Get Node.js")}</Button>}
      {r.problem === "key" && isKeyTool(tool) && <ApiKey provider={keyOf(tool)} unreadable={keyUnreadable(r, tool)} />}
      {r.problem === "credit" && billing && (
        <Button size="sm" icon="external" onClick={() => void shell.openUrl(billing)} title={t("Opens {url} in your browser", { url: new URL(billing).host })}>{t("Add credit")}</Button>
      )}
      {place && <Button size="sm" onClick={() => { onGo(); place.run(); }}>{place.label}</Button>}
    </div>
  );
}

/** Why the prompt can't be made, with a button when it names a setting (lib/places.ts). */
function BuildError({ text, onGo }: { text: string; onGo: () => void }) {
  const place = placeFor(text);
  return (
    <div className="ai-err" role="alert">
      <p>{text}</p>
      {place && <Button size="sm" onClick={() => { onGo(); place.run(); }}>{place.label}</Button>}
    </div>
  );
}

function PreviewView({ p }: { p: Preview }) {
  return (
    <section className="ai-step ai-preview">
      <h3 className="ai-step-h"><span className="ai-n">3</span>{p.summary}</h3>
      {p.cut && <div className="note t-warn" role="status"><Icon name="warn" /><span>{p.cut}</span></div>}
      {p.text.length > 0 && <div className="ai-text selectable">{p.text.map((line, i) => <p key={i}>{line}</p>)}</div>}
      {p.rows.length > 0 && (
        <div className="ai-rows">
          {p.rows.map((r, i) => (
            <div key={i} className="ai-row">
              <b>{r.title}</b>
              {r.note && <span className="hint">{r.note}</span>}
              {r.lines.map((l, j) => (
                <div key={j} className="ai-line">
                  <span className="ai-line-l">{l.label}</span>
                  {l.before !== undefined && <span className="ai-before">{l.before || t("None")}</span>}
                  {l.before !== undefined && <Icon name="right" />}
                  <span className="ai-after selectable">{l.after}</span>
                </div>
              ))}
            </div>
          ))}
        </div>
      )}
      {p.asks && <div className="ext-ask ai-asks"><PermSections of={p.asks.of} had={p.asks.had} /></div>}
      {p.links.length > 0 && (
        <div className="ai-links">
          {p.links.map((l, i) => <Button key={i} size="sm" icon={english(l.label).startsWith("Open") ? "folder" : "browse"} onClick={l.run} title={l.hint}>{l.label}</Button>)}
        </div>
      )}
      {p.skipped.length > 0 && (
        // open from the start when the skipped parts are all there is, so the reasons show
        <details className="ai-skipped" open={!p.apply && !p.rows.length && !p.text.length && !p.links.length}>
          <summary><Badge tone="warn">{t("{n} skipped", { n: p.skipped.length })}</Badge> {p.skipped.length === 1 ? t("One part of the answer can't be used") : t("Parts of the answer can't be used")}</summary>
          <ul>{p.skipped.map((s, i) => <li key={i}>{s}</li>)}</ul>
        </details>
      )}
    </section>
  );
}

// ── the one-time suggestion, once gachamod is no news any more ──

const STARTS = "gm.ai.starts";
/** It never comes in this many first starts: there are mods to find and a game to play then. */
const FIRST_STARTS = 5;
let start: number | null = null;
/** Which start this is, counted once a session. */
function thisStart(): number {
  if (start !== null) return start;
  try { start = Number(localStorage.getItem(STARTS) ?? 0) + 1; localStorage.setItem(STARTS, String(start)); } catch { start = 1; }
  return start;
}

const PRESSED = "button, a[href], input, select, textarea, [role='button'], [role='link'], [role='switch'], [role='option'], [tabindex='0']";
/** The corner is free: no message, no window or menu, and nothing to press where the card goes. */
function hasRoom(card: HTMLElement): boolean {
  if (document.querySelector(".toasts .toast, .overlay, .lightbox, .popover, .palette")) return false;
  const c = card.getBoundingClientRect();
  return ![...document.querySelectorAll(PRESSED)].some((el) => {
    if (card.contains(el)) return false;
    const r = el.getBoundingClientRect();
    return r.width > 0 && r.left < c.right && r.right > c.left && r.top < c.bottom && r.bottom > c.top;
  });
}
/** Whether the card may show now. It gives way as soon as something else wants its place. */
function useRoom(card: RefObject<HTMLElement | null>, on: boolean): boolean {
  const [room, setRoom] = useState(false);
  useEffect(() => {
    if (!on) return;
    let frame = 0;
    const look = () => { cancelAnimationFrame(frame); frame = requestAnimationFrame(() => { if (card.current) setRoom(hasRoom(card.current)); }); };
    const timer = window.setInterval(() => { if (!document.hidden) look(); }, 1000), offToast = onToastShown(() => setRoom(false));
    const heard = ["click", "keydown", "scroll", "resize"];
    heard.forEach((e) => window.addEventListener(e, look, true));
    return () => { cancelAnimationFrame(frame); window.clearInterval(timer); offToast(); heard.forEach((e) => window.removeEventListener(e, look, true)); };
  }, [card, on]);
  return room;
}

function AiIntro() {
  const intro = aiIntroPref.use();
  const bot = chatbotPref.use();
  const clis = useClis();
  const keys = useAiKeys();
  const [ready, setReady] = useState(false);
  useEffect(() => {
    let live = true;
    let timer = 0;
    const early = thisStart() <= FIRST_STARTS;
    void Promise.all([aiIntroPref.ready, chatbotPref.ready, settings.get("onboarded").catch(() => null)]).then(([, , ob]) => {
      if (live && !early && ob === "1") timer = window.setTimeout(() => { if (live) setReady(true); }, 10000);
    });
    return () => { live = false; window.clearTimeout(timer); };
  }, []);
  const asks = ready && intro !== "done" && !bot;
  const card = useRef<HTMLElement>(null), room = useRoom(card, asks);
  if (!asks) return null;

  const pick = (id: ChatbotId) => {
    void chatbotPref.set(id);
    void aiIntroPref.set("done");
    const b = chatbotOf(id);
    const tool = botTool(b, clis, keys);
    toast(tool ? t("AI buttons now ask {name} and show the answer here", { name: CLI_NAME[tool] })
      : b && b.id !== "other" ? t("AI buttons now open {name} with the prompt ready", { name: b.name }) : t("AI buttons now open your chatbot with the prompt ready"));
  };
  return (
    <aside ref={card} className="ai-intro" style={room ? undefined : { visibility: "hidden" }} aria-label={t("Use your chatbot with gachamod")}>
      <div className="ai-intro-h">
        <Icon name="ai" />
        <b>{t("Use a chatbot you already have")}</b>
      </div>
      <p className="hint">{t("gachamod writes the prompt, opens the chatbot, and applies the answer with Undo. You don't need a key. The AI helper can:")}</p>
      <ul>
        <li>{t("Make a theme from \"navy and gold, sharp corners\"")}</li>
        <li>{t("Tidy 200 messy mod names at once")}</li>
      </ul>
      <span className="field-l">{t("Which one do you use?")}</span>
      <BotPicker value="" onPick={pick} />
      <div className="row ai-intro-a">
        <Button size="sm" variant="ghost" onClick={() => void aiIntroPref.set("done", t("Hid the chatbot intro"), true, undefined, settingPlace("set-ai-chatbot"))}
          title={t("Hides this for good. The chatbot choice is in Settings, AI helper")}>{t("No thanks")}</Button>
        <Button size="sm" variant="ghost" onClick={() => { void aiShowPref.set("off", t("Turned the AI helper off"), true, undefined, settingPlace("set-ai-show")); void aiIntroPref.set("done"); }}
          title={t("Hides every AI button and menu item. Turn it back on in Settings")}>{t("Turn AI off")}</Button>
      </div>
    </aside>
  );
}
