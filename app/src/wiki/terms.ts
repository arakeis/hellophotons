import { articlesById } from "./catalogue";
import { termId, termPattern } from "./content";

export const escapeHtml = (text: string): string => text.replace(/[&<>"']/g, char => ({
  "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;",
})[char]!);

export function termButton(label: string, id: string | undefined, up = false): string {
  const key = termId(label, id);
  if (!articlesById.has(key)) return escapeHtml(label);
  return `<button type="button" class="wk" data-wiki-term="${key}"${up ? ' data-up' : ''}
    aria-expanded="false" aria-haspopup="dialog" aria-controls="wiki-popover">${escapeHtml(label)}</button>`;
}

export function rich(text: string, up = false): string {
  let html = "";
  let offset = 0;
  for (const match of text.matchAll(termPattern)) {
    html += escapeHtml(text.slice(offset, match.index)) + termButton(match[1], match[2], up);
    offset = match.index + match[0].length;
  }
  return html + escapeHtml(text.slice(offset));
}
