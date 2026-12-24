import { memo, type CSSProperties } from "react";
import Capsule from "./Capsule";
import Compare from "./Compare";
import { Card } from "./Features";
import type { Look } from "./games";
import MetalButton from "./MetalButton";
import Out from "./Out";
import type { Release } from "./release";
import { tie } from "./tie";
import Title from "./Title";
import { BIG_CARDS, CHIPS, DOWNLOAD, MANAGERS, MOVES, PLAIN, REPO, RISKS, SMALL_CARDS, STEPS } from "./words";

const beat = (i: number) => ({ "--i": i }) as CSSProperties;

/** The screens after the theme screen, one thing on each. */
export default memo(function Story({ picked, still, live, rel, onDownload }: {
  picked: Look | null; still: boolean; live: boolean; rel: Release; onDownload: () => void;
}) {
  const [toggles, profiles, keys, drag] = SMALL_CARDS;
  return (
    <>
      <Compare />

      {BIG_CARDS.map((c, i) => (
        <section key={c.id} className="screen" id={i ? c.id : "features"} data-screen data-reveal aria-labelledby={`${c.id}-title`}>
          <Card card={c} picked={picked} still={still} label={i ? undefined : "What it does"} />
        </section>
      ))}

      <section className="screen" id="switching" data-screen data-reveal aria-labelledby="switching-title">
        <div className="stage band">
          <Title id="switching-title" lines={`${MANAGERS.length} managers so far`} data-float="1" />
          <div className="managers" data-float="2">
            <ul role="list">{MANAGERS.map((m, i) => <li key={m} data-rise style={beat(3 + (i % 10) * 0.6)}><span>{m}{MOVES.includes(m) && <sup>*</sup>}</span></li>)}</ul>
            <p className="note" data-rise style={beat(9)}>* Mods move out of these two instead of being copied, and that can&apos;t be&nbsp;undone.</p>
          </div>
        </div>
      </section>

      <section className="screen start" id="start" data-screen data-reveal aria-labelledby="start-title">
        <div className="start-head" data-float="1">
          <div>
            <Title id="start-title" lines="Modding for the first time" />
          </div>
          <div data-pop style={beat(6)}><MetalButton href={DOWNLOAD} onClick={onDownload} live={live}>Download for Windows</MetalButton></div>
        </div>
        <ol className="steps" data-float="2">
          {STEPS.map((s, i) => (
            <li key={s.title} data-rise style={beat(4 + i * 2)}>
              <span className="step-n" aria-hidden="true">{i + 1}</span>
              <h3>{tie(s.title)}</h3>
              <p>{tie(s.text)}</p>
            </li>
          ))}
        </ol>
      </section>

      <section className="screen more" id="more" data-screen data-reveal aria-labelledby="more-title">
        <Title id="more-title" lines="Once you have a few mods" data-float="1" />
        <div className="pair">
          <Card as="h3" card={toggles} picked={picked} still={still} />
          <Card as="h3" card={profiles} picked={picked} still={still} />
        </div>
      </section>
      <section className="screen more" id="more-keys" data-screen data-reveal aria-label="Keys, dragging and the rest">
        <div className="pair">
          <Card as="h3" card={keys} picked={picked} still={still} />
          <Card as="h3" card={drag} picked={picked} still={still} />
        </div>
        <dl className="plain" data-float="1">
          {PLAIN.map((p, i) => <div key={p.title} data-rise style={beat(4 + i)}><dt>{p.title}</dt><dd>{tie(p.text)}</dd></div>)}
        </dl>
        <ul className="chips" data-float="1">{CHIPS.map((c, i) => <li key={c} data-rise style={beat(7 + i)}>{c}</li>)}</ul>
      </section>

      <section className="screen" id="safe" data-screen data-reveal aria-labelledby="safe-title">
        <div className="risks">
          <div className="risks-head" data-float="1">
            <Title id="safe-title" lines="Before you install" />
            <p className="line" data-rise style={beat(4)}>What can go wrong, and what gachamod does on your&nbsp;PC.</p>
          </div>
          {RISKS.map((r, i) => <div key={r.id} id={r.id} className="risk" data-float="2"><h3 data-rise style={beat(3 + i)}>{r.title}</h3><p data-rise style={beat(3.5 + i)}>{typeof r.text === "string" ? tie(r.text) : r.text}</p></div>)}
        </div>
      </section>

      <section className="screen" id="download" data-screen data-reveal aria-labelledby="get-title">
        <div className="get stage">
          <div className="get-text" data-float="1">
            <Title id="get-title" lines="Get gachamod" />
            <div className="cta" data-pop style={beat(3)}>
              <MetalButton href={DOWNLOAD} onClick={onDownload} live={live}>Download for Windows</MetalButton>
              <Out className="text-link" href={`${REPO}/releases`}>Release notes</Out>
            </div>
            <div data-rise style={beat(5)}>
              <p className="meta">v{rel.version}, {rel.date}. {rel.sizeMb} MB. Free.</p>
              <p className="get-risk">Mods are against these games&apos; rules. <a href="#bans">Here&apos;s what that means for&nbsp;you</a>.</p>
            </div>
          </div>
          <div className="get-ball" data-float="3"><Capsule className="get-mark" /></div>
        </div>
      </section>
    </>
  );
});
