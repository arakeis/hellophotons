import { t } from "../i18n/session.ts";
import { Menu, MenuItem, Submenu, type MenuItemOptions } from "@tauri-apps/api/menu";

interface Actions {
  open(): void;
  stack(): void;
  planetary(): void;
  series(): void;
  saveImage(): void;
  quit(): void;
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
  canSave: boolean;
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
    id: "settings", text: t("ui.appMenu.settings"), accelerator: "CmdOrCtrl+Comma",
    action: action(actions.settings, actions.settingsAvailable),
  };
  const saveImage = await MenuItem.new({
    id: "save-image", text: t("ui.appMenu.saveImage"), enabled: false,
    action: action(actions.saveImage),
  });
  const saveProject = await MenuItem.new({
    id: "save-project", text: t("ui.window.saveProject"), enabled: false,
    accelerator: "CmdOrCtrl+S", action: () => actions.saveProject(),
  });
  const saveProjectAs = await MenuItem.new({
    id: "save-project-as", text: t("ui.appMenu.saveProjectAs"), enabled: false,
    accelerator: "CmdOrCtrl+Shift+S", action: () => actions.saveProject(true),
  });
  const redo = await MenuItem.new({
    id: "project-redo", text: t("ui.appMenu.redoToTheNextSnapshot"), enabled: false,
    action: action(actions.redo),
  });
  const recent = await Submenu.new({ text: t("ui.appMenu.recentProjects"), enabled: false });
  const project = await Submenu.new({ text: t("ui.appMenu.project"), items: [
    { id: "new-project", text: t("ui.appMenu.newFromImage"), action: action(actions.open) },
    { id: "open-project", text: t("ui.appMenu.openAProject"), accelerator: "CmdOrCtrl+Shift+O", action: action(() => actions.openProject()) },
    recent,
    { item: "Separator" }, saveProject, saveProjectAs,
    { item: "Separator" },
    { id: "recover-project", text: t("ui.appMenu.restoreRecoveryBackup"), action: action(actions.recoverProject) },
    redo,
  ] });
  const file = await Submenu.new({
    text: t("ui.appMenu.file"), items: [
      { id: "open-image", text: t("ui.appMenu.openAnImage"), accelerator: "CmdOrCtrl+O", action: action(actions.open) },
      { id: "stack", text: t("ui.appMenu.stackImages"), action: action(actions.stack) },
      { id: "planetary", text: t("ui.planetary.open"), action: action(actions.planetary) },
      { id: "planetary-series", text: t("ui.series.open"), action: action(actions.series) },
      saveImage,
      { item: "Separator" }, project,
      ...(!mac ? [settings, { item: "Separator" as const }, { id: "quit", text: t("ui.appMenu.quit"), accelerator: "CmdOrCtrl+Q", action: actions.quit }] : []),
    ],
  });
  const help = await Submenu.new({
    text: t("ui.appMenu.help"), items: [
      { id: "help", text: t("ui.window.helpAndPreferences"), action: action(actions.help) },
      // L'action native reste disponible pendant les calculs, même si la fenêtre ne répond plus.
      { id: "copy-diagnostic", text: t("ui.appMenu.copyDiagnostic") },
      ...(!mac ? [{ id: "about", text: t("ui.window.aboutHellophotons"), action: action(actions.about) }] : []),
    ],
  });
  const menu = await Menu.new({ items: [
    ...(mac ? [{ text: "HelloPhotons", items: [
      { id: "about", text: t("ui.window.aboutHellophotons"), action: action(actions.about) },
      { item: "Separator" as const }, settings, { item: "Separator" as const },
      { item: "Services" as const, text: t("ui.appMenu.services") }, { item: "Separator" as const },
      { item: "Hide" as const, text: t("ui.appMenu.hideHellophotons") },
      { item: "HideOthers" as const, text: t("ui.appMenu.hideOthers") },
      { item: "ShowAll" as const, text: t("ui.appMenu.showAll") }, { item: "Separator" as const },
      { item: "Quit" as const, text: t("ui.appMenu.quitHellophotons") },
    ] }] : []),
    file,
    { text: t("ui.appMenu.edit"), items: [
      { item: "Undo", text: t("ui.appMenu.undo") }, { item: "Redo", text: t("ui.appMenu.redo") },
      { item: "Separator" },
      { item: "Cut", text: t("ui.appMenu.cut") }, { item: "Copy", text: t("ui.appMenu.copy") },
      { item: "Paste", text: t("ui.appMenu.paste") }, { item: "SelectAll", text: t("ui.appMenu.selectAll") },
    ] },
    { text: t("ui.appMenu.window"), items: [
      { item: "Minimize", text: t("ui.appMenu.minimise") }, { item: "Maximize", text: t("ui.appMenu.maximise") },
      { item: "CloseWindow", text: t("ui.appMenu.closeWindow") },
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
          saveImage.setEnabled(state.hasProject), saveProject.setEnabled(state.canSave),
          saveProjectAs.setEnabled(state.canSave), redo.setEnabled(state.canRedo),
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
