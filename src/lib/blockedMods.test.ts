import { describe, expect, it } from "vitest";
import { isBlocked, isBlockedLink, isBlockedRecord, withoutBlocked } from "./blockedMods";

const ID = 756968, mod = (id: number, more = {}) => ({ _idRow: id, _sModelName: "Mod", _sName: `m${id}`, _sProfileUrl: `https://gamebanana.com/mods/${id}`, ...more });

describe("a blocked mod", () => {
  it("is known by its number and every link to it", () => {
    expect(isBlocked(ID) && isBlocked(String(ID)) && !isBlocked(ID + 1) && !isBlocked(null)).toBe(true);
    for (const url of [`https://gamebanana.com/mods/${ID}`, `https://gamebanana.com/mods/download/${ID}`, `https://gamebanana.com/mods/${ID}?tab=files`, `https://gamebanana.com/apiv11/Mod/${ID}/ProfilePage`]) expect(isBlockedLink(url), url).toBe(true);
    for (const url of [`https://gamebanana.com/mods/${ID}1`, `https://gamebanana.com/members/${ID}`, `https://gamebanana.com/tools/${ID}`, "https://gamebanana.com/"]) expect(isBlockedLink(url), url).toBe(false);
  });
  it("leaves every kind of answer, and the number over the list", () => {
    expect(withoutBlocked({ _aMetadata: { _nRecordCount: 2 }, _aRecords: [mod(ID), mod(5)] })).toEqual({ _aMetadata: { _nRecordCount: 2, _nHidden: 1 }, _aRecords: [mod(5)] });
    expect(withoutBlocked({ _aMetadata: { _nRecordCount: 1 }, _aRecords: [mod(5)] })).toEqual({ _aMetadata: { _nRecordCount: 1 }, _aRecords: [mod(5)] });
    expect(withoutBlocked([mod(5), mod(ID)])).toEqual([mod(5)]);
    expect(withoutBlocked({ [ID]: { _idRow: ID, _sName: "x" }, 5: { _idRow: 5, _sName: "y" } }, true)).toEqual({ 5: { _idRow: 5, _sName: "y" } });
    expect(withoutBlocked([{ period: "today", card: { id: ID, url: `https://gamebanana.com/mods/${ID}` } }, { period: "week", card: { id: 5, url: "https://gamebanana.com/mods/5" } }]).filter((x) => x.card)).toHaveLength(1);
  });
  it("takes nobody with the same number along", () => {
    const member = { _idRow: ID, _sName: "someone", _sProfileUrl: `https://gamebanana.com/members/${ID}` }, file = { _idRow: ID, _sFile: "a.zip" };
    expect(withoutBlocked({ _aSubmitter: member, _aFiles: [file] })).toEqual({ _aSubmitter: member, _aFiles: [file] });
  });
});

describe("Alf's mods for adults, also the ones that come later", () => {
  const sub = { _aSubCategory: { _sName: "Alf", _sProfileUrl: "https://gamebanana.com/mods/cats/52708" } }, cat = { _aCategory: { _idRow: 52708, _sName: "Alf" } };
  const sp = { _aGame: { _idRow: 24145 } }, gone = (more: object) => isBlockedRecord(mod(Math.floor(9e6 + Math.random() * 1e6), more));
  it("go by the category, however the answer marks them", () => {
    expect(gone({ ...sub, _bHasContentRatings: true, _sInitialVisibility: "warn" })).toBe(true);
    expect(gone({ ...cat, _bIsNsfw: true })).toBe(true);
    expect(gone({ ...cat, _aContentRatings: { sa: "Skimpy Attire" } })).toBe(true);
    expect(gone({ ...cat }), "an answer that doesn't say").toBe(true);
  });
  it("go by the name when they are filed elsewhere, in Silver Palace only", () => {
    expect(gone({ ...sp, _sName: "Alf x Munin swimsuit", _bIsNsfw: true })).toBe(true);
    expect(gone({ _aGame: { _idRow: 19567 }, _sName: "Alf plush", _bIsNsfw: true })).toBe(false);
    expect(gone({ ...sp, _sName: "Alfred's coat", _bIsNsfw: true })).toBe(false);
  });
  it("a kept card goes too, and the number is known from then on", () => {
    const card = { id: 8800001, url: "https://gamebanana.com/mods/8800001", name: "New", category: { id: 52708, name: "Alf", icon: null }, nsfw: true };
    expect(withoutBlocked([card])).toEqual([]);
    expect(isBlocked(8800001) && isBlockedLink(card.url)).toBe(true);
  });
  it("the ones for everybody stay, and so do other characters'", () => {
    expect(gone({ ...sub, ...sp, _bHasContentRatings: false, _sInitialVisibility: "show" })).toBe(false);
    expect(gone({ ...cat, _bIsNsfw: false })).toBe(false);
    expect(gone({ ...sp, _aCategory: { _idRow: 52723, _sName: "Munin" }, _bIsNsfw: true })).toBe(false);
  });
});
