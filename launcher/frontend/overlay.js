const byId = id=>document.getElementById(id);
const gb = n=>n>0&&n<52?(n/1024).toFixed(3):(n/1024).toFixed(1);
let last,points=[];
new ResizeObserver(()=>plot(byId("live"),points)).observe(byId("live"));
window.__TAURI__.event.listen("metrics",({payload:m})=>{
  document.documentElement.style.setProperty("--alpha",m.opacity/100);
  const p=m.points.at(-1), ru=m.lang==="ru";
  byId("rate").textContent=p ? p.fps.toFixed(1)+(p.fg?" / "+Math.round(p.fg):"") : "—";
  byId("time").textContent=p ? p.ms.toFixed(1)+(ru?" мс":" ms") : "";
  const budget=p?.budget??m.budget;
  byId("memory").textContent="VRAM  "+(p?.used!=null?gb(p.used):"—")+" / "+(budget?gb(budget):"—")+(ru?" ГБ":" GB");
  byId("spill").textContent=m.spill?"⚠ RAM +"+gb(m.spill)+(ru?" ГБ":" GB"):"";
  byId("load").textContent=[m.gpu!=null?"GPU  "+m.gpu+"%":"",m.temp!=null?m.temp+"°C":""].filter(Boolean).join("  ·  ");
  byId("cpu").textContent=m.cpu!=null?"CPU  "+m.cpu+"%":"";
  document.body.classList.toggle("large",!!m.expanded);
  points=m.points;
  if(m.expanded){
    const unit=ru?" мс":" ms";
    const memoryUnit=ru?" ГБ":" GB";
    byId("baseCaption").textContent=ru?"Реальный FPS":"Base FPS";
    byId("fgCaption").textContent=ru?"Итоговый FPS":"Output FPS";
    byId("msCaption").textContent=ru?"Фреймтайм":"Frame time";
    byId("base").textContent=p?.fps.toFixed(1)??"—";
    byId("final").textContent=(p?.fg??p?.fps)?.toFixed(1)??"—";
    byId("avg").textContent=p?p.ms.toFixed(1)+unit:"—";
    byId("msPeak").textContent=(ru?"Пик интервала  ":"Interval peak  ")+(p?p.longest.toFixed(1)+unit:"—");
    byId("msPeak").style.color=p?.longest>100?"#ff997e":"";
    byId("memPeak").textContent=(ru?"Пик VRAM  ":"Peak VRAM  ")+(m.peak?gb(m.peak)+memoryUnit:"—");
    byId("gpuValue").textContent=(m.gpu==null?"—":m.gpu+"%")+(m.temp==null?"":" · "+m.temp+"°C");
    byId("cpuValue").textContent=m.cpu==null?"—":m.cpu+"%";
    byId("gpuBar").style.width=(m.gpu??0)+"%";
    byId("cpuBar").style.width=(m.cpu??0)+"%";
    byId("memBar").style.width=(budget&&p?.used?Math.min(100,p.used*100/budget):0)+"%";
  }
  const signature=JSON.stringify([m.expanded,m.points]);
  if(last!==signature){plot(byId("live"),m.points);last=signature}
});
