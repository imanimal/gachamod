// What scripts/notices.mjs can't read from package.json and Cargo.lock: data, fonts, icons, the translator, and the
// tools gachamod downloads for the player. Kept by hand: every licence here was read where its maker published it.
// `text` is a file in this folder. `ask`: nobody gave a clear yes yet (licences.md in the private notes).

const github = (repo) => `https://github.com/${repo}`;

/** Fix data. `source`: the ids in crates/gacha-core/data/fixes/<game>.json that this covers. */
export const DATA = [
  { name: "ZZZ Mod Fixer", source: ["vonks-zzz-mod-fixer"], url: github("Vonksdesu/ZZZ-Mod-Fixer"), licence: "MIT", text: "zzz-mod-fixer.txt", note: "By Vonksdesu. Zenless Zone Zero hashes and fix rules" },
  { name: "ZZZ-Model-Hash and ZZZ-Model-Fix-Tool", source: ["hefeng-zzz-model-hash", "hefeng-zzz-fix-tool"], url: github("hefengchang/ZZZ-Model-Hash"), licence: "MIT", text: "zzz-model-hash.txt", note: "By hefengchang (GreenLzz). Zenless Zone Zero hashes and fix rules" },
  { name: "ps-t slots to RabbitFX", source: ["solomoncyj-rabbitfx-slots"], url: "https://gamebanana.com/tools/22998", licence: "MIT", text: "rabbitfx-slots.txt", note: "By solomoncyj. What the converter does, for Star Rail" },
  { name: "Wuwa Mod Fixer", source: ["moonholder-wuwa-mod-fixer"], url: github("Moonholder/Wuwa_Mod_Fixer"), licence: "GPL-3.0", text: "GPL-3.0.txt", note: "By Moonholder. Wuthering Waves hashes, fix rules, and outfit hashes. Used with permission" },
  { name: "ZZMI_tools", source: ["satan1c-zzmi-tools"], url: github("Satan1c/ZZMI_tools"), licence: "GPL-3.0", text: "GPL-3.0.txt", note: "By Satan1c. Bone numbers of Jane Doe and Dialyn. Used with permission" },
  { name: "GI-Model-Importer-Assets", source: ["gi-assets-history"], url: github("SilentNightSound/GI-Model-Importer-Assets"), licence: "GPL-3.0", text: "GPL-3.0.txt", note: "By SilentNightSound, leotorrez, and contributors. Genshin hashes and outfit hashes. Used with permission" },
  { name: "ZZ-Model-Importer-Assets", source: [], url: github("Satan1c/ZZ-Model-Importer-Assets"), licence: "GPL-3.0", text: "GPL-3.0.txt", note: "By leotorrez, Satan1c, and contributors. Zenless Zone Zero outfit hashes. Used with permission" },
  { name: "SR-Model-Importer-Assets", source: ["sr-assets-history"], url: github("leotorrez/SR-Model-Importer-Assets"), licence: "used with permission", note: "By leotorrez, petrascyll, SilentNightSound, and contributors. Star Rail hashes and outfit hashes" },
  { name: "Fix All Character Mods", source: ["silentnightsound-gi-fix"], url: "https://gamebanana.com/tools/16433", licence: "used with permission", note: "By SilentNightSound and Gustav0_ (ko-fi.com/silentnightsound). Genshin hashes and bone numbers" },
  { name: "EFMI - Version 1.1 Fix", source: ["gustav0-efmi-fix-11"], url: "https://gamebanana.com/tools/22185", licence: "hash numbers only, with credit", note: "By Gustav0_ (ko-fi.com/gustav0_). Endfield hashes: Alesh, Antal, and Lifeng, and older ones of other characters" },
  { name: "HSR Fix", source: ["petrascyll-hsr-fix"], url: github("petrascyll/hsr-scripts"), licence: "used with permission", note: "By petrascyll. Star Rail hashes and fix rules" },
];

/** Sources whose rules only say in gachamod's own words what that tool does, or are gachamod's own. */
export const OWN_WORDS = ["mod-survey", "petrascyll-hsr-fix-33", "golanah921-orfix-applier", "zare4p3r-gi-57-fix"];

/** The fonts in src/styles/fonts by their OFL-*.txt, and the start of their .woff2 names. */
export const FONTS = {
  Anton: ["Anton", "anton"], Doto: ["Doto", "doto"], Figtree: ["Figtree", "figtree"], Geist: ["Geist", "geist"], JetBrainsMono: ["JetBrains Mono", "jetbrains-mono"],
  Laila: ["Laila", "laila"], Lato: ["Lato", "lato"], Manrope: ["Manrope", "manrope"], Rubik: ["Rubik", "rubik"], SofiaSans: ["Sofia Sans", "sofia-sans"],
  SourceSans3: ["Source Sans 3", "source-sans-3"], SourceSerif4: ["Source Serif 4", "source-serif-4"], SpaceGrotesk: ["Space Grotesk", "space-grotesk"], SpaceMono: ["Space Mono", "space-mono"],
};

