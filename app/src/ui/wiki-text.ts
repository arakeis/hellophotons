import { termButton } from "../wiki/terms";

/** Uniquement pour le rendu de liens issus des catalogues et validés par le mini-wiki. */
export function wikiTerm(up = false) {
  return (id: string, label: string): Node | null => {
    const template = document.createElement("template");
    template.innerHTML = termButton(label, id, up);
    return template.content.firstChild;
  };
}

export function wikiHtml(fragment: DocumentFragment): string {
  const element = document.createElement("div");
  element.append(fragment);
  return element.innerHTML;
}
