import { invoke as tauriInvoke, type InvokeArgs, type InvokeOptions } from "@tauri-apps/api/core";
import { nativeInvokeOptions } from "./native.ts";
import { sessionLanguage } from "./session.ts";

const localisedCommands = new Set([
  "stack_cache", "recorded_step_settings", "resume_history_step",
  "open_image", "save_image", "export_image", "save_project", "open_project", "restore_history",
  "list_recoveries", "save_recovery", "open_recovery", "finish_recovery",
  "available_name", "sky_plan", "solve_sky", "calibrate_gaia", "import_color_profile", "check_color_profile",
  "prepare_finish_preview", "confirm_identification", "draft_source_key", "default_params",
  "preview_step", "prepare_boost", "prepare_noise", "render_noise", "assess_noise",
  "external_tools", "external_diagnostic", "graxpert_status", "separate_stars", "star_preview_ready", "graxpert_gradient",
  "external_optics_step", "preview_noise", "noise_preview_ready", "correct_optics", "optics_preview_ready",
  "prepare_sharp", "gradient_view", "color_view", "alternative_preview", "show_source", "run_step",
  "skip_step", "restart_stretch", "recipe_json", "render_view", "dust_search", "dust_edit", "dust_share",
]);

/** La demande ne change que le format des rejets des commandes compatibles. */
export function invoke<T>(command: string, args?: InvokeArgs, explicit?: InvokeOptions): Promise<T> {
  const options = explicit ?? (sessionLanguage === "en" && localisedCommands.has(command) ? nativeInvokeOptions : undefined);
  return tauriInvoke<T>(command, args, options).catch(error => {
    // Un rejet peut être traité localement sans atteindre unhandledrejection.
    // Ne jamais transmettre les paramètres ou le texte de l'erreur.
    if (command !== "diagnostic_event") {
      void tauriInvoke("diagnostic_event", { issue: { kind: "refused", command } }).catch(() => {});
    }
    throw error;
  });
}
