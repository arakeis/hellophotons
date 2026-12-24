import { native, sessionLanguage } from "../i18n/session.ts";
import type { Advice, StepView } from "../types";

export function stepName(step: StepView): string {
  return sessionLanguage === "fr" ? step.name : native.step(step.number, "name", step.name);
}

export function adviceText(advice: Advice & { titleMessage?: unknown; sentenceMessage?: unknown }): Advice {
  if (sessionLanguage === "fr") return advice;
  const { level, title, sentence, titleMessage, sentenceMessage } = advice;
  return {
    level,
    title: titleMessage ? native.message(titleMessage, title).text : title,
    sentence: sentenceMessage ? native.message(sentenceMessage, sentence).text : sentence,
  };
}