export const ICONS = [
  { name: "Phosphor Icons", url: "https://phosphoricons.com", licence: "MIT", text: "phosphor-icons.txt" },
  { name: "Xelu's Free Controller & Key Prompts", url: "https://thoseawesomeguys.com/prompts/", licence: "CC0-1.0", note: "By Nicolae \"Xelu\" Berbece and Paul Paun. The pictures of controllers" },
];

/** src/lib/bergamot: Mozilla's translator and what is compiled into the .wasm. */
export const TRANSLATOR = [
  { name: "Bergamot translator", url: "https://github.com/mozilla/translations", licence: "MPL-2.0", text: "MPL-2.0.txt", note: "By Mozilla and the Bergamot project. The source is at that address" },
  { name: "Marian", url: "https://github.com/marian-nmt/marian-dev", licence: "MIT", text: "marian.txt" },
  { name: "intgemm", url: "https://github.com/kpu/intgemm", licence: "MIT", text: "intgemm.txt" },
  { name: "ssplit-cpp", url: "https://github.com/browsermt/ssplit-cpp", licence: "Apache-2.0", text: "Apache-2.0.txt", note: "Copyright 2019 University of Edinburgh" },
  { name: "SentencePiece", url: "https://github.com/google/sentencepiece", licence: "Apache-2.0", text: "Apache-2.0.txt" },
  { name: "Protocol Buffers", url: "https://github.com/protocolbuffers/protobuf", licence: "BSD-3-Clause", text: "protobuf.txt" },
  { name: "Darts-clone", url: "https://github.com/s-yata/darts-clone", licence: "BSD-3-Clause", text: "darts-clone.txt" },
  { name: "PCRE2", url: "https://github.com/PCRE2Project/pcre2", licence: "BSD-3-Clause", text: "pcre2.txt" },
  { name: "yaml-cpp", url: "https://github.com/jbeder/yaml-cpp", licence: "MIT", text: "yaml-cpp.txt" },
  { name: "spdlog", url: "https://github.com/gabime/spdlog", licence: "MIT", text: "spdlog.txt" },
  { name: "CLI11", url: "https://github.com/CLIUtils/CLI11", licence: "BSD-3-Clause", text: "cli11.txt" },
  { name: "pathie-cpp", url: "https://github.com/Quintus/pathie-cpp", licence: "BSD-2-Clause", text: "pathie-cpp.txt" },
  { name: "simd_utils", url: "https://github.com/JishinMaster/simd_utils", licence: "BSD-2-Clause", text: "simd_utils.txt" },
  { name: "cnpy", url: "https://github.com/rogersce/cnpy", licence: "MIT", text: "cnpy.txt" },
  { name: "mio", url: "https://github.com/mandreyel/mio", licence: "MIT", text: "mio.txt" },
  { name: "phf (C)", url: "https://github.com/wahern/phf", licence: "MIT", text: "phf.txt" },
  { name: "Emscripten", url: "https://github.com/emscripten-core/emscripten", licence: "MIT", text: "emscripten.txt" },
];

/** In the programs, but no package of their own. */
export const LIBRARIES = [
  { name: "Rust standard library", url: "https://github.com/rust-lang/rust", licence: "MIT OR Apache-2.0", text: "Apache-2.0.txt" },
  { name: "SQLite", url: "https://sqlite.org/copyright.html", licence: "public domain" },
  { name: "WebView2 loader", url: "https://www.nuget.org/packages/Microsoft.Web.WebView2", licence: "BSD-3-Clause", text: "webview2-sdk.txt", note: "By Microsoft" },
  { name: "NSIS", url: "https://nsis.sourceforge.io", licence: "Zlib", text: "nsis.txt", note: "The installer" },
  { name: "nsis-tauri-utils", url: "https://github.com/tauri-apps/nsis-tauri-utils", licence: "MIT OR Apache-2.0", text: "Apache-2.0.txt", note: "The installer" },
];

/** Crates that carry no licence text of their own: the one in their repository. */
export const TEXTS = {
  "alloc-stdlib": { crate: "alloc-no-stdlib" }, // same repository
  image_dds: { text: "image_dds.txt" }, bcdec_rs: { text: "image_dds.txt" },
  "webview2-com": { text: "webview2-rs.txt" }, "webview2-com-sys": { text: "webview2-rs.txt" },
};

