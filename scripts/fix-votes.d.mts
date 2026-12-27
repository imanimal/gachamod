export interface Answer { voter: unknown; fix: unknown; mod?: unknown; file?: unknown; works: unknown; at: number }
export const ENOUGH: number, MINUTE: number, DAY: number;
export function count(events: Answer[]): Record<string, { yes: number; no: number }>;
export function write(counts: Record<string, { yes: number; no: number }>): string;
