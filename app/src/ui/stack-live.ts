import { st, sh, stackCount, stackNumber } from "../i18n/stack-messages.ts";
import { sessionLanguage } from "../i18n/session.ts";
import { locales } from "../i18n/language.ts";
import { native } from "../i18n/session.ts";
// Écran de calcul (maquette 28) : la pile s’aligne, l’image se forme et chaque
// message du moteur laisse une trace. Rien n’est simulé.
import { MIN_REJECT } from "./stack-model.ts";
import { picture, sampled, tile, type Tiles } from "./stack-pile.ts";

const e = (v: string) => v.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);

interface LegacyProgress {
  stage: string;
  n: number;
  total: number;
  message: string;
  free: number | null;
}
const historicalStages = {
  Dossiers: "folders",
  Inventaire: "inventory",
  "Sources du master": "masterSources",
  "Masters": "masters",
  "Médiane": "median",
  "Mesures": "measure",
  "Alignement": "align",
  "Reprise": "resume",
  "Pixels défectueux": "cosmetic",
  "Projection": "project",
  "Debayering": "debayer",
  "Intégration": "integrate",
  "Bilan": "report",
  "Écriture": "write",
  "Vérification": "verify",
} as const;
type StageCode = typeof historicalStages[keyof typeof historicalStages];
type Payload =
  | { messageKind: "folder"; path: string }
  | { messageKind: "frame"; frameName: string; frameHash: string }
  | { messageKind: "inventory"; fileName: string | null; counts: number[]; source?: number; elapsedMs?: number }
  | { messageKind: "channel"; channel: string; percent: number }
  | { messageKind: "notice"; notice: unknown };
export type Message = LegacyProgress & ({ stageCode: StageCode } & Payload | { stageCode?: undefined });

export function progressEvent(event: Message) {
  const { stage, message } = event;
  const code = event.stageCode ?? (Object.hasOwn(historicalStages, stage) ? historicalStages[stage as keyof typeof historicalStages] : undefined);
  const known = Object.hasOwn(historicalStages, stage);
  const name = code ? native.stage(code, stage) : stage;
  let text = message, detail = "", frameName = "", frameHash = "", channel = "", counts: number[] | undefined;
  if (event.stageCode) {
    switch (event.messageKind) {
      case "folder": text = event.path; break;
      case "frame": text = frameName = event.frameName; frameHash = event.frameHash; break;
      case "inventory": text = event.fileName ?? native.inventoryDone(); counts = event.counts; break;
      case "channel":
        channel = native.stage("integrate", name);
        channel = native.message({ code: "stack.channel." + event.channel, args: {} }).text;
        text = native.channel(event.channel, event.percent, message);
        break;
      case "notice": {
        const rendered = native.message(event.notice, message);
        text = rendered.text;
        detail = rendered.detail ?? (text === message ? "" : message);
        break;
      }
    }
  } else if (known) {
    if (code === "inventory") {
      const match = /^(.*)\t(\d+(?:,\d+){6})$/s.exec(message);
      if (match) {
        counts = match[2].split(",").map(Number);
        text = event.n >= event.total ? native.inventoryDone() : match[1];
      }
    }
    if (code === "project" || code === "debayer" || code === "cosmetic") frameName = message;
    if (code === "integrate") {
      const match = /^(Canal rouge|Canal vert|Canal bleu|Champ) · (\d+) %$/.exec(message);
      if (match) {
        const channels = { "Canal rouge": "red", "Canal vert": "green", "Canal bleu": "blue", Champ: "field" } as const;
        const id = channels[match[1] as keyof typeof channels];
        channel = native.message({ code: "stack.channel." + id, args: {} }).text;
        text = native.channel(id, +match[2], message);
      }
    }
  }
  return { code, name, text, detail, frameName, frameHash, channel, counts };
}
/** Vue calculée par le moteur, sans effet sur le résultat. */
export interface View {
  look: "pose" | "stack" | "result";
  poses: number;
  image: string;
  size: [number, number];
  stars: [number, number][];
  grain: number | null;
}
interface Stage {
  step: number;
  /** Nom dans le journal. */
  name: string;
  title: string;
  /** Unité du compteur. Sans elle, l’avancement s’affiche en pourcentage. */
  unit?: string;
  /** Part de l’étape, à peu près proportionnelle à sa durée. */
  share: number;
}
const stepTerms = [
  ["calibration", st("stack.progress.trackCalibration")],
  ["alignement", native.stage("align", "Alignement")],
  ["empilement", st("stack.progress.trackStacking")],
  ["", native.stage("verify", "Vérification")],
] as const;
export const steps = stepTerms.map(([, label]) => label);
const prepare = st("stack.progress.preparingYourCalibrations"),
  verify = st("stack.progress.checkingYourResult"),
  search = st("stack.progress.checkingForDefectivePixels");
