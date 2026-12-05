// The GameBanana account at the top of the sidebar. Signed out, a click opens GameBanana's sign-in page over the app
// (lib/account.ts); signed in, it shows the GameBanana name and picture and a click opens a short menu. Folded, it's
// just the picture. Reuses the old player card's classes so game themes still dress it. Owner: SHELL area.
import type { CSSProperties, MouseEvent as ReactMouseEvent } from "react";
import { importFollowing, signIn, signOut, switchAccount, useAccount } from "../lib/account";
import { errorText, shell } from "../lib/api";
import { currentRoute, go, useGame } from "../lib/store";
import { Icon } from "../ui/Icon";
import { openMenu, type MenuEntry } from "../ui/ContextMenu";
import { toast } from "../ui/toast";
import { t } from "../lib/i18n";

const below = (el: Element) => { const r = el.getBoundingClientRect(); return { x: r.left, y: r.bottom + 4 }; };
const beside = (el: Element) => { const r = el.getBoundingClientRect(); return { x: r.right + 6, y: r.top }; };

function useAccountCard() {
  const acc = useAccount();
  const u = acc.user;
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
        ...(acc.via ? [{ label: t("Use another account"), icon: "user", title: t("Signs out here and opens GameBanana's sign-in page in a gachamod window"), onClick: () => void switchAccount() } satisfies MenuEntry] : []),
        { label: t("Sign out"), icon: "power", title: t("Your follows in gachamod stay"), onClick: () => void signOut() },
      ]
    : [{ label: t("Sign in to GameBanana"), icon: "user", onClick: () => void signIn() }];
  const click = (e: ReactMouseEvent<HTMLElement>, side: boolean) => {
    if (!u) { void signIn(); return; }
    openMenu(side ? beside(e.currentTarget) : below(e.currentTarget), menu());
  };
  const ctx = (e: ReactMouseEvent) => { e.preventDefault(); e.stopPropagation(); openMenu({ x: e.clientX, y: e.clientY }, menu()); };
  const tip = u ? t("Signed in to GameBanana as {name}. Click for more", { name: u.name })
    : acc.signing && acc.waitingIn ? t("Waiting for you to sign in on GameBanana's page in {browser}. Click to open it again", { browser: acc.waitingIn })
    : acc.signing ? t("GameBanana's sign-in page is open. Click to bring it back")
    : t("Sign in to GameBanana to follow creators and like mods from here");
  return { acc, u, click, ctx, tip };
}

function Picture({ src }: { src: string | null | undefined }) {
  return src ? <img src={src} alt="" draggable={false} referrerPolicy="no-referrer" /> : <Icon name="user" className="player-av-ph" />;
}

export function AccountCard() {
  const game = useGame();
  const { acc, u, click, ctx, tip } = useAccountCard();
  // short on purpose: the card is narrow in every theme, and the tip says the rest
  return (
    <button type="button" className="player-card acct-card" style={{ "--g-accent": game?.accent ?? "var(--accent)" } as CSSProperties}
      title={tip} onClick={(e) => click(e, false)} onContextMenu={ctx} aria-busy={acc.signing || undefined}>
      <span className="player-banner" aria-hidden="true" />
      <span className="player-av"><Picture src={u?.avatar} /></span>
      <span className="player-text">
        <span className="player-name">{u ? u.name : acc.signing ? t("Signing in") : t("Sign in")}</span>
        <span className="player-title">{acc.signing && <span className="spin" aria-hidden="true" />}GameBanana</span>
      </span>
    </button>
  );
}

/** The folded rail's version: the picture alone. */
export function MiniAccount() {
  const { u, click, ctx, tip } = useAccountCard();
  return (
    <button type="button" className="side-me" title={tip} aria-label={u ? t("GameBanana: {name}", { name: u.name }) : t("Sign in to GameBanana")}
      onClick={(e) => click(e, true)} onContextMenu={ctx}>
      <Picture src={u?.avatar} />
    </button>
  );
}
