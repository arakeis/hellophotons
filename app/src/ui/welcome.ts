interface WelcomeActions {
  available(): boolean;
  folder(): Promise<void>;
  files(): Promise<void>;
  image(): Promise<void>;
  planetary(): Promise<void>;
  project(): Promise<void>;
  error(error: unknown): void;
}

export function installWelcome(actions: WelcomeActions) {
  const more = document.querySelector<HTMLButtonElement>(".home-more")!;
  const alternate = document.getElementById("home-alternate")!;
  const files = document.getElementById("home-files")!;
  const credits = document.querySelector<HTMLDialogElement>("#photo-credits")!;
  document.getElementById("home-credits")!.onclick = () => credits.showModal();

  let menu: AbortController | undefined;
  function showFiles(visible: boolean) {
    menu?.abort();
    alternate.hidden = !visible;
    more.setAttribute("aria-expanded", String(visible));
    if (!visible) return;

    menu = new AbortController();
    const { signal } = menu;
    const dismiss = (event: Event) => {
      const target = event.target as Node;
      if (!more.contains(target) && !alternate.contains(target)) showFiles(false);
    };
    document.addEventListener("pointerdown", dismiss, { signal });
    document.addEventListener("focusin", dismiss, { signal });
    document.addEventListener("keydown", event => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      showFiles(false);
      more.focus();
    }, { signal });
    files.focus();
  }
  more.onclick = () => showFiles(alternate.hidden);
  more.onkeydown = event => {
    if (event.key !== "ArrowDown") return;
    event.preventDefault();
    showFiles(true);
  };

  let choosing = false;
  for (const action of ["folder", "files", "image", "planetary", "project"] as const) {
    document.getElementById("home-" + action)!.onclick = async () => {
      if (choosing || !actions.available()) return;
      showFiles(false);
      if (action === "files") more.focus();
      choosing = true;
      try {
        await actions[action]();
      } catch (error) {
        actions.error(error);
      } finally {
        choosing = false;
      }
    };
  }
}
