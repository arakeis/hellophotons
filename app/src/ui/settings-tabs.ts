/** Les panneaux restent montés pour conserver les réglages et leurs gestionnaires. */
export function settingsTabs(dialog: HTMLDialogElement) {
  const tabs = [...dialog.querySelectorAll<HTMLButtonElement>('[role="tab"]')];
  function select(id: string, focus = false): void {
    const selected = tabs.find(tab => tab.getAttribute('aria-controls') === `settings-${id}`);
    if (!selected) return;
    for (const tab of tabs) {
      const active = tab === selected;
      tab.setAttribute('aria-selected', String(active));
      tab.tabIndex = active ? 0 : -1;
      dialog.querySelector<HTMLElement>(`#${tab.getAttribute('aria-controls')}`)!.hidden = !active;
    }
    dialog.querySelector('.settings-content')!.scrollTop = 0;
    if (focus) selected.focus();
  }
  tabs.forEach((tab, index) => {
    tab.addEventListener('click', () => select(tab.getAttribute('aria-controls')!.replace('settings-', '')));
    tab.addEventListener('keydown', event => {
      const next = event.key === 'ArrowRight' ? (index + 1) % tabs.length
        : event.key === 'ArrowLeft' ? (index + tabs.length - 1) % tabs.length
        : event.key === 'Home' ? 0 : event.key === 'End' ? tabs.length - 1 : undefined;
      if (next === undefined) return;
      event.preventDefault();
      select(tabs[next].getAttribute('aria-controls')!.replace('settings-', ''), true);
    });
  });
  return { select };
}
