// Where to pay a mod creator (Patreon, Ko-fi, Boosty and the like), so their page in the app can lead with it. Read from
// the donation and contact fields on their GameBanana profile and from links in their mod descriptions. Only known
// sites count, every link is rebuilt from the site and the creator's handle (so nothing else from a description reaches
// the browser), and a description link has to look like the creator's own (pickSupport). Owner: BROWSE area.

export type SupportSite =
  | "patreon" | "kofi" | "bmac" | "paypal" | "fanbox" | "boosty" | "afdian" | "subscribestar" | "gumroad" | "github"
  | "liberapay" | "wishlist";

export interface SupportLink {
  site: SupportSite;
  /** The page to open, always https and built from `handle`. */
  url: string;
  /** Who the page belongs to on that site, lower case ("lewd_lad"). */
  handle: string;
  /** The mod whose description it came from; null when it is on their GameBanana profile. */
  from: { id: number; name: string } | null;
}

/** Site names as the sites write them (not translated). The wishlist's label is translated where it shows. */
export const SITE_NAMES: Record<SupportSite, string> = {
  patreon: "Patreon", kofi: "Ko-fi", bmac: "Buy Me a Coffee", paypal: "PayPal", fanbox: "Fanbox", boosty: "Boosty",
  afdian: "Afdian", subscribestar: "SubscribeStar", gumroad: "Gumroad", github: "GitHub Sponsors", liberapay: "Liberapay",
  wishlist: "Amazon",
};

/** First path parts that are a site's own pages, not a creator. */
const RESERVED: Partial<Record<SupportSite, Set<string>>> = {
  patreon: new Set(["posts", "login", "signup", "home", "about", "explore", "search", "messages", "settings", "notifications", "checkout", "file", "policy", "product", "collection", "creators", "pricing", "apps", "api", "m", "join", "c", "cw", "user", "bepatron"]),
  kofi: new Set(["s", "post", "album", "i", "home", "explore", "manage", "account", "login", "signup", "about", "blog", "gold", "features", "shop", "summary"]),
  bmac: new Set(["p", "explore", "about", "login", "signup", "faq", "dashboard", "brand", "privacy-policy", "terms"]),
  boosty: new Set(["app", "auth", "about", "login", "posts", "media"]),
  subscribestar: new Set(["posts", "login", "signup", "about", "terms", "contact", "creators", "search"]),
  gumroad: new Set(["l", "d", "discover", "login", "signup", "features", "pricing", "about", "help", "blog", "checkout", "library"]),
  liberapay: new Set(["about", "explore", "sign-in", "sign-up", "search", "for"]),
};

const HANDLE = /^[\w.-]{1,64}$/;
const ID = /^[A-Za-z0-9_-]{1,64}$/;

function link(site: SupportSite, handle: string | null | undefined, url: (h: string) => string, from: SupportLink["from"], re = HANDLE): SupportLink | null {
  const h = (handle ?? "").trim();
  if (!re.test(h) || /^[.-]+$/.test(h) || RESERVED[site]?.has(h.toLowerCase())) return null;
  return { site, handle: h.toLowerCase(), url: url(h), from };
}

/** A support page from a link, with or without https:// ("www.patreon.com/Lewd_Lad"), or null when it isn't on a known
 *  site or points at one post or product rather than the creator. */
