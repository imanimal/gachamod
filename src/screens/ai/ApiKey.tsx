// A provider's API key, so its chatbot answers in the app: a link to the page where the provider makes keys, a field
// to paste one, and Remove once one is saved. Gemini's key is free; Claude's and OpenAI's are billed to the user's own
// account. The backend checks a key with its provider and keeps it encrypted; this side only knows which are saved.
// Shown in Settings > AI helper and in the helper window, one shared state. Owner: SETTINGS/AI area.
import { useState } from "react";
import { errorText, shell } from "../../lib/api";
import { CHATBOTS, KEYS, chatbotPref, removeAiKey, saveAiKey, useAiKeys, type KeyProvider } from "../../lib/ai";
import { Button, TextField } from "../../ui/kit";
import { toast } from "../../ui/toast";
import { t } from "../../lib/i18n";

function words(p: KeyProvider) {
  switch (p) {
    case "claude": return {
      about: t("Claude can answer here with an API key from the Claude Console. Click Create key there, copy the key and paste it below. Each request is billed to your Anthropic account by how much it sends and gets back."),
      saved: t("A Claude API key is saved, so Claude answers here in gachamod."),
      get: t("Get a key"), getTip: t("Opens the Claude Console. Sign in and click Create key"),
      saveTip: t("Checks the key with Anthropic and saves it (Enter)"),
    };
    case "openai": return {
      about: t("ChatGPT can answer here with an OpenAI API key. Click Create new secret key there, copy the key and paste it below. Each request is billed to your OpenAI account by how much it sends and gets back."),
      saved: t("An OpenAI API key is saved, so ChatGPT answers here in gachamod."),
      get: t("Get a key"), getTip: t("Opens OpenAI's API keys page. Sign in and click Create new secret key"),
      saveTip: t("Checks the key with OpenAI and saves it (Enter)"),
    };
    default: return {
      about: t("Gemini can answer here with a free key from Google AI Studio. Click Create API key there, copy the key and paste it below. Free keys have a daily limit, and Google may use what you send to improve Google's models."),
      saved: t("A free Gemini key is saved, so Gemini answers here in gachamod."),
      get: t("Get a free key"), getTip: t("Opens Google AI Studio. Sign in with any Google account and click Create API key"),
      saveTip: t("Checks the key with Google and saves it (Enter)"),
    };
  }
}

export function ApiKey({ provider }: { provider: KeyProvider }) {
  const saved = useAiKeys().includes(provider);
  const [draft, setDraft] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const w = words(provider);

  const save = async () => {
    if (!draft.trim() || busy) return;
    setBusy(true);
    setError(null);
    try {
      await saveAiKey(provider, draft);
      setDraft("");
      // pasting a key means wanting that chatbot to answer here
      const bot = CHATBOTS.find((b) => b.key === provider);
      if (bot) void chatbotPref.set(bot.id);
    } catch (e) { setError(errorText(e)); } finally { setBusy(false); }
  };

  if (saved) {
    return (
      <div className="ai-key">
        <span className="hint">{w.saved}</span>
        <div className="row">
          <Button size="sm" variant="ghost" icon="trash" onClick={() => void removeAiKey(provider).catch((e) => toast(errorText(e), true))}
            title={t("Forgets the {name} key", { name: KEYS[provider].name })}>{t("Remove key")}</Button>
        </div>
      </div>
    );
  }
  return (
    <div className="ai-key">
      <span className="hint">{w.about}</span>
      {/* Enter in the field saves: a form with one field submits on Enter */}
      <form className="row ai-key-row" onSubmit={(e) => { e.preventDefault(); void save(); }}>
        <Button size="sm" icon="external" onClick={() => void shell.openUrl(KEYS[provider].url)} title={w.getTip}>{w.get}</Button>
        <TextField type="password" value={draft} onChange={setDraft} placeholder={t("Paste the key")} mono />
        <Button size="sm" type="submit" busy={busy} disabled={!draft.trim()} title={w.saveTip}>{t("Save key")}</Button>
      </form>
      {error && <p className="ai-err" role="alert">{error}</p>}
    </div>
  );
}
