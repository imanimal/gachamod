// Settings > AI helper: how much AI shows (off hides every AI element in the app), which chatbot the helper uses (its
// CLI on this PC when there is one, or the user's API key for it, answering in the app, else its website), the API
// keys, and the jobs it does, each one click away. With an answer in the app, the model and how long it thinks (the
// helper window shows the same choice). Owner: SETTINGS/AI area.
import { AI_SHOW_LABEL, CLI_INSTALL, CLI_NAME, aiClaudeCodePref, aiCliPref, allowedClis, aiHideAdultPref, aiShowPref, askAi, botOrder, botTool, chatbotOf, chatbotPref, chatbotTip, chatbotUrlPref, cliPlan, foundCli, foundClis, installedChatbots, isKeyTool, pickBot, useAiKeys, useAiShow, type AiShow, type ChatbotId, type CliId, type KeyProvider } from "../../lib/ai";
import { useEffect, useState } from "react";
import { shell } from "../../lib/api";
import { currentGame } from "../../lib/store";
import { Button, Chip, Panel, Segmented, TextField, Toggle } from "../../ui/kit";
import { SetRow } from "./parts";
import { toast } from "../../ui/toast";
import { t } from "../../lib/i18n";
import { CommandLine } from "./CommandLine";
import { ApiKey } from "../ai/ApiKey";
import { RunOptions } from "../ai/RunOptions";

const KEY_TITLE: Record<KeyProvider, () => string> = {
  gemini: () => t("Free Gemini key"), claude: () => t("Claude API key"), openai: () => t("OpenAI API key"),
};
const SHOW_TIP: Record<AiShow, () => string> = {
  off: () => t("No AI button, menu item, or hint anywhere"), useful: () => t("Only where it saves work, like fixing toggles or renaming many mods"), all: () => t("Also small extras, like mod ideas"),
};

