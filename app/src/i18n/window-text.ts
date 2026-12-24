import { schema } from "./index.ts";
import { sessionLanguage, t } from "./session.ts";

type StaticKey = { [K in keyof typeof schema]: keyof (typeof schema)[K] extends never ? K : never }[keyof typeof schema];

function staticText(key: string) {
  if (!Object.hasOwn(schema, key) || Object.keys(schema[key as StaticKey]).length) {
    throw new Error(`Invalid window translation key: ${key}`);
  }
  return t(key as StaticKey);
}

/** Initialise les libellés de la fenêtre en préservant ses nœuds, attributs et contrôles. */
export function translateWindow(doc: Document) {
  doc.documentElement.lang = sessionLanguage;
  const comments = doc.createTreeWalker(doc.body, NodeFilter.SHOW_COMMENT);
  while (comments.nextNode()) {
    const marker = comments.currentNode as Comment;
    if (!marker.data.startsWith("i18n:")) continue;
    const text = marker.nextSibling;
    if (!(text instanceof Text)) continue;
    const trailingSpace = text.data.match(/\s*$/)?.[0] ?? "";
    const translated = staticText(marker.data.slice(5));
    text.data = translated + (/\s$/.test(translated) ? "" : trailingSpace);
  }
  for (const attr of ["title", "aria-label", "aria-valuetext", "alt", "placeholder"]) {
    const binding = `data-i18n-${attr}`;
    for (const node of doc.querySelectorAll(`[${binding}]`)) {
      node.setAttribute(attr, staticText(node.getAttribute(binding)!));
    }
  }
}
