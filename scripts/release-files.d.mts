export function putFile(o: {
  gh: (args: string[]) => { ok: boolean; out: string }; repo: string; tag: string; file: string; say?: (text: string) => void; wait?: (ms: number) => Promise<void>;
}): Promise<boolean>;
