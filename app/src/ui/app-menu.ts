import { Menu, MenuItem, Submenu, type MenuItemOptions } from "@tauri-apps/api/menu";

interface Actions {
  open(): void;
  stack(): void;
  saveImage(): void;
  saveProject(asNew?: boolean): void;
  openProject(path?: string): void;
  recoverProject(): void;
  redo(): void;
  settings(): void;
  settingsAvailable(): boolean;
  help(): void;
  about(): void;
  available(): boolean;
}

export interface MenuState {
  hasProject: boolean;
  canRedo: boolean;
  recentProjects: string[];
}

export interface AppMenu {
  update(state: MenuState): Promise<void>;
}

/** Barre native : menu global sur macOS, menu de fenêtre sur Windows et Linux. */
export async function installAppMenu(actions: Actions): Promise<AppMenu> {
  const mac = /Mac/.test(navigator.userAgent);
  const action = (run: () => void, ready = actions.available) => () => { if (ready()) run(); };
  const settings: MenuItemOptions = {
    id: "settings", text: "Réglages…", accelerator: "CmdOrCtrl+Comma",
    action: action(actions.settings, actions.settingsAvailable),
  };
  const saveImage = await MenuItem.new({
    id: "save-image", text: "Enregistrer l’image…", enabled: false,
    action: action(actions.saveImage),
  });
  const saveProject = await MenuItem.new({
    id: "save-project", text: "Enregistrer le projet", enabled: false,
    accelerator: "CmdOrCtrl+S", action: action(() => actions.saveProject()),
  });
  const saveProjectAs = await MenuItem.new({
    id: "save-project-as", text: "Enregistrer le projet sous…", enabled: false,
    accelerator: "CmdOrCtrl+Shift+S", action: action(() => actions.saveProject(true)),
  });
  const redo = await MenuItem.new({
    id: "project-redo", text: "Rétablir l’instantané suivant", enabled: false,
    action: action(actions.redo),
  });
  const recent = await Submenu.new({ text: "Projets récents", enabled: false });
  const project = await Submenu.new({ text: "Projet", items: [
    { id: "new-project", text: "Nouveau depuis une image…", action: action(actions.open) },
    { id: "open-project", text: "Ouvrir un projet…", accelerator: "CmdOrCtrl+Shift+O", action: action(() => actions.openProject()) },
    recent,
    { item: "Separator" }, saveProject, saveProjectAs,
    { item: "Separator" },
    { id: "recover-project", text: "Reprendre la sauvegarde de secours", action: action(actions.recoverProject) },
    redo,
  ] });
  const file = await Submenu.new({
    text: "Fichier", items: [
      { id: "open-image", text: "Ouvrir une image…", accelerator: "CmdOrCtrl+O", action: action(actions.open) },
      { id: "stack", text: "Empiler des images…", action: action(actions.stack) },
      saveImage,
      { item: "Separator" }, project,
      ...(!mac ? [settings, { item: "Separator" as const }, { item: "Quit" as const, text: "Quitter" }] : []),
    ],
  });
  const help = await Submenu.new({
    text: "Aide", items: [
      { id: "help", text: "Aide et préférences", action: action(actions.help) },
      ...(!mac ? [{ id: "about", text: "À propos de HelloPhotons", action: action(actions.about) }] : []),
    ],
  });
  const menu = await Menu.new({ items: [
    ...(mac ? [{ text: "HelloPhotons", items: [
      { id: "about", text: "À propos de HelloPhotons", action: action(actions.about) },
      { item: "Separator" as const }, settings, { item: "Separator" as const },
      { item: "Services" as const, text: "Services" }, { item: "Separator" as const },
      { item: "Hide" as const, text: "Masquer HelloPhotons" },
      { item: "HideOthers" as const, text: "Masquer les autres" },
      { item: "ShowAll" as const, text: "Tout afficher" }, { item: "Separator" as const },
      { item: "Quit" as const, text: "Quitter HelloPhotons" },
    ] }] : []),
    file,
    { text: "Édition", items: [
      { item: "Undo", text: "Annuler" }, { item: "Redo", text: "Rétablir" },
      { item: "Separator" },
      { item: "Cut", text: "Couper" }, { item: "Copy", text: "Copier" },
      { item: "Paste", text: "Coller" }, { item: "SelectAll", text: "Tout sélectionner" },
    ] },
    { text: "Fenêtre", items: [
      { item: "Minimize", text: "Réduire" }, { item: "Maximize", text: "Agrandir" },
      { item: "CloseWindow", text: "Fermer la fenêtre" },
    ] },
    help,
  ] });
  await menu.setAsAppMenu();
  if (mac) await help.setAsHelpMenuForNSApp();
  let lastRecent: string[] = [];
  let pending = Promise.resolve();
  return {
    update(state) {
      // Sérialiser les modifications évite qu’une liste ancienne remplace la plus récente.
      pending = pending.catch(() => undefined).then(async () => {
        await Promise.all([
          saveImage.setEnabled(state.hasProject), saveProject.setEnabled(state.hasProject),
          saveProjectAs.setEnabled(state.hasProject), redo.setEnabled(state.canRedo),
        ]);
        if (JSON.stringify(lastRecent) === JSON.stringify(state.recentProjects)) return;
        for (const item of await recent.items()) {
          await recent.remove(item);
          await item.close();
        }
        await recent.append(state.recentProjects.map((path, index) => ({
          id: `recent-project-${index}`, text: path.split(/[\\/]/).at(-1) ?? path,
          action: action(() => actions.openProject(path)),
        })));
        await recent.setEnabled(state.recentProjects.length > 0);
        lastRecent = [...state.recentProjects];
      });
      return pending;
    },
  };
}