/** Noms du moteur, traduits dans les termes habituels de l’empilement. */
export const stages: Record<string, Stage> = {
  masterSources: { step: 0, name: st("stack.progress.masterSourceImages"), title: prepare, unit: st("stack.progress.imagesChecked"), share: 0.1 },
  masters: { step: 0, name: native.stage("masters", "Masters"), title: prepare, unit: st("stack.progress.imagesRead"), share: 0.1 },
  median: { step: 0, name: st("stack.progress.buildingTheMaster"), title: prepare, share: 0.1 },
  measure: { step: 0, name: st("stack.progress.starDetection"), title: st("stack.progress.detectingYourStars"), unit: st("stack.progress.exposuresMeasured"), share: 0.7 },
  align: { step: 1, name: st("stack.progress.alignmentCalculating"), title: st("stack.progress.calculatingTheAlignment"), unit: st("stack.progress.alignmentsCalculated"), share: 0.04 },
  resume: { step: 1, name: st("stack.progress.workingFiles"), title: st("stack.progress.checkingWorkingFiles"), unit: st("stack.progress.filesChecked"), share: 0.02 },
  cosmetic: { step: 1, name: native.stage("cosmetic", "Pixels défectueux"), title: search, unit: st("stack.progress.exposuresInspected"), share: 0.1 },
  project: { step: 1, name: st("stack.progress.alignmentApplying"), title: st("stack.progress.yourImageIsTakingShape"), unit: st("stack.progress.exposuresAligned"), share: 0.84 },
  integrate: { step: 2, name: st("stack.progress.trackStacking"), title: st("stack.progress.stackingYourExposures"), share: 1 },
  report: { step: 3, name: native.stage("report", "Bilan"), title: verify, share: 0.3 },
  write: { step: 3, name: native.stage("write", "Écriture"), title: verify, share: 0.4 },
  verify: { step: 3, name: native.stage("verify", "Vérification"), title: verify, share: 0.3 },
};
/** Opération annoncée par le moteur avant l’alignement de chaque pose couleur. */
const DEBAYER = "debayer";
export interface Entry {
  /** Heure du message, en millisecondes. */
  at: number;
  /** Durée de l’opération précédente. */
  took: number;
  name: string;
  count: string;
  text: string;
  detail?: string;
}
export const lasting = (ms: number) => {
  const s = Math.max(0, Math.round(ms / 1000));
  if (s < 60) return st("stack.progress.seconds", { seconds: s });
  const m = Math.floor(s / 60);
  return m < 60 ? st("stack.progress.minutesAndSeconds", { minutes: m, seconds: String(s % 60).padStart(2, "0") }) : st("stack.progress.hoursAndMinutes", { hours: Math.floor(m / 60), minutes: String(m % 60).padStart(2, "0") });
};
const decimal = (n: number) => n.toLocaleString(locales[sessionLanguage], { maximumFractionDigits: 1 });

