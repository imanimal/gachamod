/** Keeps a text's last two words together, so that no line is left with a single word on it. */
export const tie = (text: string) => text.replace(/ (\S+)$/, "\u00a0$1");
