import { tie } from "./tie";
import { COMPARE } from "./words";

/** Doing it by hand next to doing it with gachamod. A real table: the right column stands on a stage in the page's
 *  colours, and on a phone each row stacks, by hand first. */
export default function Compare() {
  return (
    <section className="screen" id="by-hand" data-screen data-reveal aria-label="By hand, and with gachamod">
      <table className="compare" data-float="2">
        <thead>
          <tr><td /><th scope="col"><h2>By hand</h2></th><th scope="col"><h2>With gachamod</h2></th></tr>
        </thead>
        <tbody>
          {COMPARE.map((r) => (
            <tr key={r.what}>
              <th scope="row">{r.what}</th>
              <td className="hand">{tie(r.hand)}</td>
              <td className="here">{tie(r.here)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}
