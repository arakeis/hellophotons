import MarkdownIt from "markdown-it";
import katex from "katex";
import "katex/dist/katex.min.css";
import { articleSources } from "./sources";
import { termPattern } from "./content";
import { escapeHtml, termButton } from "./terms";

function math(source: string, displayMode: boolean): string {
  return katex.renderToString(source, { displayMode, throwOnError: false });
}

const markdown = new MarkdownIt({ html: false });
const startsWithTerm = new RegExp(`^${termPattern.source}`);
markdown.inline.ruler.before("link", "wiki_term", (state, silent) => {
  const match = state.src.slice(state.pos, state.posMax).match(startsWithTerm);
  if (!match) return false;
  if (!silent) state.push("wiki_term", "", 0).content = termButton(match[1], match[2]);
  state.pos += match[0].length;
  return true;
});
markdown.renderer.rules.wiki_term = (tokens, index) => tokens[index].content;

// Only recognise delimited, single-line TeX; code spans and fenced code stay literal.
markdown.inline.ruler.before("escape", "wiki_math", (state, silent) => {
  if (state.src[state.pos] !== "$") return false;
  const match = state.src.slice(state.pos, state.posMax).match(/^\$([^\s$](?:[^$\n]*?[^\s$])?)\$/);
  if (!match) return false;
  if (!silent) state.push("wiki_math", "", 0).content = match[1];
  state.pos += match[0].length;
  return true;
});
markdown.renderer.rules.wiki_math = (tokens, index) => math(tokens[index].content, false);

const standardFence = markdown.renderer.rules.fence!;
markdown.renderer.rules.fence = (tokens, index, options, env, self) => {
  const { info, content } = tokens[index];
  return info.trim() === "math" ? math(content, true) : standardFence(tokens, index, options, env, self);
};

markdown.renderer.rules.link_open = (tokens, index, options, _env, self) => {
  const token = tokens[index];
  const href = String(token.attrGet("href") ?? "");
  if (articleSources.has(href)) token.attrSet("data-wiki-source", href);
  if (/^https:\/\//.test(href)) token.attrSet("data-wiki-external", "");
  return self.renderToken(tokens, index, options);
};

export function renderMarkdown(text: string): string {
  // Les fiches existantes ont des solutions repliables. Seul ce balisage est interprété.
  const chunks = text.split(/^<details>\s*<summary>([^<]+)<\/summary>\s*\n([\s\S]*?)^<\/details>\s*$/gm);
  let html = markdown.render(chunks[0]);
  for (let i = 1; i < chunks.length; i += 3) {
    html += `<details><summary>${escapeHtml(chunks[i])}</summary>${markdown.render(chunks[i + 1])}</details>`;
    html += markdown.render(chunks[i + 2]);
  }
  return html;
}
