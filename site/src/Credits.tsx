import credits from "../../docs/brand/credits-site.json";
import Out from "./Out";
import { REPO } from "./words";

interface Person { name: string; role?: string; link?: string }
interface Shown { games: { name: string; mods: { name: string; link: string; people: Person[] }[] }[]; creators: Person[] }
/** Everyone whose mod shows in one of the page's pictures or clips. docs/brand/credits.mjs writes it. */
const SHOWN: Shown = credits;

const Who = ({ p }: { p: Person }) => <>{p.link ? <Out href={p.link}>{p.name}</Out> : p.name}{p.role && <small> ({p.role})</small>}</>;

export default function Credits() {
  return (
    <section className="wrap split credits" id="credits" aria-labelledby="credits-title">
      <div>
        <h2 id="credits-title" className="display title">Mods in the pictures</h2>
        <p>The app&apos;s pictures on this page are full of other people&apos;s mods. If you&apos;re interested in one, it&apos;ll be listed here. If one is yours and you want it out, <Out href={`${REPO}/issues`}>open an&nbsp;issue</Out> or contact me on discord: aanimal</p>
      </div>
      <div className="faq">
        {SHOWN.games.map((g) => (
          <details key={g.name}>
            <summary>{g.name}, {g.mods.length} {g.mods.length === 1 ? "mod" : "mods"}</summary>
            <ul>
              {g.mods.map((m) => <li key={m.link}><Out className="mod" href={m.link}>{m.name}</Out> by {m.people.map((p, i) => <span key={p.name}>{i > 0 && ", "}<Who p={p} /></span>)}</li>)}
            </ul>
          </details>
        ))}
        {SHOWN.creators.length > 0 && (
          <details>
            <summary>Creators whose name or picture shows without a mod</summary>
            <ul>{SHOWN.creators.map((p) => <li key={p.name}><Who p={p} /></li>)}</ul>
          </details>
        )}
        <p className="credits-all"><Out href={`${REPO}/blob/main/docs/brand/credits.md`}>Everyone, for every picture</Out></p>
      </div>
    </section>
  );
}
