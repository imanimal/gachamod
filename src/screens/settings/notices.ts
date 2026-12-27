// THIRD-PARTY-NOTICES.md as the list behind Settings, About, Licences. scripts/notices.mjs writes the file: "## " a
// section, "- [name](address): licence. note" an entry, and under "### " entries the ~~~~ block with the text they share.

export interface Notice { name: string; url: string; licence: string; note: string; texts: string[] }
export interface NoticeSection { title: string; entries: Notice[] }

export function parseNotices(file: string): NoticeSection[] {
  const sections: Array<{ title: string; entries: Map<string, Notice> }> = [];
  let group: Notice[] = [];
  let text: string[] | null = null;
  for (const line of file.replaceAll("\r\n", "\n").split("\n")) {
    if (text) {
      if (line !== "~~~~") { text.push(line); continue; }
      for (const e of group) e.texts.push(text.join("\n"));
      text = null;
      group = [];
      continue;
    }
    const last = sections.at(-1);
    const m = /^- \[(.+?)\]\((.+?)\): (.+?)(?:\. (.*))?$/.exec(line);
    if (line === "~~~~text") text = [];
    else if (line.startsWith("## ")) { sections.push({ title: line.slice(3), entries: new Map() }); group = []; }
    else if (line.startsWith("### ")) group = [];
    else if (m && last) {
      // an entry with two texts is listed once above each
      const e = last.entries.get(m[1]!) ?? { name: m[1]!, url: m[2]!, licence: m[3]!, note: m[4] ?? "", texts: [] };
      last.entries.set(e.name, e);
      group.push(e);
    }
  }
  return sections.map((s) => ({ title: s.title, entries: [...s.entries.values()].sort((a, b) => a.name.localeCompare(b.name, "en")) }));
}

/** The entries whose name, licence, note or section has every word of `query`, by section. */
export function findNotices(sections: NoticeSection[], query: string, label: (title: string) => string): NoticeSection[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  return sections.map((s) => ({
    title: s.title,
    entries: s.entries.filter((e) => {
      const all = `${e.name} ${e.licence} ${e.note} ${s.title} ${label(s.title)}`.toLowerCase();
      return words.every((w) => all.includes(w));
    }),
  })).filter((s) => s.entries.length > 0);
}
