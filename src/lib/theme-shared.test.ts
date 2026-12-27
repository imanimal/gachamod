// @ts-expect-error The app's tsconfig loads browser types only, so Node's modules have none here
import * as nodeFs from "node:fs";
import { describe, expect, it } from "vitest";
import { CUSTOM_CSS_MAX, validateCustomTheme } from "./theme";

const fs = nodeFs as unknown as {
  readdirSync(dir: URL): string[];
  readFileSync(file: URL, encoding: "utf8"): string;
};

/* A theme can come from anyone, so its CSS loads nothing: a picture or font is inline or left out. What counts is what
   the browser reads, so each case here is written to look harmless to a check that reads CSS its own way. */

const why = (css: string) => validateCustomTheme({ name: "Shared", base: "default", css }).problems;
const kept = (css: string) => validateCustomTheme({ name: "Shared", base: "default", css }).theme?.css === css;
const LOAD = "body{background:url(https://evil.example/a.png)}";

describe("a shared theme that loads something", () => {
  it.each([
    ["plainly", LOAD],
    ["between comment marks in strings", `.a::before{content:"/*"} ${LOAD} .b::before{content:"*/"}`],
    ["between comment marks in an attribute", `[title="/*"]{color:red} ${LOAD} [title='*/']{color:red}`],
    ["after a comment that holds a quote", `/* " */ ${LOAD} /* " */`],
    ["after a string that a newline ends", `.a{content:"\n} ${LOAD} .b{content:"x"}`],
    ["after a string that a carriage return ends", `.a{content:"\r} ${LOAD} .b{content:"x"}`],
    ["after a string that a form feed ends", `.a{content:"\f} ${LOAD} .b{content:"x"}`],
    ["after an escaped quote", `.a{content:"\\"/*"} ${LOAD} .b{content:"*/"}`],
    ["after an escape that isn't in a string", `.a\\"{color:red} ${LOAD} .b\\"{color:red}`],
    ["after an address with a quote in it", `.a{background:url(#")} ${LOAD} /*"*/`],
    ["after an address with comment marks in it", `.a{background:url(#/*)} ${LOAD} .b{background:url(#*/)}`],
    ["after a colour named url", `a{--x:#url(#")" )} ${LOAD} /*"*/`],
    ["after an at-rule named url", `a{--x:@url(#")" )} ${LOAD} /*"*/`],
    ["after a unicode range that ends in url", `a{--x:u+aurl(a")} ${LOAD} /*"*/`],
    ["after a name that only looks like url", `a{--x:u\\72\u00a0l(#")" )} ${LOAD} /*"*/`],
    ["after a null in url", `a{--x:\0url(#")" )} ${LOAD} /*"*/`],
    ["in capitals", "body{background:URL(HTTPS://EVIL.EXAMPLE/A.PNG)}"],
    ["in a string", "body{background:url( 'https://evil.example/a.png' )}"],
    ["with url escaped", "body{background:u\\72l(https://evil.example/a.png)}"],
    ["with url escaped by six digits", "body{background:\\000075\\000072\\00006c(https://evil.example/a.png)}"],
    ["with url escaped by letters", "body{background:\\u\\rl(https://evil.example/a.png)}"],
    ["with the address escaped", "body{background:url(\"\\68ttps://evil.example/a.png\")}"],
    ["through a variable", "body{--x:url(//evil.example/a.png);background:var(--x)}"],
    ["in @media", `@media all{${LOAD}}`],
    ["in @property", "@property --x{syntax:'<url>';inherits:false;initial-value:url(https://evil.example/a.png)}"],
    ["as a font", "@font-face{font-family:x;src:local(x),url(https://evil.example/a.woff2) format('woff2')}"],
    ["from a file on this PC", "body{background:url(http://asset.localhost/C%3A%5Ca.png)}"],
    ["from a file through the asset protocol", "body{background:url(asset://localhost/C:/a.png)}"],
    ["from an extension", "body{background:url(http://gmext.localhost/x/a.png)}"],
    ["from the app itself", "body{background:url(a.png)}"],
    ["from another computer", "body{background:url(\"file://host/share/a.png\")}"],
    ["as data that isn't a picture", "body{background:url(data:text/html,x)}"],
    ["never closed", "body{background:url(https://evil.example/a.png"],
    ["never closed, in a string", "body{background:url(\"https://evil.example/a.png"],
    ["with a comment for an address", "body{background:url(/**/\"https://evil.example/a.png\")}"],
  ])("is left out: %s", (_, css) => {
    expect(why(css).join()).toMatch(/^CSS left out: (loads|uses .*url\(\))/);
    expect(kept(css)).toBe(false);
  });

  it.each([
    ["@import", "@import 'https://evil.example/a.css';"],
    ["@import", "@\\69mport 'https://evil.example/a.css';"],
    ["@import", ".a::before{content:'/*'} @IMPORT url(#x); .b::before{content:'*/'}"],
    ["@namespace", "@namespace x 'https://evil.example';"],
    ["image-set()", "body{background:image-set('https://evil.example/a.png' 1x)}"],
    ["-webkit-image-set()", "body{background:-webkit-image-set('https://evil.example/a.png' 1x)}"],
    ["image-set()", "body{background:im\\61ge-set('https://evil.example/a.png' 1x)}"],
    ["src()", "body{background:src('https://evil.example/a.png')}"],
    ["src()", "body{--u:'https://evil.example/a.png';background:s\\72 c(var(--u))}"],
    ["image()", "body{background:image('https://evil.example/a.png')}"],
    ["expression()", "body{width:expression(alert(1))}"],
    ["behavior", "body{behavior : url(#default)}"],
    ["-moz-binding", "body{-moz-binding:url(#x)}"],
    ["HTML", "a{color:red}</style><script>"],
  ])("is left out for %s: %s", (what, css) => expect(why(css)).toEqual([`CSS left out: uses ${what}`]));
});

