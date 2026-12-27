import type { ReactNode } from "react";

/** The download button, in the logo's metal: always the same picture (.mbtn in styles.css). With effects on, the metal under the pointer
 *  runs into it and stands in it as a hill (dot.ts). */
export default function MetalButton({ href, children, small, onClick }: { href: string; children: ReactNode; small?: boolean; onClick?: () => void }) {
  return <a className={`mbtn${small ? " sm" : ""}`} href={href} onClick={onClick} data-metal="button">{children}</a>;
}
