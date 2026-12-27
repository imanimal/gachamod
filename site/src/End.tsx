import { memo } from "react";
import Credits from "./Credits";
import Out from "./Out";
import { useSupporters } from "./release";
import { tie } from "./tie";
import { DOWNLOAD, FAQ, FIXED_BY, KOFI, LABEL, MANAGERS, MOVES, REPO } from "./words";
import wordmarkUrl from "./wordmark.svg";

/** Below the screens comes an ordinary page, which scrolls freely: questions, support, and whose mods the pictures show, then the footer. */
export const End = memo(function End() {
  const supporters = useSupporters();
  return (
    <div className="rest" id="rest" data-screen>
      <section className="wrap split" id="faq" aria-labelledby="faq-title">
        <h2 id="faq-title" className="display title">Questions</h2>
        <div className="faq">
          {FAQ.map((f) => <details key={f.id} id={f.id}><summary>{f.q}</summary><p>{typeof f.a === "string" ? tie(f.a) : f.a}</p></details>)}
        </div>
      </section>
      <section className="wrap support" id="support" aria-labelledby="support-title">
        <h2 id="support-title">Support</h2>
        <div>
          <p>Help, I&apos;m poor! I make gachamod on my own for free, so if you want to throw something my way, there&apos;s a Ko-fi. If you want to be credited somewhere (anywhere, I don&apos;t care), just put it in your donation message!</p>
          {supporters.length > 0 && <ul className="supporters">{supporters.map((s) => <li key={s.name}>{s.link ? <Out href={s.link}>{s.name}</Out> : s.name}</li>)}</ul>}
        </div>
        <Out className="btn" href={KOFI}>Leave a tip on Ko-fi</Out>
      </section>
      <section className="wrap support" id="fixers" aria-labelledby="fixers-title">
        <h2 id="fixers-title">Fixes</h2>
        <div>
          <p>When a patch breaks a mod, gachamod fixes that with help from the community. Thank&nbsp;you!</p>
          <ul className="fixers">{FIXED_BY.map((f) => <li key={f.game}>{f.game}: {f.people.map(([name, link, kofi], i) => <span key={name}>{i > 0 && ", "}<Out href={link}>{name}</Out>{kofi && <> (<Out href={kofi}>Ko-fi</Out>)</>}</span>)}</li>)}</ul>
        </div>
      </section>
      <Credits />
    </div>
  );
});

export const Footer = memo(function Footer({ onDownload }: { onDownload: () => void }) {
  return (
    <footer className="footer-wrap">
      <div className="wrap footer">
      <div className="footer-brand">
        <img src={wordmarkUrl} alt="gachamod" width={108} height={24} />
        <p>{LABEL}</p>
      </div>
      <nav aria-label="gachamod">
        <h2>gachamod</h2>
        <a href={DOWNLOAD} onClick={onDownload}>Download</a>
        <Out href={`${REPO}/releases`}>Release notes</Out>
        <a href="#start">Get started</a>
        <a href="#safe">Before you install</a>
      </nav>
      <nav aria-label="Project">
        <h2>Project</h2>
        <Out href={REPO}>GitHub</Out>
        <Out href={`${REPO}/issues`}>Report a problem</Out>
        <Out href={KOFI}>Ko-fi</Out>
        <Out href={`${REPO}/blob/main/LICENSE`}>License (CC BY-ND 4.0)</Out>
        <a href="#credits">Credits</a>
      </nav>
      <p className="footer-small" id="managers">* gachamod brings mods over from basically any manager: {MANAGERS.join(", ")}. Mods from {MOVES.join(" and ")} move out of those instead of being copied, and that can&apos;t be&nbsp;undone.</p>
      <p className="footer-small">Not affiliated with GameBanana or any game company. Game names and icons belong to their owners.</p>
      </div>
    </footer>
  );
});