describe("a shared theme that loads nothing", () => {
  it.each([
    ["words in a comment", "/* @import url(https://a.example) image-set( */ .a{color:red}"],
    ["words in a string", ".a::before{content:'url(https://a.example) @import /*'} .b{color:red}"],
    ["an address in an attribute", "a[href='https://a.example'],a[href^=\"url(x)\"]{color:red}"],
    ["inline pictures", "a{background:url(data:image/png;base64,AAAA)} b{background:url(\"data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg'/%3E\")}"],
    ["an inline font", "@font-face{font-family:x;src:url('data:font/woff2;base64,AAAA') format('woff2')}"],
    ["a part of the page", "a{filter:url(#glow);mask:url( '#m' )}"],
    ["names that hold src or url", ".src (a),.curl-x,.image{--src:1px;scroll-behavior:smooth;overscroll-behavior:none;transition-behavior:allow-discrete}"],
    ["a comment left open", ".a{color:red} /* url(https://a.example)"],
    ["a string left open", ".a{content:\"url(https://a.example)"],
    ["escapes", ".sm\\:flex,.\\31 0,.a\\/b{content:'\\201c\\\nx'}"],
  ])("is kept: %s", (_, css) => {
    expect(why(css)).toEqual([]);
    expect(kept(css)).toBe(true);
  });

  it("is every theme here but those that bring other files", () => {
    const dir = new URL("../styles/themes/", import.meta.url);
    const own = fs.readdirSync(dir).filter((f) => f.endsWith(".css")).map((f) => [f, fs.readFileSync(new URL(f, dir), "utf8")] as const);
    expect(own.length).toBeGreaterThan(30);
    for (const [file, css] of own) {
      const brings = /^@import "/m.test(css) ? /^CSS left out: uses @import$/ : css.includes("url(\"../fonts/") ? /^CSS left out: loads \.\.\/fonts\// : /^$/;
      expect(why(css.slice(0, CUSTOM_CSS_MAX)).join(), file).toMatch(brings);
    }
  });

  it("is every theme in extensions-repo", () => {
    const root = new URL("../../extensions-repo/packages/", import.meta.url);
    let seen = 0;
    for (const id of fs.readdirSync(root)) {
      const pkg = new URL(`${id}/`, root);
      for (const file of (JSON.parse(fs.readFileSync(new URL("extension.json", pkg), "utf8")) as { themes?: string[] }).themes ?? []) {
        expect(validateCustomTheme(JSON.parse(fs.readFileSync(new URL(file, pkg), "utf8"))).problems, `${id}/${file}`).toEqual([]);
        seen++;
      }
    }
    expect(seen).toBeGreaterThan(0);
  });
});

it("reads the biggest theme in no time", () => {
  const font = `@font-face{src:url("data:font/woff2;base64,${"A".repeat(CUSTOM_CSS_MAX - 60)}")}`;
  const marks = "\"\\".repeat(CUSTOM_CSS_MAX / 2), open = "/*".repeat(CUSTOM_CSS_MAX / 2), urls = "url(#".repeat(CUSTOM_CSS_MAX / 5);
  for (const css of [font, marks, open, urls]) {
    const t0 = performance.now();
    why(css);
    expect(performance.now() - t0).toBeLessThan(500);
  }
});
