/** Onglets qui changent le contenu de la même visionneuse. */
export class ViewTabs<T extends string> {
  readonly element = document.createElement("div");
  private readonly buttons = new Map<T, HTMLButtonElement>();
  onSelect: (id: T) => void = () => {};

  constructor(items: readonly (readonly [T, string])[], private readonly panel: HTMLElement, label: string, idPrefix = panel.id) {
    this.element.className = "view-tabs";
    this.element.hidden = true;
    this.element.setAttribute("role", "tablist");
    this.element.setAttribute("aria-label", label);
    for (const [id, title] of items) {
      const button = document.createElement("button");
      button.type = "button";
      button.id = `${idPrefix}-tab-${id}`;
      button.setAttribute("role", "tab");
      button.setAttribute("aria-controls", panel.id);
      button.textContent = title;
      this.element.append(button);
      this.buttons.set(id, button);
      button.addEventListener("click", () => this.onSelect(id));
      button.addEventListener("keydown", (e) => {
        const keys = [...this.buttons.keys()].filter((key) => !this.buttons.get(key)!.disabled);
        const index = keys.indexOf(id);
        const next = e.key === "ArrowRight" ? keys[(index + 1) % keys.length]
          : e.key === "ArrowLeft" ? keys[(index + keys.length - 1) % keys.length]
          : e.key === "Home" ? keys[0] : e.key === "End" ? keys.at(-1) : undefined;
        if (!next) return;
        e.preventDefault();
        this.onSelect(next);
        this.buttons.get(next)?.focus();
      });
    }
  }

  show(visible: boolean, selected: T, disabled: T[] = []): void {
    this.element.hidden = !visible;
    for (const [key, button] of this.buttons) {
      button.disabled = disabled.includes(key);
      button.setAttribute("aria-selected", String(key === selected));
      button.tabIndex = key === selected ? 0 : -1;
    }
    if (visible) {
      this.panel.setAttribute("role", "tabpanel");
      this.panel.setAttribute("aria-labelledby", this.buttons.get(selected)!.id);
    } else if ([...this.buttons.values()].some(button => button.id === this.panel.getAttribute("aria-labelledby"))) {
      this.panel.removeAttribute("role");
      this.panel.removeAttribute("aria-labelledby");
    }
  }
}
