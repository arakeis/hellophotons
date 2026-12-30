// Maquette 45 · une proposition n’est jamais une association.
import { sh, st, nightDate, stackCount, stackNumber } from "../i18n/stack-messages.ts";
import { escapeHtml as e } from "../i18n/session.ts";
import {
  candidates,
  canOverrideGain,
  choice,
  fileName,
  gainMatches,
  gainNotice,
  temperatures,
  type Frame,
  type StackProject,
} from "./stack-model.ts";
import { doubts } from "./stack-summary.ts";
import { tile, type Tiles } from "./stack-pile.ts";

const number = (n: number) => stackNumber(n, 20);
const darkName = (frames: Frame[]) =>
  frames[0].master
    ? st("stack.summary.master", { calibration: st("stack.calibration.single.dark") })
    : stackCount("stack.count.dark", frames.length);
const button = (action: string, label: string, css = "") =>
  `<button type="button" class="${css}" data-do="${e(action)}">${e(label)}</button>`;

export function gainOptions(p: StackProject, lights: Frame[]) {
  const f = lights[0],
    c = choice(p, f);
  if (f.gain == null || lights.some((l) => l.missing)) return [];
  // Un lot déjà accepté reste identifiable même si de nouveaux darks arrivent dans le dossier.
  if (c.darkGainOverride) {
    const ids = new Set(c.links.dark);
    const darks = p.frames.filter((d) => ids.has(d.hash));
    if (gainMatches(c.darkGainOverride, lights, darks)) return [{ lights, darks, active: true, blocked: false }];
  }
  if (c.links.dark?.length) return [];
  const options = candidates(p, f, "dark").flatMap(({ frames: darks, errors }) => {
    if (!errors.includes("gain")) return [];
    const blocked = errors.includes("offset") && errors.every((code) => code === "gain" || code === "offset");
    return blocked || canOverrideGain(lights, darks) ? [{ lights, darks, active: false, blocked }] : [];
  });
  return options.sort(
    (a, b) => +a.blocked - +b.blocked || Math.abs(f.gain! - a.darks[0].gain!) - Math.abs(f.gain! - b.darks[0].gain!),
  );
}

export type GainOption = ReturnType<typeof gainOptions>[number];

export function gainActions(p: StackProject, group: Frame[], index: number, several: boolean) {
  const options = gainOptions(p, group);
  const buttons = options.map(({ lights, darks, active, blocked }, i) => {
    const f = lights[0],
      d = darks[0];
    const label = [
      several ? nightDate(f.night) + " · " + stackCount("stack.count.light", lights.length) : "",
      active ? st("stack.gain.active") : st("stack.gain.review", { light: number(f.gain!), dark: number(d.gain!) }),
      blocked ? st("stack.gain.blocked") : !active && options.length === 1 ? st("stack.gain.change") : "",
      options.length > 1 ? fileName(d.path) : "",
    ]
      .filter(Boolean)
      .join(" · ");
    return button(`line:gain-${index}-${i}`, label + " ›", "sk-gain-open");
  });
  if (buttons.length > 1)
    return `<details><summary>${sh("stack.gain.change")} (${buttons.length})</summary>${buttons.join("")}</details>`;
  return buttons.join("");
}

export type GainStage = "offer" | "confirm" | "skip";

