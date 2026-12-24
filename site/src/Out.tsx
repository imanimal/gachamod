import type { ComponentProps } from "react";

/** A link that leaves the page. It opens in a new tab and says so to screen readers. The download isn't one: it stays a
 *  plain link, which saves the file and leaves the page where it is. */
export default function Out({ children, ...rest }: ComponentProps<"a">) {
  return <a {...rest} target="_blank" rel="noopener">{children}<span className="sr"> (opens in a new tab)</span></a>;
}
