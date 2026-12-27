// What lib/translate.worker.ts uses of it.
export interface Memory { getByteArrayView(): Uint8Array }
export interface Model { delete(): void }
interface List<T> { push_back(x: T): void; size(): number; get(i: number): T; delete(): void }
export interface Bergamot {
  AlignedMemory: new (size: number, alignment: number) => Memory;
  AlignedMemoryList: new () => List<Memory>;
  VectorString: new () => List<string>;
  VectorResponseOptions: new () => List<{ qualityScores: boolean; alignment: boolean; html: boolean }>;
  TranslationModel: new (from: string, to: string, config: string, model: Memory, lex: Memory | null, vocabs: List<Memory>, quality: null) => Model;
  BlockingService: new (o: { cacheSize: number }) => {
    translate(m: Model, texts: List<string>, options: unknown): List<{ getTranslatedText(): string }>;
    translateViaPivoting(a: Model, b: Model, texts: List<string>, options: unknown): List<{ getTranslatedText(): string }>;
  };
}
export default function loadBergamot(o: { INITIAL_MEMORY: number; wasmBinary: ArrayBuffer; print(s: string): void; printErr(s: string): void; onAbort(): void; onRuntimeInitialized(): void }): Bergamot;
