export interface SeriesGroup {
  object:string; setup:string; filter:string; camera:string;
  width:number; height:number; channels:number;
}
export interface SeriesRow {
  id:number; name:string; sourceSha256:string; group:SeriesGroup;
  dates:null | {first:string;mean:string;last:string;offsetTicks:string};
  count:number; percent:number; half:number; radius:number;
}
export interface SeriesReport {
  path:string;
  series:{rows:SeriesRow[]; errors:[number,string][]; cancelled:boolean};
}

// Les dates UTC natives sont normalisées sur sept décimales. On soustrait
// les ticks entiers avant de passer aux coordonnées de la chronologie.
export function ticks(utc:string) {
  return BigInt(Date.parse(utc.slice(0,23)+"Z"))*10000n+BigInt(utc.slice(23,27));
}

export function timeline(rows:SeriesRow[]) {
  const dated=rows.flatMap(row=>row.dates?[row.dates]:[]);
  if(!dated.length)return null;
  const first=dated.reduce((v,d)=>v<d.first?v:d.first,dated[0].first);
  const last=dated.reduce((v,d)=>v>d.last?v:d.last,dated[0].last);
  const start=ticks(first), span=ticks(last)-start;
  const pct=(s:string)=>span?100*Number(ticks(s)-start)/Number(span):50;
  return {first,last,seconds:Number(span)/1e7, bars:rows.map(({dates:d})=>d&&({
    start:pct(d.first), end:pct(d.last), point:pct(d.mean)
  }))};
}

export function groupRows(rows:SeriesRow[]) {
  const groups=new Map<string,SeriesRow[]>();
  for(const row of rows){
    const g=row.group;
    const key=JSON.stringify([g.object,g.setup,g.filter,g.camera,g.channels,g.width,g.height]);
    if(!groups.has(key))groups.set(key,[]);
    groups.get(key)!.push(row);
  }
  return [...groups.values()].map(group=>group.sort((a,b)=>
    (a.dates?.mean??"~")<(b.dates?.mean??"~")?-1:(a.dates?.mean??"~")>(b.dates?.mean??"~")?1:0));
}

export function conflict(rows:SeriesRow[]) {
  const seen=new Set<string>();
  let last="";
  for(const row of rows){
    if(!row.dates)return "missingSeriesTime";
    if(seen.has(row.sourceSha256))return "duplicateCapture";
    if(last>=row.dates.first)return "overlappingCaptures";
    const scale=row.radius/rows[0].radius;
    if(scale<0.9||scale>1.1)return "invalidSeriesGeometry";
    last=row.dates.last;
    seen.add(row.sourceSha256);
  }
  return null;
}
