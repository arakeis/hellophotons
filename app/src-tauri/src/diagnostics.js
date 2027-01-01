// Initialisé avant le premier module de l'application, même en cas d'échec au chargement.
// Ne jamais envoyer de message, de trace, d'URL ou de valeur issue du projet.
(() => {
  const classes = new Set(["TypeError", "ReferenceError", "SyntaxError", "RangeError", "URIError", "Error"]);
  const classify = error => {
    try {
      const name = error instanceof Error ? error.name : null;
      return classes.has(name) ? name : "Other";
    }
    catch { return "Other"; }
  };
  const send = issue => {
    try {
      // Ne pas créer de nouvel échec non géré si le moteur ne répond plus.
      void window.__TAURI_INTERNALS__.invoke("diagnostic_event", { issue }).catch(() => {});
    } catch { /* L'IPC peut être indisponible pendant le démarrage ou la fermeture. */ }
  };
  window.addEventListener("error", event => send({
    kind: "error", class: classify(event.error), line: event.lineno >>> 0, column: event.colno >>> 0,
  }));
  window.addEventListener("unhandledrejection", event => send({
    kind: "rejection", class: classify(event.reason),
  }));
})();
