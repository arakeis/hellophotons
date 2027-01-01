import { invoke } from "../i18n/ipc.ts";
import { display, errorText, escapeHtml, t } from "../i18n/session.ts";
import type { ProjectView } from "../types";
import type { ColorParams } from "./color-form.ts";
import { diagram, icons } from "./optical-diagram.ts";
import { setupDecision, setupText as text, type ResponseProfile, type SetupAction } from "./optical-setup.ts";
import "./optical-dialog.css";

type Selection = {
  action: Exclude<SetupAction, "change">;
  profile: ResponseProfile | null;
  removed: boolean;
};

// Utiliser la même vue calculée que le canevas principal, y compris avec WebGL.
async function thumbnail(canvas: HTMLCanvasElement, project: ProjectView) {
  const size = Math.min(project.width, project.height);
  const buffer = await invoke<ArrayBuffer>("render_view", {
    after: true,
    raw: false,
    x: (project.width - size) / 2,
    y: (project.height - size) / 2,
    w: size,
    h: size,
    outW: canvas.width,
    outH: canvas.height,
  });
  const image = new ImageData(new Uint8ClampedArray(buffer), canvas.width, canvas.height);
  canvas.getContext("2d")?.putImageData(image, 0, 0);
}

export function opticalDialog(
  project: ProjectView,
  params: ColorParams,
  filterName: string,
  suggested: ResponseProfile | null,
  commit: (choice: Selection) => void,
  canEditFilter = true,
) {
  const dialog = document.createElement("dialog");
  dialog.className = "optical-dialog";
  dialog.setAttribute("aria-labelledby", "optical-title");
  const base = setupDecision(project, params.filter);
  const canImport = base.title === "solar";
  let profile = params.responseProfile ?? suggested;
  let removed = false;
  let revision = 0;
  let action: SetupAction, alternative: SetupAction | undefined;
  const object = project.identity?.object || project.analysis?.header.object || project.name;
  dialog.innerHTML = `
    <header><div><small>${text("step")}</small><h2 id="optical-title">${text("title")}</h2></div>
      <span>${text(project.sky ? "solved" : "unsolved")}</span></header>
    <figure>
      <div class="scene"><canvas width="440" height="440" aria-hidden="true"></canvas>${diagram}</div>
      <figcaption>
        <span><small>${text("image")}</small>${escapeHtml(object)}</span>
        <span><small>${t("steps.colorForm.filter")}</small>${escapeHtml(filterName)}</span>
        <span><small>${t("steps.colorForm.camera")}</small>${escapeHtml(params.camera || t("steps.colorForm.unspecified"))}</span>
        <span><small>${text("profile")}</small><b data-columns></b></span>
      </figcaption>
      <div class="brace"><span></span></div>
    </figure>
    <section class="opt-fields">
      <div><small>${t("steps.colorForm.filter")}</small>
        <button data-edit type="button" ${canEditFilter ? "" : "disabled"}>${escapeHtml(filterName)} · ${text("edit")}</button></div>
      <div ${canImport ? "" : "hidden"}><small>${text("profile")}</small>
        <input data-color-profile-file type="file" accept=".csv,text/csv" hidden>
        <button type="button" data-color-profile-import></button>
        <button type="button" data-color-profile-remove>${t("steps.colorForm.removeProfile")}</button>
      </div>
    </section>
    <p role="alert" data-color-profile-error></p>
    <fieldset><legend>${text("question")}</legend>
      <div class="answers">
        <label><input type="radio" name="decl" value="yes">${text("yes")}</label>
        <label><input type="radio" name="decl" value="no"><span data-no></span></label>
        <label><input type="radio" name="decl" value="unsure">${text("unsure")}</label>
      </div>
      <small data-explain></small>
    </fieldset>
    <section class="opt-result" role="status" aria-live="polite">
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"></svg>
      <div><h3></h3><p data-reason></p>
        <details><summary>${text("conditions")}</summary><p data-conditions></p>
          <p ${canImport ? "" : "hidden"}>${t("steps.colorForm.commaSeparatedCsvWithDecimalPoints")}
          <code>nm,r,v,b</code>${t("steps.colorForm.then")} <code>transmission</code>
          ${t("steps.colorForm.ifUsingASeparateFilterResponse")}</p></details>
      </div>
    </section>
    <footer><button type="button" data-cancel>${text("cancel")}</button>
      <button type="button" data-other></button><button type="button" class="btn primary" data-accept></button>
    </footer>`;
  const el = <T extends HTMLElement = HTMLElement>(selector: string) => dialog.querySelector<T>(selector)!;
  const input = el<HTMLInputElement>("[data-color-profile-file]");
  const accept = el<HTMLButtonElement>("[data-accept]");
  const other = el<HTMLButtonElement>("[data-other]");
  const upload = el<HTMLButtonElement>("[data-color-profile-import]");
  const remove = el<HTMLButtonElement>("[data-color-profile-remove]");
  const error = el("[data-color-profile-error]");

  function update(problem?: string) {
    const d = setupDecision(project, params.filter, profile);
    const column = profile?.transmissionSource === "csvColumn";
    const known = column || profile?.transmissionSource === "rgb";
    const scope = problem ? "verify" : d.scope;
    const tone = problem ? "warn" : d.tone;
    const symbol = (id: string, visible: boolean) =>
      el("#opt-" + id).setAttribute("visibility", visible ? "visible" : "hidden");
    symbol("ring", d.primary !== "filter");
    symbol("unresolved", d.primary === "filter");
    symbol("lines", !column);
    symbol("factor", column);
    symbol("twice", scope === "twice");
    el("#opt-csv").style.opacity = profile ? "1" : ".25";
    el("#opt-link").style.opacity = canImport && profile ? "1" : ".16";
    el("[data-columns]").textContent = text(!profile ? "absent" : !known ? "old" : column ? "five" : "four");
    el(".brace").dataset.scope = scope;
    el(".brace span").textContent = text(scope);
    upload.textContent = profile ? profile.name + " · " + text("change") : t("steps.colorForm.importACsvProfile");
    remove.hidden = !profile;
    el("fieldset").hidden = !canImport || !known;
    el("[data-no]").textContent = text(column ? "column" : "no");
    const first = profile?.rows[0]?.[0];
    const last = profile?.rows.at(-1)?.[0];
    const range = typeof first === "number" && typeof last === "number"
      ? `${display.number(first)}–${display.number(last)} nm · ` : "";
    el("[data-explain]").textContent = range + text(column ? "factor" : "check");
    const value = profile?.filterInRgb == null ? "unsure" : profile.filterInRgb ? "yes" : "no";
    el<HTMLInputElement>(`[value="${value}"]`).checked = true;
    el(".opt-result").dataset.tone = tone;
    el(".opt-result svg").innerHTML = icons[tone];
    el("h3").textContent = text(problem ? "verify" : d.title);
    el("[data-reason]").textContent = problem || text(d.reason);
    el("details").hidden = d.primary === "filter" || d.primary === "balance";
    el("[data-conditions]").textContent =
      d.primary === "use" && !problem
        ? text("requirements") + " " + t("steps.colorForm.calibrationWithThisProfileMayDownload")
        : text("solarInfo");
    action = problem ? "change" : d.primary;
    alternative = problem ? "useSolar" : d.alt;
    accept.textContent = text(action);
    accept.disabled = !canEditFilter && action === "filter";
    other.hidden = !alternative;
    other.textContent = alternative ? text(alternative) : "";
  }

  function busy(value: boolean) {
    accept.disabled = value || !canEditFilter && action === "filter";
    other.disabled = upload.disabled = remove.disabled = value;
    el<HTMLFieldSetElement>("fieldset").disabled = value;
  }

  async function check() {
    const current = ++revision;
    error.textContent = "";
    if (!profile || setupDecision(project, params.filter, profile).primary !== "use") {
      update();
      return;
    }
    busy(true);
    update(text("checking"));
    try {
      await invoke("check_color_profile", { profile });
      if (current === revision) update();
    } catch (e) {
      if (current === revision) update(errorText(e));
    } finally {
      if (current === revision) busy(false);
    }
  }

  function select(kind: SetupAction) {
    if (kind === "change") return input.click();
    dialog.close();
    commit({ action: kind, profile: kind === "use" ? profile : null, removed });
  }
  accept.onclick = () => select(action);
  other.onclick = () => {
    if (alternative) select(alternative);
  };
  el("[data-edit]").onclick = () => select("filter");
  el("[data-cancel]").onclick = () => dialog.close();
  el("fieldset").onchange = (e) => {
    const value = (e.target as HTMLInputElement).value;
    if (profile) profile = { ...profile, filterInRgb: value === "unsure" ? undefined : value === "yes" };
    void check();
  };
  upload.onclick = () => input.click();
  remove.onclick = () => {
    profile = null;
    removed = true;
    void check();
    upload.focus();
  };
  input.onchange = async () => {
    const file = input.files?.[0];
    input.value = "";
    if (!file) return;
    const current = ++revision;
    busy(true);
    try {
      if (file.size > 64 * 1024) throw Error(t("steps.colorForm.theProfileMustBeNoLarger"));
      const imported = await invoke<ResponseProfile>("import_color_profile", {
        name: file.name,
        csv: await file.text(),
      });
      if (current !== revision) return;
      profile = imported;
      error.textContent = "";
      update();
    } catch (e) {
      if (current === revision) error.textContent = errorText(e);
    } finally {
      if (current === revision) busy(false);
    }
  };
  dialog.onclose = () => {
    revision++;
    dialog.remove();
  };
  document.body.append(dialog);
  dialog.showModal();
  void check();
  void thumbnail(el("canvas"), project).catch(() => {
    el("canvas").hidden = true;
  });
  return dialog;
}
