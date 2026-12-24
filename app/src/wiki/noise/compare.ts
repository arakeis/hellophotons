import { t } from "../../i18n/session";
import { bindDivider, divider, dragDivider, position } from "../../ui/comparison";
import { adjacentDifference, boostDetails, boostExample, exampleGain, quietPatch, region, sampleSize, type Point, type Size } from "./geometry";

type Source = HTMLCanvasElement | HTMLImageElement;

/** Deux copies locales dans un repère commun. Les commandes de la vue principale
 * et les pixels de la loupe restent intacts, même pendant un déplacement. */
export function mountComparison(box: HTMLElement) {
  box.innerHTML = `
    <div class="noise-field">
      <canvas></canvas><canvas></canvas>
      ${divider()}
      <button type="button" class="noise-marker" aria-label="${t("wiki.noise.patchLabel")}"></button>
    </div>
    <div class="noise-crops" role="group" aria-label="${t("wiki.noise.pair")}">
      <div><canvas></canvas><span></span></div>
      <div><canvas></canvas><span></span></div>
    </div>`;
  const field = box.querySelector<HTMLElement>(".noise-field")!;
  const split = field.querySelector<HTMLElement>(".split")!;
  const marker = field.querySelector<HTMLButtonElement>(".noise-marker")!;
  const layers = [...field.querySelectorAll("canvas")];
  const patches = [...box.querySelectorAll<HTMLCanvasElement>(".noise-crops canvas")];
  const labels = box.querySelectorAll(".noise-crops span");
  const reference = document.createElement("canvas").getContext("2d", { willReadFrequently: true })!;
  let fraction = .5;
  let point: Point = { x: 0, y: 0 };
  let boosted = false;
  let live = false;
  let patch: ReturnType<typeof quietPatch> = null;
  let change: number | null = null;
  let automatic = false;
  let size: Size = {width: 0, height: 0};

  function move(value: number) {
    fraction = position(split, value);
    field.style.setProperty("--fraction", fraction * 100 + "%");
  }
  bindDivider(split, () => fraction, move);
  dragDivider(field, split, move);
  move(fraction);

  function locate(center: Point) {
    const { x, y, width, height } = region(size, center, live ? sampleSize : undefined);
    point = { x: x + width / 2, y: y + height / 2 };
    Object.assign(marker.style, {
      left: x / size.width * 100 + "%", top: y / size.height * 100 + "%",
      width: width / size.width * 100 + "%", height: height / size.height * 100 + "%",
    });
    const details = layers.map(canvas => canvas.getContext("2d")!.getImageData(x, y, width, height));
    change = null;
    if (automatic || !live) {
      const [before, after] = details.map(adjacentDifference);
      // En dessous d'un niveau, l'arrondi du rendu 8 bits domine la mesure.
      if (before >= 1 && after > 0) change = Math.round(100 * (after / before - 1));
    }
    if (boosted) {
      // Même référence non traitée, y compris pour la paire 35 % / 75 %.
      const source = reference.canvas.width ? reference.getImageData(x, y, width, height).data : details[0].data;
      if (live) boostDetails(details[0].data, details[1].data, source, automatic ? patch?.gain : 3);
      else boostExample(details[0].data, details[1].data, source);
    }
    patches.forEach((canvas, i) => {
      canvas.width = width;
      canvas.height = height;
      canvas.getContext("2d")!.putImageData(details[i], 0, 0);
    });
  }

  function manual(center: Point) {
    if (automatic) {
      automatic = boosted = false;
      events.dispatchEvent(new Event("manual"));
    }
    locate(center);
  }
  function place(event: PointerEvent) {
    const rect = field.getBoundingClientRect();
    manual({ x: (event.clientX - rect.left) / rect.width * size.width,
      y: (event.clientY - rect.top) / rect.height * size.height });
  }
  let picking = false;
  const select = (on: boolean) => {
    picking = on;
    field.classList.toggle("is-picking", on);
    if (on) marker.focus({ preventScroll: true });
  };
  const events = new EventTarget();
  function finish() {
    select(false);
    events.dispatchEvent(new Event("picked"));
  }
  field.addEventListener("pointerdown", event => {
    if (event.button !== 0 || (!picking && event.target !== marker)) return;
    event.stopImmediatePropagation();
    event.preventDefault();
    marker.setPointerCapture(event.pointerId);
    marker.focus({ preventScroll: true });
    place(event);
  }, true);
  marker.onpointermove = event => {
    if (marker.hasPointerCapture(event.pointerId)) place(event);
  };
  marker.onlostpointercapture = finish;
  marker.onkeydown = event => {
    const step = event.shiftKey ? 10 : 1;
    const offsets: Record<string, number[]> = {
      ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step]
    };
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      finish();
    } else if (Object.hasOwn(offsets, event.key)) {
      event.preventDefault();
      const [x,y] = offsets[event.key];
      manual({x: point.x + x, y: point.y + y});
      if (!picking) finish();
    }
  };

  return {
    events, select,
    get hasPatch() { return !!patch },
    get gain() { return !live ? exampleGain : automatic && patch ? patch.gain : 3 },
    get change() { return change },
    restorePatch() {
      if (!patch) return;
      automatic = boosted = true;
      locate(patch.center);
    },
    boost(value: boolean, at = point) { boosted = value; locate(at) },
    show(images: [Source, Source], captions: [string, string], center: Point | null, enhanced: boolean, original?: Source) {
      reference.canvas.width = original?.width ?? 0;
      reference.canvas.height = original?.height ?? 0;
      if (original) reference.drawImage(original, 0, 0);
      size = { width: images[0].width, height: images[0].height };
      live = center === null;
      layers.forEach((canvas,i) => {
        canvas.width = size.width;
        canvas.height = size.height;
        canvas.getContext("2d", { willReadFrequently: true })!.drawImage(images[i], 0, 0);
        split.querySelectorAll("b")[i].textContent = labels[i].textContent = captions[i];
        canvas.setAttribute("aria-label", captions[i]);
        patches[i].setAttribute("aria-label", captions[i]);
      });
      field.style.aspectRatio = size.width + " / " + size.height;
      field.style.setProperty("--aspect", String(size.width / size.height));
      patch = live ? quietPatch(layers[0].getContext("2d")!.getImageData(0, 0, size.width, size.height)) : null;
      automatic = !!patch;
      boosted = live ? automatic : enhanced;
      locate(center ?? patch?.center ?? { x: size.width / 2, y: size.height / 2 });
    },
    get center() { return point },
  };
}