/** Suit les messages du moteur, sans rien afficher. */
export class Progress {
  stage = "";
  n = 0;
  total = 0;
  text = "";
  channel = "";
  free: number | null = null;
  /** Rang de la pose en cours, sur toutes celles du calcul. */
  now = -1;
  /** Où en est cette pose, quand elle passe par le debayering. */
  part: "" | "debayer" | "align" = "";
  /** Dernières poses dont l’alignement est calculé, puis appliqué. */
  aligned = -1;
  joined = -1;
  /** Poses que l’alignement a mises de côté. */
  out = new Set<number>();
  /** Avancement de l’étape, et sa valeur au début de l’opération en cours. */
  fraction = 0;
  private base = 0;
  /** Rang au début du décompte : une opération peut reprendre là où elle s’était arrêtée. */
  private from = 0;
  view?: View;
  /** Grain mesuré après chaque aperçu. */
  curve: [number, number][] = [];
  entries: Entry[] = [];
  since: number;
  last: number;
  start: number;
  names: string[];
  hashes: string[];
  rejecting: boolean;
  /** Mesures et alignement seuls, sans empilement. */
  partial: boolean;
  constructor(names: string[], now: number, { rejecting = true, partial = false, hashes = [] as string[] } = {}) {
    this.names = names;
    this.hashes = hashes;
    this.rejecting = rejecting;
    this.partial = partial;
    this.start = this.since = this.last = now;
  }
  get info() {
    return stages[this.stage];
  }
  get step() {
    return this.info?.step ?? 0;
  }
  get title() {
    if (this.stage === "integrate" && this.rejecting && this.kept >= MIN_REJECT) return st("stack.progress.stackingAndRejectingTrails");
    return this.info?.title ?? st("stack.progress.preparingTheCalculation");
  }
  /** Poses réellement réunies. */
  get kept() {
    return this.names.length - this.out.size;
  }
  receive(event: Message, now: number, clock = now) {
    const { n, total, free } = event;
    const { code: sent, name, text, detail, frameName, frameHash, channel } = progressEvent(event);
    this.channel = channel;
    // Le debayering et l’alignement d’une pose se suivent sous le même compteur.
    const mosaic = sent === DEBAYER,
      stage = mosaic ? "project" : (sent ?? ""),
      again = this.part === "debayer" && stage === "project" && !mosaic;
    this.part = mosaic ? "debayer" : again ? "align" : "";
    if (stage !== this.stage) {
      const before = this.step;
      this.stage = stage;
      if (this.step !== before) this.fraction = 0;
      this.base = this.fraction;
      [this.from, this.since] = [n, now];
    } else if (n < this.n) [this.from, this.since] = [n, now];
    [this.n, this.total, this.text, this.free] = [n, total, text, free];
    const share = total ? Math.min(1, n / total) : 0;
    const part = total > this.from ? Math.min(1, (n - this.from) / (total - this.from)) : share;
    if (this.info) {
      // Des masters déjà prêts ou une reprise sautent des opérations : seules
      // celles qui peuvent encore venir se partagent le reste de la barre.
      const order = Object.keys(stages);
      const coming = order.slice(order.indexOf(stage)).filter((name) => stages[name].step === this.step && !(this.partial && this.step === 1 && name !== stage));
      const weight = this.info.share / coming.reduce((sum, name) => sum + stages[name].share, 0);
      // Une seconde référence relance l’alignement : la barre ne recule pas.
      this.fraction = Math.max(this.fraction, this.base + (1 - this.base) * weight * part);
    }
    if (!again) this.follow(stage, n, total, frameName, frameHash);
    const count = !total ? "" : this.info && !this.info.unit && total > 3 ? st("stack.progress.percentage", { value: Math.floor(100 * share) }) : `${stackNumber(Math.min(n + 1, total))}/${stackNumber(total)}`;
    this.entries.push({ at: clock, took: now - this.last, name: mosaic ? name : (this.info?.name ?? name), count, text, detail });
    this.last = now;
  }
  private follow(stage: string, n: number, total: number, frameName: string, frameHash: string) {
    this.now = -1;
    const end = n >= total;
    if (stage === "measure" || stage === "align") {
      if (!end) this.now = n;
      if (stage === "align") this.aligned = Math.max(this.aligned, end ? this.names.length - 1 : n);
      return;
    }
    if (stage === "cosmetic") this.now = frameHash ? this.hashes.indexOf(frameHash) : this.names.indexOf(frameName);
    if (stage !== "project") {
      if (this.step > 1) this.joined = this.names.length - 1;
      return;
    }
    this.aligned = this.names.length - 1;
    // Le moteur saute les poses mises de côté. Deux nuits peuvent porter les mêmes noms.
    let at = end ? this.names.length : frameHash ? this.hashes.indexOf(frameHash, this.joined + 1) : this.names.indexOf(frameName, this.joined + 1);
    if (at < 0) at = Math.min(this.joined + 1, this.names.length - 1);
    for (let i = this.joined + 1; i < at; ++i) this.out.add(i);
    this.joined = Math.min(at, this.names.length - 1);
    if (!end) this.now = at;
  }
  show(view: View) {
    this.view = view;
    if (view.grain != null && view.poses > 1) this.curve.push([view.poses, view.grain]);
  }
  /** Compteur de l’opération en cours. */
  get count() {
    if (!this.total) return "";
    if (this.info && !this.info.unit) return this.total > 3 ? st("stack.progress.percentage", { value: Math.floor((100 * this.n) / this.total) }) : st("stack.progress.nearlyDone");
    return `${stackNumber(Math.min(this.n + 1, this.total))} / ${stackNumber(this.total)}`;
  }
  left(now: number) {
    const done = this.n - this.from;
    if (done < 3 || this.n >= this.total) return "";
    return st("stack.progress.aboutLeftForThisOperation", { duration: lasting(((now - this.since) * (this.total - this.n)) / done) });
  }
  /** Sans message depuis longtemps au regard des précédents. */
  quiet(now: number) {
    const usual = this.entries.slice(-12).reduce((m, x) => Math.max(m, x.took), 0);
    const silent = now - this.last;
    return silent > Math.max(8000, 2 * usual) ? silent : 0;
  }
}

