// Each point represents one measured renderer interval. Red marks its worst frame.
function plot(canvas, points) {
  const w = canvas.clientWidth, h = canvas.clientHeight;
  if (!w || !h) return;
  const d = devicePixelRatio;
  canvas.width = w*d; canvas.height = h*d;
  const c = canvas.getContext("2d");
  c.scale(d,d);
  const values = points.map(p=>p.ms);
  const top = Math.max(33, ...values.slice(-5000)) * 1.15;
  const y = n => h - 3 - (h-7) * Math.min(1,n/top);
  c.strokeStyle = "#b3eeff29";
  for(let i=1;i<=3;i++){
    c.beginPath(); c.moveTo(0,h*i/4); c.lineTo(w,h*i/4); c.stroke();
  }
  if(!values.length) return;
  const x = i=>values.length===1 ? w/2 : 3 + (w-6)*i/(values.length-1);
  const line = new Path2D();
  line.moveTo(x(0), y(values[0]));
  for(let i=1;i<values.length;i++){
    const mid=(x(i-1)+x(i))/2;
    line.bezierCurveTo(mid,y(values[i-1]),mid,y(values[i]),x(i),y(values[i]));
  }
  c.lineWidth=2; c.strokeStyle="#77e6ff"; c.stroke(line);
  line.lineTo(x(values.length-1),h);line.lineTo(x(0),h);
  const fill=c.createLinearGradient(0,0,0,h);
  fill.addColorStop(0,"#41dbff65");fill.addColorStop(1,"#41dbff00");
  c.fillStyle=fill;c.fill(line);
  points.forEach((p,i)=>{
    const hitch=p.longest>100;
    if(hitch||i===values.length-1){
      c.fillStyle=hitch?"#ff8069":"#bdffff";
      c.beginPath();c.arc(x(i),y(p.ms),2.8,0,Math.PI*2);c.fill();
    }
  });
}
