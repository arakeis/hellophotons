export interface Offset { dx: number; dy: number }
export interface Alignment { red: Offset; blue: Offset }
export interface Recipe {
  version: "1";
  alignment: Alignment;
  gains: [number, number, number];
  details: [number, number, number, number];
  denoise: number;
  contrast: number;
  saturation: number;
}

export function neutral(): Recipe {
  return {version:"1", alignment:{red:{dx:0,dy:0},blue:{dx:0,dy:0}}, gains:[1,1,1],
    details:[0,0,0,0], denoise:0, contrast:0, saturation:1};
}

/** Même géométrie et mêmes couleurs dans les deux vues. */
export function preset(recipe:Recipe, level:number):Recipe {
  const scale = [0,0.55,1,1.65][level];
  const value = (n:number) => Number((scale*n).toFixed(4));
  return {...recipe, details:[value(1.2),value(2.4),value(1.35),value(0.32)],
    denoise:level ? 0.65 : 0, contrast:value(0.12)};
}

export function strength(recipe:Recipe) {
  return [0,1,2,3].findIndex(level=>{
    const ref=preset(recipe,level);
    return ref.details.every((value,i)=>Math.fround(value)===Math.fround(recipe.details[i])) &&
      Math.fround(ref.denoise)===Math.fround(recipe.denoise) && Math.fround(ref.contrast)===Math.fround(recipe.contrast);
  });
}

export function shifted(a:Alignment) {
  return [a.red,a.blue].some(v=>v.dx!==0 || v.dy!==0);
}

export function tinted(r:Recipe) {
  return r.gains.some(g=>g!==1) || r.saturation!==1;
}

// Les profils de netteté ne déplacent pas les couches d'une autre prise.
export function profile(recipe:Recipe) {
  return {version:recipe.version,details:recipe.details,denoise:recipe.denoise,contrast:recipe.contrast};
}

export function applyProfile(recipe:Recipe, data:unknown):Recipe {
  const p=data as Partial<Recipe>;
  const within=(v:unknown,min:number,max:number):v is number=>typeof v==="number"&&v>=min&&v<=max;
  if(p?.version!=="1" || !Array.isArray(p.details) || p.details.length!==4 ||
    !p.details.every(v=>within(v,0,8)) || !within(p.denoise,0,1) || !within(p.contrast,-0.5,1)) throw Error("profile");
  return {...recipe,details:[...p.details],denoise:p.denoise,contrast:p.contrast};
}