export function gainSheet(p: StackProject, pair: GainOption, id: string, stage: GainStage, tiles: Tiles) {
  const { lights, darks, active, blocked } = pair;
  const f = lights[0],
    d = darks[0];
  const light = number(f.gain!),
    dark = number(d.gain!);
  const caption = (frame: Frame, label: string) =>
    `<figure><i ${tile(tiles, frame.hash)}><span>${e(label)}</span></i>
    <figcaption>${sh("stack.gain.value", { gain: number(frame.gain!) })}</figcaption></figure>`;
  const c = choice(p, f);
  const warnings = [
    ...doubts("dark", darks, f),
    ...candidates(p, f, "dark")
      .filter((lot) => lot.frames.includes(d))
      .flatMap((lot) => lot.warnings),
  ];
  const risk = f.gain! > d.gain! ? sh("stack.gain.risk", { dark, light }) : sh("stack.gain.higher", { dark, light });
  const close = "line:" + id;
  const cancel = button("gain:back", st("stack.workflow.cancel"));
  let title: string,
    text: string,
    actions: string,
    extra = "";
  if (active) {
    title = sh("stack.gain.accepted");
    text = e(gainNotice(c.darkGainOverride!)) + " " + sh("stack.gain.record");
    actions =
      button("gain:remove", st("stack.gain.remove")) +
      button("gain:summary", st("stack.workflow.backToSummary"), "primary");
  } else if (stage === "skip") {
    title = sh("stack.gain.skipAsk");
    text = sh("stack.gain.skipRisk");
    actions = cancel + button("gain:without", st("stack.gain.skip"), "primary");
  } else if (stage === "confirm" && !blocked) {
    title = sh("stack.gain.ask", {
      darks: darkName(darks),
      dark,
      lights: stackCount("stack.count.light", lights.length),
      light,
    });
    text = risk + " " + sh("stack.gain.scope");
    if (
      c.links.bias?.length &&
      (!c.links.flat?.length ||
        c.links.darkFlat?.length ||
        p.frames.some((x) => x.master && c.links.flat?.includes(x.hash)))
    )
      text += " " + sh("stack.gain.bias");
    actions = cancel + button("gain:accept", st("stack.gain.accept"), "primary");
  } else {
    title = blocked ? sh("stack.gain.blocked") : warnings.length ? sh("stack.gain.different") : sh("stack.gain.offer");
    text = blocked ? sh("stack.gain.offset", { light: number(f.offset!), dark: number(d.offset!) }) : risk;
    if (!blocked)
      extra = `<details><summary>${sh("stack.gain.why")}</summary><p>${sh("stack.gain.hint")}</p></details>`;
    actions =
      button("gain:skip", st("stack.gain.skip"), "link") +
      (blocked ? "" : button("gain:confirm", st("stack.gain.use"), "manual")) +
      button("gain:choose", st("stack.gain.choose"), "primary");
  }
  const delta = d.gain! - f.gain!;
  const metadata = [
    f.camera,
    nightDate(f.night),
    number(f.exposure) + " s",
    temperatures(lights),
    !blocked && f.offset != null ? "Offset " + number(f.offset) : "",
  ]
    .filter(Boolean)
    .join(" · ");
  return `<div class="sk-veil" data-do="${e(close)}"></div>
  <section class="sk-sheet sk-gain" role="dialog" aria-modal="true" aria-labelledby="sk-gain-title" aria-describedby="sk-gain-msg">
    <div class="sk-line"><h2 class="grow" id="sk-gain-title" tabindex="-1">${sh("stack.gain.title")}</h2>${button(close, st("stack.home.close"), "link")}</div>
    <p>${e(metadata)}</p>
    <div class="gain-match">${caption(f, stackCount("stack.count.light", lights.length))}
      <b>${delta > 0 ? "+" : "−"}${number(Math.abs(delta))}</b>${caption(d, darkName(darks))}</div>
    <small class="gain-source">${e([fileName(d.path), temperatures(darks)].join(" · "))}</small>
    <div id="sk-gain-msg" class="${blocked ? "blocked" : ""}"><strong>${active ? "✓" : "⚠"} ${title}</strong>
      <p>${text}</p>${warnings.map((w) => `<p class="warn">${e(w)}</p>`).join("")}${extra}</div>
    <div class="sk-line gain-actions">${actions}</div>
    <small>${sh("stack.gain.auto")} · ${active ? sh("stack.gain.active") : sh("stack.gain.unlinked")}</small>
  </section>`;
}