/** Licence files in a crate's folders: what they are for, or null when that code isn't in the Windows programs or is
 *  used under the crate's own licence. */
export const INSIDE = {
  "bzip2-sys": { "bzip2-1.0.8/LICENSE": { name: "bzip2", url: "https://sourceware.org/bzip2/", licence: "bzip2-1.0.6" } },
  "libsqlite3-sys": { "sqlcipher/LICENSE": null },
  "regex-syntax": { "src/unicode_tables/LICENSE-UNICODE": { name: "Unicode data in regex-syntax", url: "https://www.unicode.org/license.txt", licence: "Unicode-DFS-2016" } },
  rfd: { "src/backend/xdg_desktop_portal/window_identifier/LICENSE": null },
  ring: { "src/polyfill/once_cell/LICENSE-APACHE": null, "src/polyfill/once_cell/LICENSE-MIT": null, "third_party/fiat/LICENSE": { name: "fiat-crypto", url: "https://github.com/mit-plv/fiat-crypto", licence: "MIT" } },
  "tracing-core": { "src/spin/LICENSE": { name: "spin", url: "https://github.com/zesterer/spin-rs", licence: "MIT" } },
  unrar_sys: { "vendor/unrar/license.txt": { name: "UnRAR", url: "https://www.rarlab.com/rar_add.htm", licence: "UnRAR licence", note: "By Alexander Roshal. Opens .rar files" } },
  "zstd-sys": { "zstd/COPYING": null, "zstd/LICENSE": { name: "Zstandard", url: "https://github.com/facebook/zstd", licence: "BSD-3-Clause" } },
};

/** Downloaded from their makers' pages when the player turns them on or a mod needs them. None of them is in gachamod's download. */
export const LOADED = [
  { name: "XXMI Launcher", url: github("SpectrumQT/XXMI-Launcher"), licence: "GPL-3.0", note: "Starts games with mods" },
  { name: "GIMI", url: github("SilentNightSound/GIMI-Package"), licence: "GPL-3.0", note: "Mod loader for Genshin Impact" },
  { name: "SRMI", url: github("SpectrumQT/SRMI-Package"), licence: "GPL-3.0", note: "Mod loader for Honkai: Star Rail" },
  { name: "ZZMI", url: github("leotorrez/ZZMI-Package"), licence: "GPL-3.0", note: "Mod loader for Zenless Zone Zero" },
  { name: "WWMI", url: github("SpectrumQT/WWMI-Package"), licence: "GPL-3.0", note: "Mod loader for Wuthering Waves" },
  { name: "EFMI", url: github("SpectrumQT/EFMI-Package"), licence: "GPL-3.0", note: "Mod loader for Arknights: Endfield" },
  { name: "HIMI", url: github("leotorrez/HIMI-Package"), licence: "none stated", note: "Mod loader for Honkai Impact 3rd" },
  { name: "XXMI Libraries", url: github("SpectrumQT/XXMI-Libs-Package"), licence: "GPL-3.0", note: "The part of XXMI that runs in the game" },
  { name: "ReShade", url: github("crosire/reshade"), licence: "BSD-3-Clause", note: "Filters over the picture. Each effect pack has its own licence" },
  { name: "OptiScaler", url: github("optiscaler/OptiScaler"), licence: "GPL-3.0", note: "Other upscalers" },
  { name: "Silverium", url: github("Three2001/Silverium---open-source"), licence: "CC0-1.0", note: "Switches skins in Silver Palace while the game runs. Its runtime comes with gachamod's changes and MinHook (BSD-2-Clause), the source of both is in third-party/silverium" },
  { name: "Anomaly", url: github("AnomalyNTE/Anomaly"), licence: "AGPL-3.0", note: "Switches skins in Neverness to Everness while the game runs. One of its plugins comes with gachamod's changes, its source is in third-party/anomaly" },
  { name: "Ultimate ASI Loader", url: github("ThirteenAG/Ultimate-ASI-Loader"), licence: "MIT", note: "Loads Silverium, UniversalSigBypasser, UE4SS, and mods with an .asi file" },
  { name: "UE4SS", url: github("UE4SS-RE/RE-UE4SS"), licence: "MIT", note: "Runs mods with a Lua script in Silver Palace and Neverness to Everness" },
  { name: "UniversalSigBypasser", url: github("rm-NoobInCoding/UniversalSigBypasser"), licence: "CC BY-NC 4.0", note: "Mods in Neverness to Everness" },
  { name: "Mozilla's language files", url: "https://github.com/mozilla/translations", licence: "MPL-2.0", note: "For translating mod pages" },
  { name: "Fixers", url: "https://gamebanana.com/tools", licence: "on each fixer's page", note: "Tools by other authors that repair mods after a game update" },
];
