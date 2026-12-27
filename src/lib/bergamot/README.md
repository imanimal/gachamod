# Bergamot translator

The translator Firefox uses for pages: https://github.com/mozilla/translations, version 0.6.0, by Mozilla and the Bergamot
project. Licence: Mozilla Public License 2.0, https://mozilla.org/MPL/2.0/. Source of both files at that address.

- `bergamot-translator.js`: from mozilla-firefox/firefox, `toolkit/components/translations/bergamot-translator/`, with a note
  at the top, `globalThis` for `this` in `exportAsmFunctions`, and an `export` at the end.
- `bergamot-translator.wasm`: from Firefox's settings server, collection `translations-wasm-v2`, sha256
  `f38ef807636a7c994afedaab7ff8ffe0d590d21897f05139f747b80fd7bbe926`.

The language files aren't here: `crates/gacha-core/src/translate.rs` loads them from Mozilla when one is needed.
