import { invoke } from "./i18n/ipc.ts";
import { errorText } from "./i18n/session.ts";

/** Contrôle explicite dans la vraie WebView, réservé au banc HP_UI_SECURITY. */
export async function securityContract(hostileProject?: string): Promise<string> {
  const violations: {directive:string; blocked:string}[] = [];
  const record = (event: SecurityPolicyViolationEvent) => violations.push({directive:event.effectiveDirective,blocked:event.blockedURI});
  document.addEventListener("securitypolicyviolation",record);
  const host = document.createElement("div");
  host.hidden = true;
  document.body.append(host);
  const marker = "hpSecurityInjection";
  delete document.documentElement.dataset[marker];
  try {
    // Marqueur local uniquement : ni commande native ni donnée utilisateur.
    host.innerHTML = `<img src="data:image/png;base64,AAAA" onerror="document.documentElement.dataset.hpSecurityInjection='event'">`;
    const script = document.createElement("script");
    script.textContent = "document.documentElement.dataset.hpSecurityInjection='script'";
    host.append(script);
    await fetch("https://example.invalid/hellophotons-csp-check").catch(() => undefined);
    await new Promise(resolve => setTimeout(resolve,300));
    if (document.documentElement.dataset[marker]) throw Error("La CSP a laissé exécuter du script en ligne.");
    if (!violations.some(v => v.directive.startsWith("script-src") && v.blocked === "inline")) throw Error("Blocage des scripts en ligne non observé.");
    if (!violations.some(v => v.directive === "connect-src")) throw Error("Blocage des connexions distantes non observé.");
    let rejectedProject: string | null = null;
    if (hostileProject) {
      try { await invoke("open_project",{path:hostileProject}); }
      catch(error) { rejectedProject = errorText(error); }
      if (!rejectedProject) throw Error("Le projet hostile n’a pas été refusé.");
    }
    return JSON.stringify({passed:true,violations,rejectedProject},null,2);
  } finally {
    host.remove();
    delete document.documentElement.dataset[marker];
    document.removeEventListener("securitypolicyviolation",record);
  }
}
