import type { HistoryLine } from "../types";
/** L’instantané doit conserver le traitement visé comme dernier traitement d’image. */
export function variantPlan(history: HistoryLine[], restorable: number[], step: number): {index:number; redo:number[]} | null {
  let target=-1;history.forEach((entry,i)=>{if(entry.step===step)target=i;});
  if(target<0) return null;
  // Réactiver repart juste avant « Passer ». Le dernier saut peut être
  // annulé directement, une suite déjà travaillée reste dans la copie.
  if (history[target].action === "skipped") {
    if (!restorable.includes(target)) return null;
    const redo = [...new Set(history.slice(target + 1).filter(e => e.action === "applied").map(e => e.step))];
    return {index: target, redo};
  }
  const next=history.findIndex((entry,i)=>i>target && entry.action==="applied" && entry.step!==1 && entry.step!==10);
  const limit=next<0?history.length:next;
  const index=restorable.filter(index=>index>=target+1 && index<=limit).sort((a,b)=>b-a)[0];
  if(index===undefined)return null;
  const redo=[...new Set(history.slice(index).filter(entry=>entry.action==="applied" && entry.step!==1).map(entry=>entry.step))];
  return {index,redo};
}
