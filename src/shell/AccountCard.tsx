// The GameBanana account at the top of the sidebar. Signed out, a click opens GameBanana's sign-in page over the app
// (lib/account.ts); signed in, it shows the GameBanana name and picture and a click opens a short menu. Folded, it's
// just the picture. Reuses the old player card's classes so game themes still dress it. Owner: SHELL area.
import type { CSSProperties, MouseEvent as ReactMouseEvent } from "react";
import { addAccount, importFollowing, signIn, signOut, switchAccount, useAccount, type AccountState } from "../lib/account";
import { errorText, shell } from "../lib/api";
import { signInCardPref } from "../lib/prefs";
import { place } from "../lib/where";
import { currentRoute, go, useGame } from "../lib/store";
import { Icon } from "../ui/Icon";
import { openMenu, type MenuEntry } from "../ui/ContextMenu";
import { toast } from "../ui/toast";
import { t } from "../lib/i18n";

const below = (el: Element) => { const r = el.getBoundingClientRect(); return { x: r.left, y: r.bottom + 4 }; };
const beside = (el: Element) => { const r = el.getBoundingClientRect(); return { x: r.right + 6, y: r.top }; };

/** The accounts signed in here: a click uses one. The last row adds one. */
export function accountRows(acc: AccountState): MenuEntry[] {
  const all = acc.accounts ?? [], one = all.length < 2;
  return [
    ...(one && acc.user ? [] : all.map((a): MenuEntry => ({
      label: a.name, img: a.avatar, icon: "user", checked: a.id === acc.user?.id,
      title: a.id === acc.user?.id ? t("In use") : a.ended ? t("GameBanana wants {name} to sign in again", { name: a.name }) : t("Use {name}", { name: a.name }),
      onClick: () => void switchAccount(a.id),
    }))),
    { label: t("Add account"), icon: "plus", title: t("Opens GameBanana's sign-in page in a gachamod window. You stay signed in here"), onClick: () => void addAccount() },
  ];
}

function useAccountCard() {
  const acc = useAccount();
  const u = acc.user;
  /** Hidden by the player, until somebody signs in from Settings. */
  const away = !signInCardPref.use() && !u && !acc.signing && !acc.accounts?.length;
  const menu = (): MenuEntry[] => u
    ? [
        { header: u.name },
        // on that page already: the same page on the website
        currentRoute().view === "browse" && currentRoute().user === u.id
          ? { label: t("Open on GameBanana"), icon: "external", title: t("Your page on the GameBanana website"),
            onClick: () => void shell.openUrl(`https://gamebanana.com/members/${u.id}`).catch((e) => toast(errorText(e), true)) }
          : { label: t("Your GameBanana page"), icon: "user", title: t("Your mods and uploads, in Browse"), onClick: () => go({ view: "browse", user: u.id }) },
        { label: t("Import GameBanana follows"), icon: "feed", title: t("Copies your GameBanana follows into gachamod"), onClick: () => void importFollowing() },
        "-",
        ...accountRows(acc),
        "-",
        { label: t("Sign out"), icon: "power", title: t("Your follows in gachamod stay"), onClick: () => void signOut() },
      ]
    : acc.accounts?.length ? accountRows(acc) : [
        { label: t("Sign in to GameBanana"), icon: "user", onClick: () => void signIn() },
        { label: t("Hide"), icon: "hide", title: t("Settings, GameBanana account shows it again"),
          onClick: () => void signInCardPref.set(false, t("Hid the sign-in from the sidebar"), true, undefined, place(t("GameBanana account"), () => go({ view: "settings", section: "account" }))) },
      ];
  const click = (e: ReactMouseEvent<HTMLElement>, side: boolean) => {
    if (!u && !acc.accounts?.length) { void signIn(); return; }
    openMenu(side ? beside(e.currentTarget) : below(e.currentTarget), menu());
  };
  const ctx = (e: ReactMouseEvent) => { e.preventDefault(); e.stopPropagation(); openMenu({ x: e.clientX, y: e.clientY }, menu()); };
  const tip = u ? t("Signed in to GameBanana as {name}. Click for more", { name: u.name })
    : acc.signing && acc.waitingIn ? t("Waiting for you to sign in on GameBanana's page in {browser}. Click to open it again", { browser: acc.waitingIn })
    : acc.signing ? t("GameBanana's sign-in page is open. Click to bring it back")
    : t("Sign in to GameBanana to follow creators and like mods from here. Installing mods works without it");
  return { acc, u, click, ctx, tip, away };
}

function Picture({ src }: { src: string | null | undefined }) {
  return src ? <img src={src} alt="" draggable={false} referrerPolicy="no-referrer" /> : <Icon name="user" className="player-av-ph" />;
}

export function AccountCard() {
  const game = useGame();
  const { acc, u, click, ctx, tip, away } = useAccountCard();
  if (away) return null;
  // short on purpose: the card is narrow in every theme, and the tip says the rest
  return (
    <button type="button" className="player-card acct-card" style={{ "--g-accent": game?.accent ?? "var(--accent)" } as CSSProperties}
      title={tip} onClick={(e) => click(e, false)} onContextMenu={ctx} aria-busy={acc.signing || undefined}>
      <span className="player-banner" aria-hidden="true" />
      <span className="player-av"><Picture src={u?.avatar} /></span>
      <span className="player-text">
        <span className="player-name">{u ? u.name : acc.signing ? t("Signing in") : t("Sign in")}</span>
        <span className={`player-title${u || acc.signing ? "" : " is-out"}`}>{acc.signing && <span className="spin" aria-hidden="true" />}{u || acc.signing ? "GameBanana" : t("GameBanana, optional")}</span>
      </span>
    </button>
  );
}

/** The folded rail's version: the picture alone. */
export function MiniAccount() {
  const { u, click, ctx, tip, away } = useAccountCard();
  if (away) return null;
  return (
    <button type="button" className="side-me" title={tip} aria-label={u ? t("GameBanana: {name}", { name: u.name }) : t("Sign in to GameBanana")}
      onClick={(e) => click(e, true)} onContextMenu={ctx}>
      <Picture src={u?.avatar} />
    </button>
  );
}
