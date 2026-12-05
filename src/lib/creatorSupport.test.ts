// Tests for finding a creator's support pages: which links count, how they're rebuilt, and which description links are
// trusted as the creator's own. Profile rows are shaped like GameBanana's Member/<id>/ProfilePage answers.
import { describe, expect, it } from "vitest";
import { handleLooksLike, pickSupport, profileSupport, supportInHtml, supportLink } from "./creatorSupport";

const row = (title: string, value: string, href?: string) => ({
  _sTitle: title, _sValue: value, ...(href ? { _sFormattedValue: `<a target="_blank" href="${href}">${value}</a>` } : {}),
});

describe("supportLink", () => {
  it("reads profile pages on each site", () => {
    expect(supportLink("https://www.patreon.com/Lewd_Lad")).toMatchObject({ site: "patreon", handle: "lewd_lad", url: "https://www.patreon.com/Lewd_Lad" });
    expect(supportLink("www.patreon.com/c/monsoon17")).toMatchObject({ site: "patreon", handle: "monsoon17" });
    expect(supportLink("https://www.patreon.com/user?u=12345")).toMatchObject({ handle: "12345", url: "https://www.patreon.com/user?u=12345" });
    expect(supportLink("https://ko-fi.com/silentnightsound")).toMatchObject({ site: "kofi", url: "https://ko-fi.com/silentnightsound" });
    expect(supportLink("https://boosty.to/dixiao")).toMatchObject({ site: "boosty", handle: "dixiao" });
    expect(supportLink("monsoon.fanbox.cc/")).toMatchObject({ site: "fanbox", url: "https://monsoon.fanbox.cc/" });
    expect(supportLink("https://www.fanbox.cc/@lewdlad")).toMatchObject({ site: "fanbox", url: "https://lewdlad.fanbox.cc/" });
    expect(supportLink("https://paypal.me/someone")).toMatchObject({ site: "paypal", url: "https://paypal.me/someone" });
    expect(supportLink("https://www.paypal.com/donate/?hosted_button_id=ABC123&locale=en")).toMatchObject({ url: "https://www.paypal.com/donate/?hosted_button_id=ABC123" });
    expect(supportLink("https://afdian.com/a/maker")).toMatchObject({ site: "afdian", handle: "maker" });
    expect(supportLink("https://github.com/sponsors/someone")).toMatchObject({ site: "github" });
    expect(supportLink("https://www.amazon.jp/hz/wishlist/ls/17YHG4Q9OWCIA?ref_=wl_share")).toMatchObject({ site: "wishlist", url: "https://www.amazon.jp/hz/wishlist/ls/17YHG4Q9OWCIA" });
  });

  it("leaves out posts, products, other sites and lookalike hosts", () => {
    for (const s of [
      "https://www.patreon.com/posts/early-access-123", "https://ko-fi.com/s/abc123", "https://gumroad.com/l/thing",
      "https://github.com/someone", "https://discord.gg/agmg", "https://twitter.com/someone", "https://notpatreon.com/x",
      "https://patreon.com.evil.example/x", "https://www.amazon.com/dp/B000", "SilentNightSound#7430", "dixiao", "",
    ]) expect(supportLink(s), s).toBeNull();
  });

  it("never passes characters a shell would act on", () => {
    expect(supportLink("https://ko-fi.com/a&calc")).toBeNull();
    expect(supportLink("https://www.patreon.com/user?u=1&x=2")?.url).toBe("https://www.patreon.com/user?u=1");
    expect(supportLink("https://ko-fi.com/%25PATH%25")).toBeNull();
  });
});

describe("supportInHtml", () => {
  it("finds linked and bare links once each, without trailing punctuation", () => {
    const html = `Support me: <a href="https://www.patreon.com/Exce">patreon.com/Exce</a>. Also ko-fi.com/exce!<br>`
      + `Credits: <a href="https://github.com/SilentNightSound/GI-Model-Importer">GIMI</a> https://discord.gg/x`;
    const found = supportInHtml(html, { id: 1, name: "Bunny" });
    expect(found.map((l) => `${l.site}:${l.handle}`)).toEqual(["patreon:exce", "kofi:exce"]);
    expect(found[0]!.from).toEqual({ id: 1, name: "Bunny" });
  });

  it("reads &amp; in links and skips links inside other words", () => {
    expect(supportInHtml(`<a href="https://www.paypal.com/donate/?hosted_button_id=XY12&amp;source=url">PayPal</a>`)[0]?.url)
      .toBe("https://www.paypal.com/donate/?hosted_button_id=XY12");
    expect(supportInHtml("mail me at me@patreon.com")).toEqual([]);
  });
});

describe("profileSupport", () => {
  it("takes donation methods first, one per site, and contacts that lead to a support site", () => {
    const links = profileSupport(
      [row("Patreon Profile", "https://www.patreon.com/Lewd_Lad")],
      [
        row("Patreon", "lewd_lad", "https://www.patreon.com/lewd_lad"),
        row("Patreon Link", "www.patreon.com/Lewd_Lad"),
        row("Twitter/X", "LewdLadModding", "https://twitter.com/LewdLadModding"),
        row("FANBOX", "https://lewdlad.fanbox.cc/"),
        row("Discord", "Relia in AGMG!"),
      ],
    );
    expect(links.map((l) => l.site)).toEqual(["patreon", "fanbox"]);
  });

  it("skips donation methods that aren't links", () => {
    expect(profileSupport([row("Donate in the form of Discord Nitro", "dixiao"), row("Boosty", "https://boosty.to/dixiao")], []).map((l) => l.site)).toEqual(["boosty"]);
  });
});

describe("pickSupport", () => {
  const kofi = (h: string) => supportLink(`https://ko-fi.com/${h}`, { id: 9, name: "Mod" })!;
  const patreon = (h: string) => supportLink(`https://www.patreon.com/${h}`, { id: 9, name: "Mod" })!;

  it("keeps the profile's link over a description's on the same site", () => {
    const out = pickSupport([patreon("TRelia")], [{ links: [patreon("someoneelse")] }, { links: [patreon("someoneelse")] }], "Himemary");
    expect(out.map((l) => l.handle)).toEqual(["trelia"]);
  });

  it("trusts a description link that reads as their name", () => {
    expect(pickSupport([], [{ links: [kofi("Lewd_Lad")] }], "lewdlad").map((l) => l.site)).toEqual(["kofi"]);
  });

  it("trusts a link named in two descriptions, not a credit named once", () => {
    expect(pickSupport([], [{ links: [kofi("thiccrelia")] }], "Himemary")).toEqual([]);
    expect(pickSupport([], [{ links: [kofi("thiccrelia")] }, { links: [kofi("thiccrelia")] }], "Himemary").map((l) => l.handle)).toEqual(["thiccrelia"]);
  });

  it("trusts a handle that matches one on their profile", () => {
    expect(pickSupport([patreon("sinsofseven")], [{ links: [kofi("sinsofseven")] }], "Someone").map((l) => l.site)).toEqual(["patreon", "kofi"]);
  });
});

describe("handleLooksLike", () => {
  it("matches the same name written differently, not short overlaps", () => {
    expect(handleLooksLike("lewd_lad", "LewdLad")).toBe(true);
    expect(handleLooksLike("monsoon17", "monsoon04")).toBe(true);
    expect(handleLooksLike("thiccrelia", "Himemary")).toBe(false);
    expect(handleLooksLike("khalidmods", "Ali")).toBe(false);
  });
});