const closing: Record<string, string> = {
  report: st("stack.progress.preparingTheReport"),
  write: st("stack.progress.savingTheImage"),
  verify: st("stack.progress.checkingSavedFiles"),
};
/** Texte posé sur l’aperçu. */
export function caption(p: Progress): [string, string] {
  const v = p.view;
  if (!v) return [st("stack.progress.yourPreviewIsOnTheWay"), st("stack.progress.itStartsWithTheFirstAlignedExposure")];
  if (v.look === "pose") return [st("stack.progress.aSingleExposure"), p.step < 1 ? (v.stars.length ? st("stack.progress.circlesMarkTheDetectedStars") : st("stack.progress.calibratedLight")) : st("stack.progress.starsActAsReferencePointsForAligning")];
  if (p.step === 2) return [st("stack.progress.stackingInProgress", { exposures: stackCount("stack.count.pose", v.poses) }), p.channel];
  if (p.step === 3 || v.look === "result") return [st("stack.progress.combinedExposures", { count: v.poses }), closing[p.stage] ?? closing.report];
  return [st("stack.progress.interimPreview", { exposures: stackCount("stack.count.pose", v.poses) }), st("stack.progress.grainDecreasesWithEachAlignedExposure")];
}
/** Position de la bande en cours et canal, pendant l’empilement. */
export function band(p: Progress, channels: number) {
  if (p.stage !== "integrate" || !p.total || p.n >= p.total) return;
  const x = (p.n / p.total) * channels;
  const channel = Math.min(channels - 1, Math.floor(x));
  return { channel, top: x - channel };
}

