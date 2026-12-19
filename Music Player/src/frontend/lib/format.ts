/** Keep text to at most `maxWords` words, appending ellipsis when cut. */
export function truncateWords(text: string | null | undefined, maxWords = 5): string {
  if (!text) return '';
  const words = text.trim().split(/\s+/);
  if (words.length <= maxWords) return text;
  return `${words.slice(0, maxWords).join(' ')}…`;
}