export function supportLink(raw: string, from: SupportLink["from"] = null): SupportLink | null {
  let s = (raw ?? "").trim().replace(/&amp;/gi, "&").replace(/[.,!?;:]+$/, "");
  if (!s) return null;
  if (!/^https?:\/\//i.test(s)) {
    if (!/^[a-z0-9-]+(\.[a-z0-9-]+)+(\/|$)/i.test(s)) return null;
    s = `https://${s}`;
  }
  let u: URL;
  try { u = new URL(s); } catch { return null; }
  const host = u.hostname.toLowerCase().replace(/^(www|m)\./, "");
  let parts: string[];
  try { parts = u.pathname.split("/").filter(Boolean).map((p) => decodeURIComponent(p)); } catch { return null; }
  const [first = "", second = ""] = parts;
  const q = (k: string) => u.searchParams.get(k);

  if (host === "patreon.com") {
    const f = first.toLowerCase();
    if (f === "user" || f === "bepatron") return link("patreon", q("u"), (h) => `https://www.patreon.com/user?u=${h}`, from, /^\d{1,20}$/);
    return link("patreon", f === "c" || f === "cw" || f === "join" ? second : first, (h) => `https://www.patreon.com/${h}`, from);
  }
  if (host === "ko-fi.com") return link("kofi", first, (h) => `https://ko-fi.com/${h}`, from);
  if (host === "buymeacoffee.com" || host === "coff.ee") return link("bmac", first, (h) => `https://buymeacoffee.com/${h}`, from);
  if (host === "paypal.me") return link("paypal", first, (h) => `https://paypal.me/${h}`, from);
  if (host === "paypal.com") {
    if (first.toLowerCase() === "paypalme") return link("paypal", second, (h) => `https://paypal.me/${h}`, from);
    const button = q("hosted_button_id");
    if (button) return link("paypal", button, (h) => `https://www.paypal.com/donate/?hosted_button_id=${h}`, from, ID);
    return null;
  }
  if (host === "fanbox.cc") return first.startsWith("@") ? link("fanbox", first.slice(1), (h) => `https://${h.toLowerCase()}.fanbox.cc/`, from) : null;
  if (host.endsWith(".fanbox.cc")) {
    const h = host.slice(0, -".fanbox.cc".length);
    return ["api", "s", "downloads", "www"].includes(h) || h.includes(".") ? null : link("fanbox", h, (x) => `https://${x}.fanbox.cc/`, from);
  }
  if (host === "boosty.to") return link("boosty", first, (h) => `https://boosty.to/${h}`, from);
  if (host === "afdian.com" || host === "afdian.net" || host === "ifdian.net") {
    const h = first === "a" ? second : first.startsWith("@") ? first.slice(1) : "";
    return link("afdian", h, (x) => `https://afdian.com/a/${x}`, from);
  }
  if (host === "subscribestar.com" || host === "subscribestar.adult") return link("subscribestar", first, (h) => `https://${host}/${h}`, from);
  if (host === "gumroad.com") return link("gumroad", first, (h) => `https://${h.toLowerCase()}.gumroad.com/`, from);
  if (host.endsWith(".gumroad.com")) {
    const h = host.slice(0, -".gumroad.com".length);
    return ["app", "api", "help", "assets", "public-files", "www"].includes(h) || h.includes(".") ? null : link("gumroad", h, (x) => `https://${x}.gumroad.com/`, from);
  }
  if (host === "github.com") return first.toLowerCase() === "sponsors" ? link("github", second, (h) => `https://github.com/sponsors/${h}`, from) : null;
  if (host === "liberapay.com") return link("liberapay", first, (h) => `https://liberapay.com/${h}`, from);
  if (/^(smile\.)?amazon\.[a-z]{2,3}(\.[a-z]{2})?$/.test(host)) {
    const at = parts.findIndex((p) => p.toLowerCase() === "wishlist");
    if (at < 0) return null;
    const id = parts[at + 1]?.toLowerCase() === "ls" ? parts[at + 2] : parts[at + 1];
    const site = u.hostname.toLowerCase();
    return link("wishlist", id, (h) => `https://${site}/hz/wishlist/ls/${h}`, from, ID);
  }
  return null;
}

const HOSTS = String.raw`patreon\.com|ko-fi\.com|buymeacoffee\.com|coff\.ee|paypal\.me|paypal\.com|fanbox\.cc|boosty\.to|afdian\.(?:com|net)|ifdian\.net|subscribestar\.(?:com|adult)|gumroad\.com|github\.com|liberapay\.com|amazon\.[a-z]{2,3}(?:\.[a-z]{2})?`;
const FIND = new RegExp(String.raw`(?<![\w.@/-])(?:https?:\/\/)?(?:[a-z0-9-]+\.)*(?:${HOSTS})(?:\/[^\s"'<>()\[\]{}]*)?`, "gi");

