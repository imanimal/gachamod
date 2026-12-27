import { describe, expect, it } from "vitest";
import { MENU_ROWS, rare, splitMore, type MenuEntry, type MenuItem } from "./ContextMenu";

type Row = MenuItem | "-" | { header: string };
const rows = (entries: MenuEntry[]) => entries.filter((e): e is Row => !!e);
const labels = (list: Row[]) => list.map((r) => (r === "-" ? "-" : "header" in r ? `#${r.header}` : r.label));
const item = (label: string): MenuItem => ({ label });

describe("splitMore", () => {
  it("leaves a short menu whole", () => {
    const { shown, rest } = splitMore(rows([item("a"), "-", item("b")]));
    expect(labels(shown)).toEqual(["a", "-", "b"]);
    expect(rest).toEqual([]);
  });

  it("shows the first seven items and puts the rest behind Show more", () => {
    const list = rows([item("1"), item("2"), "-", item("3"), item("4"), item("5"), item("6"), "-", item("7"), item("8"), item("9")]);
    const { shown, rest } = splitMore(list);
    expect(shown.filter((r) => r !== "-" && !("header" in r))).toHaveLength(MENU_ROWS);
    expect(labels(shown)).toEqual(["1", "2", "-", "3", "4", "5", "6", "-", "7"]);
    expect(labels(rest)).toEqual(["8", "9"]);
  });

  it("keeps rare items behind Show more even in a short menu, in their order", () => {
    const list = rows([item("Turn on"), ...rare(item("Tags"), "-", item("Favourite")), "-", item("Move to trash")]);
    const { shown, rest } = splitMore(list);
    expect(labels(shown)).toEqual(["Turn on", "-", "Move to trash"]);
    expect(labels(rest)).toEqual(["Tags", "-", "Favourite"]);
  });

  it("always shows the red entry, at its place at the end", () => {
    const list = rows([...["1", "2", "3", "4", "5", "6", "7", "8"].map(item), "-", ...rare(item("Tags")), "-", { ...item("Delete"), danger: true }]);
    const { shown, rest } = splitMore(list);
    expect(labels(shown)).toEqual(["1", "2", "3", "4", "5", "6", "-", "Delete"]);
    expect(labels(rest)).toEqual(["7", "8", "-", "Tags"]);
  });

  it("moves a header with the item under it and drops stray lines", () => {
    const list = rows([{ header: "2 mods selected" }, item("Turn on"), "-", { header: "Rare" }, ...rare(item("x"))]);
    const { shown, rest } = splitMore(list);
    expect(labels(shown)).toEqual(["#2 mods selected", "Turn on"]);
    expect(labels(rest)).toEqual(["#Rare", "x"]);
  });

  it("splits at the limit it is given", () => {
    const { rest } = splitMore(rows([item("a"), item("b")]), 1);
    expect(labels(rest)).toEqual(["b"]);
  });
});
