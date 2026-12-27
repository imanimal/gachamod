// Translates texts away from the window (lib/translate.ts asks): Mozilla's Bergamot translator with the language files it is
// given. A pair without English in it goes through English, as in Firefox. Owner: BROWSE area.
import loadBergamot, { type Bergamot, type Model } from "./bergamot/bergamot-translator.js";
import wasmUrl from "./bergamot/bergamot-translator.wasm?url";

export interface LanguageFiles { kind: "model" | "lex" | "vocab" | "srcvocab" | "trgvocab"; data: ArrayBuffer; alpha: boolean }
export type Ask = { id: number; load: string; files: LanguageFiles[] } | { id: number; by: string[]; texts: string[] };
export type Answer = { id: number; texts?: string[]; error?: string };

let engine: Promise<Bergamot> | null = null;
const start = () => engine ??= (async () => {
  const wasmBinary = await (await fetch(wasmUrl)).arrayBuffer();
  return new Promise<Bergamot>((done, no) => {
    // what goes wrong inside it while it starts reaches nobody otherwise, and every text would wait forever
    self.addEventListener("unhandledrejection", (e) => no(e.reason as Error), { once: true });
    const b = loadBergamot({
      INITIAL_MEMORY: 41_943_040, wasmBinary, print() {}, printErr() {}, onAbort: () => no(new Error("The translator didn't start")),
      onRuntimeInitialized: () => { queueMicrotask(() => done(b)); },
    });
  });
})();

const models = new Map<string, Model>();
const ALIGN = { model: 256, lex: 64, vocab: 64, srcvocab: 64, trgvocab: 64 };
/** Firefox's settings: one guess a word, on this thread. */
const config = (alpha: boolean) => ["", "beam-size: 1", "normalize: 1.0", "word-penalty: 0", "max-length-break: 128", "mini-batch-words: 1024", "workspace: 128", "max-length-factor: 2.0", "skip-cost: true",
  "cpu-threads: 0", "quiet: true", "quiet-translation: true", `gemm-precision: ${alpha ? "int8shiftAlphaAll" : "int8shiftAll"}`, "alignment: soft", ""].join("\n");

async function load(pair: string, files: LanguageFiles[]) {
  const b = await start();
  const put = (kind: LanguageFiles["kind"]) => {
    const f = files.find((x) => x.kind === kind);
    if (!f) return null;
    const m = new b.AlignedMemory(f.data.byteLength, ALIGN[kind]);
    m.getByteArrayView().set(new Uint8Array(f.data));
    return m;
  };
  const model = put("model"), vocabs = new b.AlignedMemoryList();
  for (const v of [put("vocab"), put("srcvocab"), put("trgvocab")]) if (v) vocabs.push_back(v);
  if (!model || !vocabs.size()) throw new Error("A language file is missing");
  const [from, to] = pair.split(">") as [string, string];
  models.set(pair, new b.TranslationModel(from, to, config(!!files.find((f) => f.kind === "model")?.alpha), model, put("lex"), vocabs, null));
}

let service: InstanceType<Bergamot["BlockingService"]> | null = null;
async function translate(by: string[], texts: string[]): Promise<string[]> {
  const b = await start(), [first, second] = by.map((p) => models.get(p));
  if (!first || (by[1] && !second)) throw new Error("The language isn't loaded");
  service ??= new b.BlockingService({ cacheSize: 0 });
  const all = new b.VectorString(), options = new b.VectorResponseOptions();
  for (const x of texts) { all.push_back(x); options.push_back({ qualityScores: false, alignment: false, html: false }); }
  const got = second ? service.translateViaPivoting(first, second, all, options) : service.translate(first, all, options);
  const out = texts.map((_, i) => got.get(i).getTranslatedText());
  all.delete(); options.delete(); got.delete();
  return out;
}

// one after the other: the engine is one thread
let line: Promise<void> = Promise.resolve();
self.onmessage = ({ data: m }: MessageEvent<Ask>) => {
  line = line.then(async () => {
    try { postMessage("load" in m ? (await load(m.load, m.files), { id: m.id }) : { id: m.id, texts: await translate(m.by, m.texts) }); } catch (e) { postMessage({ id: m.id, error: String(e) }); }
  });
};
