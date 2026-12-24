import { useEffect, useState } from "react";
import { REPO } from "./words";

export interface Release { version: string; date: string; sizeMb: number }

// Shown until the GitHub API answers (and for good if it can't be reached).
const FALLBACK: Release = { version: "1.0.0-alpha.3", date: "2026-12-10", sizeMb: 24 };

/** The newest release on GitHub. */
export function useRelease(): Release {
  const [rel, setRel] = useState<Release>(FALLBACK);
  useEffect(() => {
    const ctl = new AbortController();
    const timer = setTimeout(() => ctl.abort(), 6000);
    fetch(REPO.replace("github.com", "api.github.com/repos") + "/releases/latest", { signal: ctl.signal })
      .then((r) => (r.ok ? r.json() : Promise.reject()))
      .then((j) => {
        const exe = (j.assets ?? []).find((a: { name: string }) => a.name === "gachamod-setup.exe");
        setRel({
          version: String(j.tag_name ?? "").replace(/^v/, "") || FALLBACK.version,
          date: String(j.published_at ?? "").slice(0, 10) || FALLBACK.date,
          sizeMb: exe ? Math.round(exe.size / 1e6) : FALLBACK.sizeMb,
        });
      })
      .catch(() => { /* keep the fallback */ })
      .finally(() => clearTimeout(timer));
    return () => { clearTimeout(timer); ctl.abort(); };
  }, []);
  return rel;
}

/** People who tipped on Ko-fi and said yes to being named (curated/supporters.json in the repo). */
export function useSupporters(): { name: string; link?: string }[] {
  const [list, setList] = useState<{ name: string; link?: string }[]>([]);
  useEffect(() => {
    fetch("https://raw.githubusercontent.com/imanimal/gachamod/main/curated/supporters.json").then((r) => (r.ok ? r.json() : Promise.reject()))
      .then((j) => setList(Array.isArray(j.supporters) ? j.supporters : []))
      .catch(() => setList([]));
  }, []);
  return list;
}
