// Settings > GameBanana account: the same sign-in as the card at the top of the sidebar. Signed in, following a
// creator in the app follows them on GameBanana too and mods get a Like button. Owner: ACCOUNT area.
import { useState } from "react";
import { importFollowing, matchGbAdultPref, setMatchGbAdult, signIn, signInTip, signOut, switchAccount, useAccount, type AccountState } from "../../lib/account";
import { Button, Panel, Toggle } from "../../ui/kit";
import { SetRow } from "./parts";
import { checkModSubs, subCheckPref, subToastPref } from "../../lib/subscriptions";
import { pairRemote, unpairRemote, useRemoteInstall } from "../../lib/remoteInstall";
import { t } from "../../lib/i18n";

/** The sign-in row's tip: where signing in happens, and that the password stays with GameBanana. */
const rowTip = (a: AccountState) => a.browser
  ? t("Uses the GameBanana account you're signed in to in {browser}, or opens GameBanana's sign-in page there. gachamod never sees your password and keeps the session encrypted for your Windows account", { browser: a.browser })
  : t("Only Firefox and browsers built on it share their sign-ins with other apps, so you sign in on GameBanana's site in a small gachamod window. gachamod never sees your password and keeps the session encrypted for your Windows account");
const MATCH_TIP = t("Uses what you picked on GameBanana for skimpy attire, sexual themes and content, lewd poses, nudity, and fetishes. GameBanana's defaults change nothing here, and a choice you make here stays until you change yours there");

/** "Mods for adults" follows the content settings on GameBanana. Under Mods for adults and under the account, one state. */
export function MatchGbAdultRow({ id }: { id?: string }) {
  const acc = useAccount();
  const on = matchGbAdultPref.use();
  return (
    <SetRow id={id} label={t("Match my GameBanana settings")} tip={MATCH_TIP}>
      <span className="row">
        {!acc.user && (
          <Button size="sm" icon="user" busy={acc.signing} onClick={() => void signIn()} title={signInTip(acc)}>{t("Sign in")}</Button>
        )}
        <Toggle checked={on} onChange={(v) => void setMatchGbAdult(v)} />
      </span>
    </SetRow>
  );
}

/** The hourly check for updates to subscribed mods, and the toast when one has one (lib/subscriptions.ts). Both work
 *  signed out. */
function SubToastRow() {
  const on = subToastPref.use();
  const check = subCheckPref.use();
  return (
    <>
      <SetRow id="set-gb-subcheck" label={t("Check subscribed mods every hour")}
        tip={t("Asks GameBanana every hour whether a mod you subscribed to (the bell on a mod's page) has an update, and marks it Updated on Home. Off: gachamod asks nothing")}>
        <Toggle checked={check} onChange={(v) => { void subCheckPref.set(v, v ? t("Turned on the hourly check for subscribed mods") : t("Turned off the hourly check for subscribed mods")).then(() => { if (v) void checkModSubs(); }); }} />
      </SetRow>
      <SetRow id="set-gb-subtoast" label={t("Tell me when subscribed mods update")}
        hint={check ? undefined : t("Needs the hourly check above")}>
        <Toggle checked={on} disabled={!check} onChange={(v) => void subToastPref.set(v, v ? t("Turned on update messages for subscribed mods") : t("Turned off update messages for subscribed mods"))} />
      </SetRow>
    </>
  );
}

/** GameBanana's Remote Install: pairing lets its button on a mod's download page send the mod here, from any device.
 *  Pairing needs the sign-in (or the page's Enroll & Pair link); turning it off works signed out. */
function RemoteInstallRow() {
  const acc = useAccount();
  const remote = useRemoteInstall();
  const [busy, setBusy] = useState(false);
  const flip = async (on: boolean) => { setBusy(true); try { await (on ? pairRemote() : unpairRemote()); } finally { setBusy(false); } };
  return (
    <SetRow id="set-gb-remote" label={t("Install mods sent from GameBanana")}
      tip={t("Remote Install on a mod's download page sends that mod here, even from your phone. gachamod checks for sent mods every minute while it runs, and when you switch to it")}>
      <span className="row">
        {!acc.user && !remote.paired && (
          <Button size="sm" icon="user" busy={acc.signing} onClick={() => void signIn()} title={signInTip(acc)}>{t("Sign in")}</Button>
        )}
        <Toggle checked={remote.paired} disabled={busy || (!acc.user && !remote.paired)} onChange={(v) => void flip(v)} />
      </span>
    </SetRow>
  );
}

export function AccountSection() {
  const acc = useAccount();
  const [busy, setBusy] = useState<string | null>(null);
  const run = async (key: string, job: () => Promise<unknown>) => { setBusy(key); try { await job(); } finally { setBusy(null); } };
  const u = acc.user;

  return (
    <Panel title={t("GameBanana account")} icon="user" id="account">
      <div className="set-rows">
        {u && (
          <div className="set-row" id="set-gb-signin">
            <span className="row acct-user">
              {u.avatar && <img src={u.avatar} alt="" width={32} height={32} className="acct-av" referrerPolicy="no-referrer" />}
              <span><b>{u.name}</b><span className="hint">{acc.via
                ? t("Signed in through {browser}. Following a creator here follows them on GameBanana too", { browser: acc.via })
                : t("Signed in. Following a creator here follows them on GameBanana too")}</span></span>
            </span>
            <span className="row">
              <Button size="sm" icon="feed" busy={busy === "import"} disabled={!!busy} onClick={() => void run("import", importFollowing)}
                title={t("Copies your GameBanana follows into gachamod")}>{t("Import GameBanana follows")}</Button>
              {acc.via && (
                <Button size="sm" variant="ghost" icon="user" disabled={!!busy} onClick={() => void run("switch", switchAccount)}
                  title={t("Signs out here and opens GameBanana's sign-in page in a gachamod window")}>{t("Switch account")}</Button>
              )}
              <Button size="sm" variant="ghost" icon="power" disabled={!!busy} onClick={() => void run("out", signOut)}
                title={t("Your follows in gachamod stay")}>{t("Sign out")}</Button>
            </span>
          </div>
        )}
        {u && <MatchGbAdultRow />}
        <SubToastRow />
        <RemoteInstallRow />
        {!u && (
          <SetRow id="set-gb-signin" label={t("Sign in to GameBanana")} tip={rowTip(acc)}>
            <Button size="sm" variant="primary" icon="user" busy={acc.signing} onClick={() => void signIn()} title={signInTip(acc)}>{t("Sign in")}</Button>
          </SetRow>
        )}
      </div>
    </Panel>
  );
}
