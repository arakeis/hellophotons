// Les assertions historiques FR gardent une langue déterministe, indépendamment du Mac.
// Les scénarios EN choisissent explicitement leur langue ou injectent leur préférence.
const language = process.env.HP_TEST_LANGUAGE ?? "fr-FR";
Object.defineProperty(globalThis, "navigator", {
  configurable: true,
  value: { language, languages: [language] },
});
