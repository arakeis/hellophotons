/** Les trous correspondent à des rejets techniques et ne valent jamais une note nulle. */
export class Sharpness {
  readonly scores: (number|null)[] = [];
  low = Infinity;
  high = -Infinity;
  best = -1;
  readonly total:number;
  constructor(total:number) {this.total=total}

  append(from:number, values:readonly (number|null)[]) {
    if(from!==this.scores.length || from+values.length>this.total)return false;
    for(const value of values) {
      if(value!==null && Number.isFinite(value)) {
        if(value>this.high) {this.high=value;this.best=this.scores.length}
        this.low=Math.min(this.low,value);
        this.scores.push(value);
      } else this.scores.push(null);
    }
    return true;
  }
  x(index:number) { return this.total>1 ? 100*index/(this.total-1) : 50 }
  y(score:number) {
    return this.high===this.low ? 50 : 93-75*(score-this.low)/(this.high-this.low);
  }
  // Deux extrema par colonne suffisent, même sur une capture de 200 000 images.
  path(columns=900) {
    const step=Math.max(1,Math.ceil(this.total/columns));
    let path="",pen=false;
    const point=(i:number)=>{
      const x=this.x(i).toFixed(3),y=this.y(this.scores[i]!).toFixed(2);
      path+=(pen?"L":"M")+x+" "+y;
      if(!pen)path+="h0";
      pen=true;
    };
    for(let i=0;i<this.scores.length;i+=step) {
      let min=-1,max=-1;
      for(let j=i;j<Math.min(this.scores.length,i+step);j++) {
        const score=this.scores[j];
        if(score===null)continue;
        if(min<0||score<this.scores[min]!)min=j;
        if(max<0||score>this.scores[max]!)max=j;
      }
      if(min<0){pen=false;continue}
      point(Math.min(min,max));
      if(min!==max)point(Math.max(min,max));
    }
    return path;
  }
}