/** Support pages linked in a mod description (GameBanana's HTML), in the order they appear, each once. */
export function supportInHtml(html: string, from: SupportLink["from"] = null): SupportLink[] {
  const text = (html ?? "").replace(/&nbsp;/gi, " ").replace(/&quot;/gi, '"').replace(/&#0*39;/g, "'").replace(/&amp;/gi, "&");
  const out: SupportLink[] = [];
  for (const m of text.matchAll(FIND)) {
    const l = supportLink(m[0], from);
    if (l && !out.some((o) => o.site === l.site && o.handle === l.handle)) out.push(l);
  }
  return out;
}

type Json = Record<string, unknown>;
const rows = (v: unknown): Json[] => (Array.isArray(v) ? v.filter((x): x is Json => !!x && typeof x === "object") : []);
const text = (v: unknown) => (typeof v === "string" ? v : "");

/** Support pages on a GameBanana profile: its donation methods first ("Patreon Profile", "Ko-fi Profile", "Boosty"),
 *  then contact lines that lead to a support site ("Patreon: lewd_lad", "FANBOX", a personal site on fanbox.cc).
 *  Lines that aren't such a link ("Discord", "Donate in the form of Discord Nitro") are left out. */
export function profileSupport(donations: unknown, contacts: unknown): SupportLink[] {
  const out: SupportLink[] = [];
  for (const r of [...rows(donations), ...rows(contacts)]) {
    // the contact template's link ("https://www.patreon.com/%VALUE%" filled in) when there is one, else the value
    const href = /href="([^"]+)"/i.exec(text(r._sFormattedValue))?.[1];
    const l = (href ? supportLink(href) : null) ?? supportLink(text(r._sValue));
    if (l && !out.some((o) => o.site === l.site)) out.push(l);
  }
  return out;
}

/** A name to compare: lower case letters and digits only ("Lewd_Lad" and "lewdlad" match). */
const key = (s: string) => s.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, "");

function longestCommon(a: string, b: string): number {
  let best = 0;
  const row = new Array<number>(b.length + 1).fill(0);
  for (let i = 1; i <= a.length; i++) {
    let prev = 0;
    for (let j = 1; j <= b.length; j++) {
      const here = row[j]!;
      row[j] = a[i - 1] === b[j - 1] ? prev + 1 : 0;
      if (row[j]! > best) best = row[j]!;
      prev = here;
    }
  }
  return best;
}

/** A handle that reads as this name: the same, one inside the other, or sharing most of the shorter one
 *  ("monsoon17" for monsoon04). */
export function handleLooksLike(handle: string, name: string): boolean {
  const a = key(handle), b = key(name);
  const short = Math.min(a.length, b.length);
  if (!short) return false;
  if (a === b) return true;
  if (short < 4) return false;
  if (a.includes(b) || b.includes(a)) return true;
  const common = longestCommon(a, b);
  return common >= 5 && common >= short * 0.6;
}

/** The links a creator page offers, profile first, at most five. A link from a description only counts when nothing on
 *  their profile is on that site and it looks like theirs: the handle reads as their name or matches a handle on their
 *  profile, or it is in two or more of their descriptions. That keeps out a collaborator's Patreon named once in a
 *  credit. `described`: what supportInHtml found in each of their mods, newest first. */
export function pickSupport(profile: SupportLink[], described: Array<{ links: SupportLink[] }>, name: string): SupportLink[] {
  const out: SupportLink[] = [];
  for (const l of profile) if (!out.some((o) => o.site === l.site)) out.push(l);
  const handles = new Set(out.map((l) => key(l.handle)));
  const seen = new Map<string, { link: SupportLink; mods: number }>();
  for (const d of described) {
    const here = new Set<string>();
    for (const l of d.links) {
      const k = `${l.site}:${l.handle}`;
      if (here.has(k)) continue;
      here.add(k);
      const e = seen.get(k);
      if (e) e.mods++;
      else seen.set(k, { link: l, mods: 1 });
    }
  }
  for (const { link: l, mods } of [...seen.values()].sort((a, b) => b.mods - a.mods)) {
    if (out.some((o) => o.site === l.site)) continue;
    if (mods >= 2 || handleLooksLike(l.handle, name) || handles.has(key(l.handle))) out.push(l);
  }
  return out.slice(0, 5);
}

/** The link as it reads in a tip: no https://, www. or trailing slash ("patreon.com/lewd_lad"). */
export function shortUrl(url: string): string {
  return url.replace(/^https:\/\/(www\.)?/, "").replace(/\/$/, "");
}