export function AiSection() {
  const show = useAiShow();
  const saved = chatbotPref.use();
  const url = chatbotUrlPref.use();
  const hideAdult = aiHideAdultPref.use();
  const useCli = aiCliPref.use();
  const claudeCode = aiClaudeCodePref.use();
  const keys = useAiKeys();
  const [draft, setDraft] = useState(url);
  const [installed, setInstalled] = useState<ChatbotId[]>([]);
  // null until the first look is done
  const [clis, setClis] = useState<CliId[] | null>(null);
  const [looking, setLooking] = useState(false);
  useEffect(() => { setDraft(url); }, [url]);
  // looked for again each time, so a CLI installed while gachamod runs shows up
  const look = () => { setLooking(true); void foundClis(true).then(setClis).finally(() => setLooking(false)); };
  useEffect(() => { if (show !== "off") { void installedChatbots().then(setInstalled); look(); } }, [show]);
  const game = currentGame();
  // chat.example.com is saved as https://chat.example.com; another scheme (ftp://) can't be opened, so it goes back
  const saveUrl = () => {
    let v = draft.trim();
    if (v && !v.includes("://")) v = `https://${v.replace(/^\/+/, "")}`;
    if (v === "" || /^https?:\/\//i.test(v)) { setDraft(v); void chatbotUrlPref.set(v); }
    else { setDraft(url); toast(t("A chatbot's web address starts with https://"), true); }
  };
  const found = clis ?? [];
  // what may answer: Claude Code only once it's turned on
  const usable = allowedClis(found, claudeCode);
  const bot = pickBot(saved, usable, installed, keys);
  const info = chatbotOf(bot);
  const tool = botTool(info, usable, keys, useCli, claudeCode);
  const order = botOrder(usable, installed, keys);
  // the picked chatbot's CLI is on this PC, so asking it can be turned on or off
  const localCli = foundCli(info, found);
  const cliOn = localCli === "claude" ? claudeCode : useCli;
  const hasBotKey = !!info?.key && keys.includes(info.key);
  // the picked chatbot's key (Gemini's free one for a chatbot without a key), then any other saved key, so it can be
  // removed
  const shownKeys = [...new Set<KeyProvider>([info?.key ?? "gemini", ...keys])];
  // Claude Code is never suggested: it runs at the user's own risk, so the Claude key below is the way offered
  const installCli = info?.clis?.find((c) => c !== "claude");

  return (
    <Panel title={t("AI helper")} icon="ai" id="ai">
      <div className="set-rows">
        <SetRow id="set-ai-show" label={t("Show AI buttons")}>
          <Segmented<AiShow> value={show} onChange={(v) => void aiShowPref.set(v, t("AI buttons: {level}", { level: AI_SHOW_LABEL[v].toLowerCase() }))} label={t("Show AI buttons")}
            options={(["off", "useful", "all"] as AiShow[]).map((v) => ({ value: v, label: AI_SHOW_LABEL[v], title: SHOW_TIP[v]() }))} />
        </SetRow>
        {show !== "off" && (
          <div className="set-row set-row-col" id="set-ai-chatbot">
            <span><b>{t("Your chatbot")}</b><span className="hint">{tool === "gemini-api"
              ? t("Gemini answers in gachamod with your free key. Nothing to copy or paste")
              : isKeyTool(tool)
              ? t("{name} answers in gachamod with your API key, billed to that account. Nothing to copy or paste", { name: CLI_NAME[tool] })
              : tool
              ? t("{name} runs on this PC with {plan}, and the answer shows in gachamod. Nothing to copy or paste", { name: CLI_NAME[tool], plan: cliPlan(tool) })
              : clis === null && installCli && useCli
              ? t("Looking for {name} on this PC", { name: CLI_NAME[installCli] })
              : t("The helper writes the prompt and opens the website. You paste the answer back. No account or key")}</span></span>
            <div className="set-ai-bots">
              {order.map((b) => (
                <Chip key={b.id} on={bot === b.id} onClick={() => void chatbotPref.set(b.id)} title={chatbotTip(b, installed.includes(b.id), botTool(b, usable, keys, useCli, claudeCode))}>{b.name}</Chip>
              ))}
            </div>
            {bot === "other" && (
              <TextField label={t("Web address (optional)")} value={draft} placeholder="https://chat.example.com" mono
                onChange={setDraft} onBlur={saveUrl}
                hint={t("Leave empty to only copy the prompt")} />
            )}
            {clis !== null && !tool && (info?.clis ? !!installCli && !localCli : usable.length === 0) && (
              <div className="set-ai-cli">
                <span className="hint">{installCli
                  ? t("Install {name} and gachamod asks it for you, so the answer shows here.", { name: CLI_NAME[installCli] })
                  : t("ChatGPT and Gemini can answer right here once you install Codex or Antigravity CLI.")}</span>
                <div className="row">
                  {installCli && (
                    <Button size="sm" icon="external" onClick={() => void shell.openUrl(CLI_INSTALL[installCli])}
                      title={t("Opens the install steps for {name} in your browser", { name: CLI_NAME[installCli] })}>{t("Get {name}", { name: CLI_NAME[installCli] })}</Button>
                  )}
                  <Button size="sm" variant="ghost" icon="refresh" busy={looking} onClick={look}
                    title={t("Looks for Claude Code, Codex, Antigravity CLI, and Gemini CLI again")}>{t("Look again")}</Button>
                </div>
              </div>
            )}
          </div>
        )}
        {show !== "off" && localCli && info && (
          <SetRow id="set-ai-usecli" label={t("Ask {name} on this PC", { name: CLI_NAME[localCli] })}
            hint={[
              localCli === "claude" ? t("At your own risk: Anthropic's terms don't clearly allow other apps to run Claude Code on your plan.") : "",
              hasBotKey
                ? (cliOn ? t("Turn it off to ask with your API key instead") : t("Your API key answers instead"))
                : (cliOn ? t("Turn it off to use the {name} website instead", { name: info.name }) : t("The {name} website opens instead, and you paste the answer back", { name: info.name })),
            ].filter(Boolean).join(" ")}>
            <Toggle checked={cliOn} onChange={(v) => void (localCli === "claude" ? aiClaudeCodePref : aiCliPref).set(v)} ariaLabel={t("Ask {name} on this PC", { name: CLI_NAME[localCli] })} />
          </SetRow>
        )}
        {show !== "off" && tool && (
          <div className="set-row set-row-col" id="set-ai-model">
            <span><b>{t("Model and thinking")}</b><span className="hint">{isKeyTool(tool) && tool !== "gemini-api"
              ? t("For {name}. A stronger model or longer thinking gives better themes and costs more per request", { name: CLI_NAME[tool] })
              : t("For {name}. A stronger model or longer thinking gives better themes and uses your limit faster", { name: CLI_NAME[tool] })}</span></span>
            <RunOptions key={tool} tool={tool} />
          </div>
        )}
        {show !== "off" && (
          <div className="set-row set-row-col" id="set-ai-key">
            {shownKeys.map((p) => (
              <div key={p} className="set-ai-keyblock">
                <span><b>{KEY_TITLE[p]()}</b></span>
                <ApiKey provider={p} />
              </div>
            ))}
          </div>
        )}
        {show !== "off" && (
          <SetRow id="set-ai-adult" label={t("Hide adult mods from the chatbot")}
            tip={hideAdult ? t("Adult mods are left out of prompts and explicit words in ini names are swapped out. Chatbots often refuse a whole request over one of them") : t("Every mod and name is sent as it is. Chatbots often refuse requests with explicit words in them")}>
            <Toggle checked={hideAdult} onChange={(v) => void aiHideAdultPref.set(v, v ? t("Adult mods hidden from the chatbot") : t("Adult mods sent to the chatbot"))} ariaLabel={t("Hide adult mods from the chatbot")} />
          </SetRow>
        )}
        {show !== "off" && (
          <div className="set-row set-row-col" id="set-ai-jobs">
            <span><b>{t("Ask it now")}</b></span>
            <div className="row set-ai-jobs">
              <Button size="sm" icon="palette" onClick={() => askAi({ kind: "theme", game: game?.id })}
                title={t("Describe a look, like navy and gold with sharp corners, and your chatbot writes the theme")}>{t("Make a theme")}</Button>
              <Button size="sm" icon="puzzle" onClick={() => askAi({ kind: "extension" })}
                title={t("Say what it should do. The chatbot writes it and gachamod checks it")}>{t("Make an extension")}</Button>
              {game && <Button size="sm" icon="edit" onClick={() => askAi({ kind: "mods", game: game.id, detail: "clean" })}
                title={t("Your chatbot turns names like ellen_v2_FINAL into Ellen - Maid Outfit. You see every change first")}>{t("Tidy mod names")}</Button>}
              {game && <Button size="sm" icon="characters" onClick={() => askAi({ kind: "mods", game: game.id, detail: "characters" })}
                title={t("Your chatbot works out which character each mod is for. You see every change first")}>{t("Set characters")}</Button>}
            </div>
          </div>
        )}
        <CommandLine ai={show !== "off"} />
      </div>
    </Panel>
  );
}