/** Désordre fixe d’une carte : la pile ne bouge pas d’un affichage à l’autre. */
const scatter = (i: number) => {
  const q = (k: number, size: number) => (Math.sin((i + 1) * k) * size).toFixed(1);
  return `--x:${q(3.1, 17)};--y:${q(5.7, 17)};--r:${q(2.3, 13)}`;
};
export function liveHtml(o: {
  hashes: string[];
  tiles: Tiles;
  subtitle: string;
  /** Étapes montrées, 2 pour la préparation seule. */
  steps: number;
  /** Termes du mini-wiki. */
  term: (label: string, id?: string) => string;
}) {
  const cards = sampled(o.hashes.length);
  return `<div class="sk-live"><section class="left"><div><h2 role="status" class="title" tabindex="-1">${sh("stack.progress.preparingTheCalculation")}</h2><p>${e(o.subtitle)}</p>
      <ol class="track">${stepTerms.slice(0, o.steps).map(([id, label]) => `<li>${o.term(label, id || undefined)}</li>`).join("")}</ol></div>
      <div class="stage"><div class="sk-pile live" style="--c:${cards.length}" aria-hidden="true"><i class="floor"></i>${cards
        .map((i, j) => `<i ${tile(o.tiles, o.hashes[i], j).replace(/"$/, `;${scatter(j)}"`)} data-card="${i}"></i>`)
        .join("")}</div></div>
      <div class="count"><div class="chain" hidden><small>${sh("stack.progress.eachExposure")}</small><span>${o.term(native.stage("debayer", "Debayering"), "debayering")}</span><i aria-hidden="true">→</i><span>${o.term(native.stage("align", "Alignement"), "alignement")}</span></div><strong></strong><span></span></div></section>
    <section class="view"><img class="old" alt=""><img class="new" alt=""><svg class="stars" preserveAspectRatio="xMidYMid slice" aria-hidden="true"></svg><div class="scan" hidden></div>
      <div class="tag"><b></b><small></small></div>
      <div class="grain" hidden><b></b><small>${sh("stack.progress.comparedWithASingleExposure")}</small><svg viewBox="0 0 100 30" preserveAspectRatio="none" aria-hidden="true"><path vector-effect="non-scaling-stroke"/></svg></div></section>
    <footer><div class="pulse"><span class="beat"></span><div><div class="bars" role="img" aria-label="${sh("stack.progress.durationOfRecentOperations")}"></div><span class="life"></span></div></div>
      <div class="log" role="log" aria-live="off" aria-label="${sh("stack.progress.processingLog")}" tabindex="0"></div>
      <div class="btns"><button type="button" data-do="log" aria-expanded="false">${sh("stack.progress.fullLog")}</button><button type="button" data-do="stop">${sh("stack.home.stop")}</button></div></footer></div>`;
}
const hour = (at: number) => new Date(at).toLocaleTimeString(locales[sessionLanguage]);
const LINES = 3000;

/** Écrit l’état dans la page, au plus une fois par image affichée. */
export class Live {
  private root: HTMLElement;
  private progress: Progress;
  private channels: number;
  private logged = 0;
  private shown?: View;
  private asked = 0;
  private timer: number;
  private size: (n: number | null) => string;
  private calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
  constructor(root: HTMLElement, progress: Progress, channels: number, size: (n: number | null) => string) {
    this.root = root;
    this.progress = progress;
    this.channels = channels;
    this.size = size;
    this.timer = window.setInterval(() => this.life(), 500);
    root.addEventListener("click", (ev) => {
      const button = (ev.target as Element).closest<HTMLElement>('[data-do="log"]');
      if (!button) return;
      const open = this.get(".log").classList.toggle("full");
      button.setAttribute("aria-expanded", String(open));
      button.textContent = open ? st("stack.progress.collapseLog") : st("stack.progress.fullLog");
      this.end();
    });
    this.paint();
  }
  private get<T extends HTMLElement = HTMLElement>(selector: string) {
    return this.root.querySelector<T>(selector)!;
  }
  private write(selector: string, text: string) {
    const node = this.get(selector);
    if (node.textContent !== text) node.textContent = text;
  }
  update() {
    // Une fenêtre masquée ne dessine plus : l’état se rattrape au retour.
    this.asked ||= requestAnimationFrame(() => {
      this.asked = 0;
      this.paint();
    });
  }
  close() {
    window.clearInterval(this.timer);
    cancelAnimationFrame(this.asked);
  }
  private end() {
    const log = this.get(".log");
    log.scrollTop = log.scrollHeight;
  }
  private life() {
    const p = this.progress,
      now = performance.now(),
      quiet = p.quiet(now);
    this.get("footer").classList.toggle("slow", !!quiet);
    this.write(
      ".life",
      quiet
        ? st("stack.progress.slowOperation", { duration: lasting(quiet) })
        : st("stack.progress.activeOperation", { duration: lasting(now - p.start), space: p.free == null ? "" : st("stack.progress.freeSpaceSuffix", { space: this.size(p.free) }) }),
    );
    const left = p.left(now),
      unit = p.info?.unit ?? "";
    this.write(".count strong", p.count);
    this.write(".count > span", [unit, left].filter(Boolean).join(" · "));
  }
  private paint() {
    const p = this.progress;
    this.write(".title", p.title);
    this.root.querySelectorAll<HTMLElement>(".track li").forEach((li, i) => {
      li.className = i === p.step ? "on" : i < p.step ? "done" : "";
      li.style.setProperty("--p", String(i < p.step ? 1 : i > p.step ? 0 : p.fraction));
      if (i === p.step) li.setAttribute("aria-current", "step");
      else li.removeAttribute("aria-current");
    });
    const chain = this.get(".chain");
    chain.hidden = !p.part;
    chain.querySelectorAll("span").forEach((x, i) => (x.className = p.part === (i ? "align" : "debayer") ? "on" : i ? "" : "done"));
    this.stack();
    this.image();
    this.journal();
    this.life();
  }
  private stack() {
    const p = this.progress,
      pile = this.get(".sk-pile"),
      cards = [...pile.querySelectorAll<HTMLElement>("[data-card]")];
    // Une carte peut représenter plusieurs poses d’une longue série.
    const current = cards.filter((c) => +c.dataset.card! <= p.now).at(-1);
    for (const card of cards) {
      const i = +card.dataset.card!;
      card.classList.toggle("al", i <= p.aligned);
      card.classList.toggle("lit", i <= p.joined && !p.out.has(i));
      card.classList.toggle("out", p.out.has(i));
      card.classList.toggle("now", p.now >= 0 && card === current);
    }
    pile.style.setProperty("--f", String(p.step < 2 ? 0 : p.step > 2 ? 1 : p.fraction));
    pile.classList.toggle("done", p.step > 2);
    const last = cards.filter((c) => !p.out.has(+c.dataset.card!)).at(-1);
    if (p.view?.look === "result" && last && picture(p.view.image) && !last.dataset.result) {
      last.dataset.result = "true";
      last.style.backgroundImage = `url(${p.view.image})`;
    }
  }
  private image() {
    const p = this.progress,
      v = p.view,
      [title, text] = caption(p);
    this.write(".tag b", title);
    this.write(".tag small", text);
    const at = band(p, this.channels),
      scan = this.get(".scan");
    scan.hidden = !at;
    if (at) {
      scan.style.top = `${100 * at.top}%`;
      scan.style.setProperty("--c", this.channels === 3 ? ["#ff5a4d88", "#46e08a77", "#4d9bff88"][at.channel] : "#cfe0ff66");
    }
    const grain = p.curve.at(-1)?.[1] ?? 0;
    this.get(".grain").hidden = grain < 1.05;
    if (grain >= 1.05) {
      this.write(".grain b", st("stack.progress.grain", { factor: decimal(grain) }));
      const d = [[1, 1] as [number, number], ...p.curve].map(([n, g], i) => `${i ? "L" : "M"}${(100 * (n - 1)) / Math.max(1, p.kept - 1)} ${28 - 26 / g}`).join("");
      // Le grain descend : la courbe aussi.
      this.get(".grain path").setAttribute("d", d);
    }
    if (!v || v === this.shown || !picture(v.image)) return;
    const next = this.get<HTMLImageElement>("img.new"),
      old = this.get<HTMLImageElement>("img.old");
    const first = !this.shown;
    this.shown = v;
    const stars = this.get(".stars");
    stars.setAttribute("viewBox", `0 0 ${+v.size[0]} ${+v.size[1]}`);
    const r = v.size[0] / 95;
    stars.innerHTML = v.stars.map(([x, y]) => `<circle cx="${+x * v.size[0]}" cy="${+y * v.size[1]}" r="${r}"/>`).join("");
    if (!first) old.src = next.src;
    next.src = v.image;
    next.alt = v.look === "pose" ? st("stack.progress.aCalibratedLight") : v.look === "stack" ? st("stack.progress.interimImagePreview") : st("stack.progress.stackedImage");
    if (!this.calm) next.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 450, easing: "ease-out" });
  }
  private journal() {
    const all = this.progress.entries;
    if (this.logged === all.length) return;
    const log = this.get(".log");
    // Ne pas ramener en bas quelqu’un qui relit le début.
    const follow = !log.classList.contains("full") || log.scrollHeight - log.scrollTop - log.clientHeight < 40;
    const part = document.createDocumentFragment();
    for (const x of all.slice(Math.max(this.logged, all.length - LINES))) {
      const line = document.createElement("div"),
        name = document.createElement("em");
      name.textContent = `${x.name} ${x.count}`;
      line.append(hour(x.at) + "  ", name, x.text);
      if (x.detail) {
        const original = document.createElement("details");
        const summary = document.createElement("summary");
        summary.textContent = st("stack.calibration.originalReason");
        original.append(summary, x.detail);
        line.append(original);
      }
      part.append(line);
    }
    log.append(part);
    while (log.childElementCount > LINES) log.firstElementChild!.remove();
    this.logged = all.length;
    if (follow) this.end();
    const recent = all.slice(-24),
      most = Math.max(1, ...recent.map((x) => x.took));
    this.get(".bars").innerHTML = recent.map((x) => `<i style="height:${(12 + (88 * x.took) / most).toFixed(0)}%"></i>`).join("");
    if (!this.calm)
      this.get(".beat").animate([{ boxShadow: "0 0 0 0 #3ccf8ecc", transform: "scale(1.35)" }, { boxShadow: "0 0 0 1em #3ccf8e00", transform: "none" }], 600);
  }
}
