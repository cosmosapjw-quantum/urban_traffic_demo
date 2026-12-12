"""Detailed map presentation of two hash-bound native observations."""
from .spatial import _encoded, _validate_spatial
from .zones import city_zones

def render_detailed_html(left, right, city, left_classes, right_classes, zone_receipt=None):
    for receipt in (left, right):
        _validate_spatial(receipt.payload)
        if receipt.payload["city_identity"] != city["identity"] or receipt.payload["replica_scale"] != 1:
            raise ValueError("city identity differs")
    arms = [left.payload, right.payload]
    times = [f["time_s"] for f in arms[0]["frames"]]
    if times != [f["time_s"] for f in arms[1]["frames"]]:
        raise ValueError("observation times differ")
    if not all(a["review"]["enroute"] for a in arms):
        raise ValueError("this presentation requires the matched adaptive pair")
    for arm, stock in zip(arms, (left_classes, right_classes), strict=True):
        if stock.get("schema") != "metroflow_native_vehicle_class_review_v1" or stock.get("status") != "VERIFIED_MATCHED_REPLAY":
            raise ValueError("verified native class receipt required")
        if stock["manifest_sha256"] != arm["manifest_sha256"] or stock["city_identity"] != arm["city_identity"] or stock["original_stream_sha256"] != arm["stream_sha256"]:
            raise ValueError("native class receipt refers to a different original run")
        if stock["fields"] != ["car_on_road","freight_on_road","bus_on_road","car_pending_entry","freight_pending_entry","bus_pending_entry"]:
            raise ValueError("unexpected native class receipt fields")
        if stock["density_fields"] != ["car_vehicles_per_km","freight_vehicles_per_km","bus_vehicles_per_km"]:
            raise ValueError("unexpected native density receipt fields")
        if stock["link_ids"] != [x["id"] for x in arm["links"]]:
            raise ValueError("class counts use a different directed-link registry")
        if [f["time_s"] for f in stock["frames"]] != times:
            raise ValueError("class stock time mismatch")
        if any(a.get("state_sha256") and a["state_sha256"] != b.get("state_sha256") for a,b in zip(arm["frames"],stock["frames"],strict=True)):
            raise ValueError("observed native state hash differs")
        if stock["state_sha256"] != arm["frames"][-1]["state_sha256"]:
            raise ValueError("class stock final state differs")
    # Static geometry alone is taken from the authoritative city input; zones are its main-road
    # cells, named by the fabric receipt of the same city where one is given.
    summary = city_zones(city, zone_receipt, view="summary")
    residents = summary["residents"]
    prefix = f"{residents:,} residents · " if residents is not None else ""
    style = str(city.get("roadmap", {}).get("style", "synthetic")).replace("fabric:", "calibrated fabric, ").replace("-", " ")
    kind = city.get("landscape", {}).get("kind")
    header = f"{prefix}{style} city" + (f" on {kind} terrain" if kind else "") + " · finite-memory adaptive routing"
    zones = arms[0].get("city_zones") if isinstance(arms[0].get("city_zones"), list) and zone_receipt is None else summary["zones"]
    data = {"arms": arms, "city": city, "class_stock": [left_classes, right_classes],
            "projection_sha256": [left.sha256, right.sha256], "zones": zones, "header": header}
    return _PAGE.replace("__DATA__", _encoded(data))

_PAGE = r"""<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>MetroFlow · Urban traffic observatory</title>
<style>
:root{font-family:system-ui,'Inter',sans-serif;color:#172b35;background:#edf1f0;color-scheme:light;--muted:#52666c;--line:#d4dfdc;--white:#fff;--ink:#17313a;--accent:#055b67}
*{box-sizing:border-box}body{margin:0;padding:16px}main{max-width:1920px;margin:auto;min-width:0}
h1,h2,p{margin:0}h1{font-size:clamp(24px,2.2vw,34px);font-weight:740;letter-spacing:-.035em}h2{font-size:18px;font-weight:700}
header{display:flex;align-items:center;justify-content:space-between;gap:14px;flex-wrap:wrap;padding:2px 0 10px}header p{color:var(--muted);font-size:14px;margin-top:4px}
.clock{text-align:right;font-variant-numeric:tabular-nums}.clock strong{display:block;font-size:30px;letter-spacing:-.025em;line-height:1.12}.clock span{color:var(--muted);font-size:13px}
.controls{display:flex;align-items:center;flex-wrap:wrap;gap:9px;background:var(--white);border:1px solid var(--line);border-radius:10px;padding:9px 12px;margin-bottom:9px}
button,select,input{font:inherit;min-width:0;max-width:100%}button,select{border:1px solid #9aafae;background:white;color:var(--ink);padding:6px 9px;border-radius:6px}button{cursor:pointer}button:disabled{opacity:.45;cursor:default}button:focus-visible,select:focus-visible,input:focus-visible{outline:3px solid #087b9a;outline-offset:2px}
#play{color:white;background:var(--accent);border-color:var(--accent);min-width:72px}#timeline{flex:1;min-width:100px;accent-color:var(--accent)}label{color:var(--muted);font-size:13px;font-weight:600}
.notes{display:flex;flex-wrap:wrap;gap:6px 18px;font-size:13px;color:var(--muted);margin:4px 1px 10px}
.panes{display:grid;grid-template-columns:minmax(0,1fr) minmax(0,1fr);gap:12px}
.panel{background:white;border:1px solid var(--line);border-radius:11px;padding:12px;min-width:0}
.panel-head{display:flex;align-items:baseline;justify-content:space-between;gap:8px;flex-wrap:wrap;margin-bottom:9px}.panel-head span{font-size:12px;color:var(--muted)}
.metrics{display:grid;grid-template-columns:repeat(5,minmax(0,1fr));gap:6px;margin-bottom:8px}
.metric{border-radius:7px;background:#f0f5f4;padding:8px 9px;min-width:0}.metric small{font-size:12px;color:var(--muted);display:block;line-height:1.2}.metric strong{display:block;font-size:clamp(18px,1.5vw,27px);font-weight:700;line-height:1.18;margin-top:3px;font-variant-numeric:tabular-nums;overflow-wrap:anywhere}
.map{display:block;width:100%;height:clamp(320px,35vh,520px);background:#eef3f2;border:1px solid #b8cac7;border-radius:7px;overflow:hidden}
.map g.traffic polyline{fill:none;stroke-linejoin:round;stroke-linecap:round;vector-effect:non-scaling-stroke;pointer-events:stroke;cursor:pointer}
.map .context{fill:none;stroke:#aeb9b7;stroke-linejoin:round;vector-effect:non-scaling-stroke}.map .block{stroke:#b3bcaf;stroke-width:.55;vector-effect:non-scaling-stroke;cursor:pointer}.map .block.chosen{stroke:#203f52;stroke-width:2.4}.map .water{fill:#9dc9db;stroke:#6ba7bf;stroke-width:.8;vector-effect:non-scaling-stroke}.map .reserve{fill:#a5c7ad;stroke:#58936b;vector-effect:non-scaling-stroke}.map .detour{stroke:#2c5fd4;stroke-width:7;stroke-opacity:.65;stroke-dasharray:5 3;fill:none;vector-effect:non-scaling-stroke}.map .selected{stroke:#10243b!important;stroke-width:5!important;stroke-opacity:1!important}.map .marker{pointer-events:none;vector-effect:non-scaling-stroke}
.map .zone-line{fill:none;stroke:#0d4d5c;stroke-width:1.6;stroke-dasharray:6 3;stroke-linecap:round;vector-effect:non-scaling-stroke;pointer-events:none}.map .zone-line.chosen{stroke:#d1495b;stroke-width:3.2;stroke-dasharray:none}
.map .zone-label{fill:#0d3b47;font-weight:700;paint-order:stroke;stroke:#ffffffd0;stroke-width:3px;stroke-linejoin:round;text-anchor:middle;dominant-baseline:central;pointer-events:none;font-variant-numeric:tabular-nums}
.detail{display:grid;grid-template-columns:minmax(0,1.15fr) minmax(0,1fr) minmax(0,1fr);gap:10px;margin-top:9px}
.detail-box{min-width:0;padding:7px 9px;border-top:1px solid var(--line);font-size:13px;color:var(--muted);line-height:1.45}
.detail-box strong{color:var(--ink);font-size:14px;display:block;margin-bottom:3px;overflow-wrap:anywhere}
.detail-box .num{color:var(--ink);font-variant-numeric:tabular-nums}.detail-box p{overflow-wrap:anywhere}
.legend{display:flex;gap:8px 14px;flex-wrap:wrap;align-items:center;font-size:12px;padding:8px 0 0;color:var(--muted)}
.legend .item{display:inline-flex;align-items:center;gap:5px;white-space:nowrap}.chip{width:14px;height:10px;border:1px solid #879c98;border-radius:2px;display:inline-block;flex:none}
.footer{display:grid;grid-template-columns:minmax(0,1fr) minmax(0,1fr);gap:12px;margin-top:9px}
.summary{padding:9px 12px;background:#fff;border:1px solid var(--line);border-radius:8px;font-size:13px;line-height:1.45;color:var(--muted)}.summary strong{color:var(--ink);font-size:14px;font-variant-numeric:tabular-nums}
.source-note{font-size:12px;color:var(--muted);margin-top:7px;line-height:1.6;overflow-wrap:anywhere}
@media(max-width:1000px){.panes,.footer{grid-template-columns:1fr}.map{height:clamp(350px,60vw,520px)}.clock{text-align:left} .metric strong{font-size:22px}}
@media(max-width:520px){body{padding:10px}.controls{align-items:center}.metrics{grid-template-columns:repeat(2,minmax(0,1fr))}.detail{grid-template-columns:1fr}.map{height:300px}#timeline{flex-basis:100%}.panel{padding:9px}.notes{font-size:12px}.metric strong{font-size:20px}}
</style></head><body><main>
<header><div><h1>MetroFlow | Urban traffic observatory</h1><p id="subtitle"></p></div><div class="clock"><strong id="clock"></strong><span id="position"></span></div></header>
<div class="controls" aria-label="Replay controls">
<button id="previous">Previous</button><button id="play">Play</button><button id="next">Next</button><label for="timeline">Recorded state</label><input id="timeline" type="range" min="0" step="1" value="0">
<label for="speed">Replay</label><select id="speed"><option value="600">600×</option><option value="1200" selected>1200×</option><option value="2400">2400×</option></select>
<label for="metric">Traffic layer</label><select id="metric"><option value="all">All vehicles</option><option value="0">Passenger cars</option><option value="1">Freight vehicles</option><option value="2">Buses</option></select>
<label for="direction">Direction</label><select id="direction"><option value="both">Both</option><option value="0">Forward</option><option value="1">Reverse</option></select>
<label for="zone-layer">Zones</label><select id="zone-layer"><option value="outline" selected>Outline</option><option value="fill">Colour</option><option value="off">Off</option></select>
<select id="zone-select" aria-label="Zone" style="max-width:96px"></select>
<label for="link-select">Road</label><select id="link-select" style="max-width:150px"></select><label for="block-select">Block</label><select id="block-select" style="max-width:96px"></select><button id="zoom">Zoom to road</button><button id="zoom-zone">Zoom to zone</button><button id="reset">Full city</button>
</div>
<div class="notes"><span>Solver interval 5 s · observations 00:30–24:00 every 30 min · sample-and-hold</span><span>No interpolated trajectories · both road directions use cartographic offsets</span><span>Recorded vehicle counts · model district geometry · no observed speed</span></div>
<div class="panes" id="panes"></div>
<div class="legend" id="legend"><strong>Traffic density / directed link (vehicles/km)</strong>
<span class="item"><i class="chip" style="background:#aab8b6"></i>0</span><span class="item"><i class="chip" style="background:#23877f"></i>&gt;0–10</span><span class="item"><i class="chip" style="background:#dca341"></i>&gt;10–40</span><span class="item"><i class="chip" style="background:#df8447"></i>&gt;40–100</span><span class="item"><i class="chip" style="background:#bf4355"></i>&gt;100–200</span><span class="item"><i class="chip" style="background:#731f47"></i>&gt;200</span>
<span class="item"><span style="color:#6e329d">■</span> Freight present</span><span class="item"><span style="color:#1764c3">●</span> Bus road service leg present</span><span class="item">Dashed blue: added connector (schematic)</span><span class="item">Dark line: selected road</span></div>
<div class="legend" id="landlegend"><strong>Model land use</strong></div>
<div class="footer" id="footer"></div>
<p class="source-note">Road and block details are selectable. Bus legs count service movements. Symbols indicate link occupancy by class, with no vehicle positions. Person journeys and vehicle trips use different denominators.</p>
<script id="native-data" type="application/json">__DATA__</script>
<script>
"use strict";
const data=JSON.parse(document.getElementById("native-data").textContent);
const by=id=>document.getElementById(id),ns="http://www.w3.org/2000/svg";
const fmt=n=>Number(n).toLocaleString("en-US",{maximumFractionDigits:1}), clock=s=>[Math.floor(s/3600),Math.floor(s%3600/60),s%60].map(v=>String(v).padStart(2,"0")).join(":");
const el=(name,attrs={})=>{const e=document.createElementNS(ns,name);for(const [k,v] of Object.entries(attrs))e.setAttribute(k,v);return e;};
const useColors={residential:"#dbe7c5",mixed:"#f0dfac",commercial:"#eed2c4",industrial:"#cfc4df",open_space:"#bed7bc",buffer:"#d8e2dd"};
const useLabels={residential:"Residential",mixed:"Mixed use",commercial:"Commercial",industrial:"Industrial",open_space:"Open space",buffer:"Buffer"};
const nodeXY=new Map(data.city.roadmap.nodes.map(n=>[n.id,[n.xyz[0],-n.xyz[1]]]));
const zones=data.zones,zonePalette=["#1b9e77","#d95f02","#7570b3","#e7298a","#66a61e","#e6ab02","#a6761d","#1f78b4","#b15928","#6a3d9a"];
const zoneOfBlock=new Map();zones.forEach((z,k)=>{z.color=zonePalette[k%zonePalette.length];for(const id of z.blocks)zoneOfBlock.set(id,z);});
let selectedZone=null;
const xy=p=>[p[0],-p[1]], points=ps=>ps.map(p=>p.join(",")).join(" ");
const shapes=[...data.city.landscape.water,...data.city.landscape.protected].flatMap(p=>p.points.map(xy));
const extent=[...nodeXY.values(),...shapes];
const xs=extent.map(p=>p[0]),ys=extent.map(p=>p[1]);
const minX=Math.min(...xs)-130,minY=Math.min(...ys)-130,maxX=Math.max(...xs)+130,maxY=Math.max(...ys)+130;
const fullBox=[minX,minY,maxX-minX,maxY-minY];
const colors=["#aab8b6","#23877f","#dca341","#df8447","#bf4355","#731f47"];
const times=data.arms[0].frames.map(f=>f.time_s);let current=0,timer=null,zoomed=false;
let selectedLink=null,selectedBlock=null;
function decoded(arm,index){
 let rows=[];for(let k=0;k<=index;k++){const f=arm.frames[k];if(f.encoding==="dense")rows=f.rows.slice();else for(const [i,r] of f.rows)rows[i]=r;}
 return rows;
}
function offset(ps,sgn){
 const a=ps[0],b=ps[ps.length-1],dx=b[0]-a[0],dy=b[1]-a[1],norm=Math.hypot(dx,dy)||1;
 return ps.map(([x,y])=>[x-sgn*dy/norm*22,y+sgn*dx/norm*22]);
}
function buildMap(arm,side){
 const wrap=document.createElement("section");wrap.className="panel";wrap.dataset.side=side;
 wrap.innerHTML='<div class="panel-head"><h2></h2><span></span></div><div class="metrics"></div><svg class="map" role="img" aria-label="City map with actual land use and recorded traffic counts"></svg><div class="detail"><div class="detail-box link-detail"></div><div class="detail-box block-detail"></div><div class="detail-box zone-detail"></div></div>';
 wrap.querySelector("h2").textContent=side===0?"Base road network":"Network with one added detour";
 wrap.querySelector(".panel-head span").textContent=fmt(arm.link_count)+" directed links · same external demand";
 const metricNames=["Vehicles on road","Waiting to enter","Passenger cars","Freight vehicles","Bus road legs"];
 const metrics=wrap.querySelector(".metrics");
 for(const name of metricNames){const div=document.createElement("div");div.className="metric";const t=document.createElement("small"),v=document.createElement("strong");t.textContent=name;div.append(t,v);metrics.append(div);}
 const map=wrap.querySelector("svg");map.setAttribute("viewBox",fullBox.join(" "));
 const water=el("g"),land=el("g"),zoneG=el("g"),roads=el("g"),traffic=el("g",{class:"traffic"}),markers=el("g"),overlay=el("g"),zoneNames=el("g");
 map.append(water,land,zoneG,roads,overlay,traffic,markers,zoneNames);
 for(const w of data.city.landscape.water)water.append(el("polygon",{class:"water",points:points(w.points.map(xy))}));
 for(const w of data.city.landscape.protected)water.append(el("polygon",{class:"reserve",points:points(w.points.map(xy))}));
 const blocks=new Map();
 for(const b of data.city.blocks){
  const p=el("polygon",{class:"block",points:points(b.boundary.map(id=>nodeXY.get(id))),fill:useColors[b.use],"data-block":b.id});
  p.addEventListener("click",()=>{selectedBlock=b;by("block-select").value=b.id;selectedZone=zoneOfBlock.get(b.id)??null;by("zone-select").value=selectedZone?.id??"";updateDetails();});land.append(p);blocks.set(b.id,p);
 }
 const zoneLines=new Map(),labelSize=fullBox[2]/70;
 for(const z of zones){
  const d=z.outline.map(([a,b])=>{const p=nodeXY.get(a),q=nodeXY.get(b);return "M"+p[0].toFixed(1)+","+p[1].toFixed(1)+"L"+q[0].toFixed(1)+","+q[1].toFixed(1);}).join("");
  const line=el("path",{class:"zone-line",d,"data-zone":z.id});zoneG.append(line);zoneLines.set(z.id,line);
  const t=el("text",{class:"zone-label",x:z.label_xy[0].toFixed(1),y:(-z.label_xy[1]).toFixed(1),"font-size":labelSize.toFixed(1)});t.textContent=z.id;zoneNames.append(t);
 }
 const sectionPoints=arm.sections.map(s=>s.points_xy.split(" ").map(pair=>pair.split(",").map(Number)));
 for(let i=0;i<arm.sections.length;i++){const s=arm.sections[i];roads.append(el("polyline",{class:"context",points:points(sectionPoints[i]),"stroke-width":s.hierarchy==="arterial"?2.8:s.hierarchy==="collector"?1.9:1.0}));}
 const paths=[],symbols=[];
 for(let i=0;i<arm.links.length;i++){
  const l=arm.links[i],ps=sectionPoints[l.section],q=offset(ps,l.direction===0?1:-1);
  const p=el("polyline",{"data-link":l.id,points:points(q),"stroke-width":1.4});
  p.addEventListener("click",()=>{selectedLink=l.id;by("link-select").value=l.id;updateDetails();});traffic.append(p);paths.push(p);
  const a=q[0],b=q[q.length-1],cx=(a[0]+b[0])/2,cy=(a[1]+b[1])/2;
  const square=el("rect",{class:"marker",x:cx-22,y:cy-22,width:44,height:44,fill:"#6e329d",stroke:"white","stroke-width":0.7});
  const circle=el("circle",{class:"marker",cx:cx+24,cy:cy+24,r:23,fill:"#1764c3",stroke:"white","stroke-width":0.7});
  markers.append(square,circle);symbols.push([square,circle]);
  if(arm.review.overlay_link_ids.includes(l.id))overlay.append(el("polyline",{class:"detour",points:points(ps)}));
 }
 by("panes").append(wrap);
 const foot=document.createElement("div");foot.className="summary";
 const s=arm.review.summary;
 const title=document.createElement("strong");title.textContent="24 h outcome · "+(side===0?"Base network":"Added detour");
 const p=document.createElement("p");p.textContent=fmt(s.person_completed_total)+" / "+fmt(s.person_requested_total)+" person journeys completed · completed outward mean "+fmt(s.outward_mean_s)+" s · p95 "+fmt(s.outward_p95_s)+" s";
 foot.append(title,p);by("footer").append(foot);
 return {arm,wrap,map,paths,symbols,blocks,zoneLines,zoneG,zoneNames,sectionPoints,stock:data.class_stock[side],rows:null,classRows:null,metrics:[...metrics.querySelectorAll("strong")]};
}
const views=data.arms.map(buildMap);
const linkOptions=[...new Set(data.arms.flatMap(a=>a.links.map(l=>l.id)))];
for(const id of linkOptions){const option=document.createElement("option");option.value=id;option.textContent=id;by("link-select").append(option);}
for(const b of data.city.blocks){const option=document.createElement("option");option.value=b.id;option.textContent=b.id;by("block-select").append(option);}
for(const z of zones){const option=document.createElement("option");option.value=z.id;option.textContent=z.id+" · "+(useLabels[z.use]??z.use);by("zone-select").append(option);}
by("subtitle").textContent=data.header;
function applyZoneLayer(){
 const mode=by("zone-layer").value;
 for(const v of views){
  v.zoneG.style.display=mode==="off"?"none":"";v.zoneNames.style.display=mode==="off"?"none":"";
  for(const b of data.city.blocks){const p=v.blocks.get(b.id),z=zoneOfBlock.get(b.id);p.setAttribute("fill",mode==="fill"&&z?z.color:useColors[b.use]);p.setAttribute("fill-opacity",mode==="fill"&&z?"0.5":"1");}
 }
}
by("zone-layer").addEventListener("change",applyZoneLayer);
by("zone-select").addEventListener("change",()=>{selectedZone=zones.find(z=>z.id===by("zone-select").value)??null;updateDetails();});
selectedLink=data.arms[0].links[data.arms[0].windows[0]?.[0]??0].id;
selectedBlock=data.city.blocks.reduce((best,b)=>b.residents>best.residents?b:best,data.city.blocks[0]);
selectedZone=zoneOfBlock.get(selectedBlock.id)??null;
by("link-select").value=selectedLink;by("block-select").value=selectedBlock.id;by("zone-select").value=selectedZone?.id??"";
by("link-select").addEventListener("change",()=>{selectedLink=by("link-select").value;updateDetails();});
by("block-select").addEventListener("change",()=>{selectedBlock=data.city.blocks.find(b=>b.id===by("block-select").value);selectedZone=zoneOfBlock.get(selectedBlock.id)??null;by("zone-select").value=selectedZone?.id??"";updateDetails();});
const landlegend=by("landlegend");
for(const [u,c] of Object.entries(useColors)){const t=document.createElement("span");t.className="item";const i=document.createElement("i");i.className="chip";i.style.background=c;t.append(i,document.createTextNode(useLabels[u]));landlegend.append(t);}
for(const [name,c] of [["River","#9dc9db"],["Protected land","#a5c7ad"]]){const t=document.createElement("span");t.className="item";const i=document.createElement("i");i.className="chip";i.style.background=c;t.append(i,document.createTextNode(name));landlegend.append(t);}
{const z=document.createElement("span");z.className="item";z.id="zonecount";z.innerHTML='<svg width="26" height="10" aria-hidden="true"><line x1="1" y1="5" x2="25" y2="5" stroke="#0d4d5c" stroke-width="1.6" stroke-dasharray="6 3"/></svg>';z.append(document.createTextNode(""));landlegend.append(z);}
by("zonecount").lastChild.textContent="Zone: blocks joined across local streets ("+fmt(zones.length)+")"+(zones.some(z=>z.district)?", named by the generator's districts":"");
function detailText(box,title,lines){
 const head=document.createElement("strong");head.textContent=title;box.replaceChildren(head);
 for(const line of lines){const p=document.createElement("p");p.textContent=line;box.append(p);}
}
function updateDetails(){
 for(const v of views){
  const {arm,wrap,paths,rows,classRows,blocks,zoneLines}=v;
  if(!rows)continue;
  for(let i=0;i<paths.length;i++)paths[i].classList.toggle("selected",arm.links[i].id===selectedLink);
  for(const [id,p] of blocks)p.classList.toggle("chosen",selectedBlock?.id===id);
  for(const [id,line] of zoneLines)line.classList.toggle("chosen",selectedZone?.id===id);
  const z=selectedZone;
  if(z){const lines=[fmt(z.area_m2/10000)+" ha · "+fmt(z.blocks.length)+" blocks · "+fmt(z.residents)+" residents · "+fmt(z.jobs)+" jobs"];
   lines.push("Land use by area: "+z.mix.map(([u,x])=>(useLabels[u]??u).toLowerCase()+" "+Math.round(100*x)+"%").join(" · "));
   if(z.district){lines.push("Generator district: "+z.district.class+" · "+z.district.band+" band of the town");if(z.district.donor_town)lines.push("Block statistics drawn from the mapped town "+z.district.donor_town+" (aggregates)");}
   detailText(wrap.querySelector(".zone-detail"),"Zone "+z.id+" · mostly "+(useLabels[z.use]??z.use).toLowerCase(),lines);}
  else detailText(wrap.querySelector(".zone-detail"),"City zones",[fmt(zones.length)+" zones · select a block or a zone."]);
  const idx=arm.links.findIndex(l=>l.id===selectedLink);
  const l=arm.links[idx],r=rows[idx],c=classRows[idx],m=arm.frames[current].link_metrics[idx];
  if(l&&r&&c)detailText(wrap.querySelector(".link-detail"),"Selected link · "+l.id,[
   fmt(l.length_m)+" m · "+fmt(r[0])+" on road · "+fmt(r[1])+" pending",
   "On road: cars "+fmt(c[0])+" · freight "+fmt(c[1])+" · bus legs "+fmt(c[2]),
   "Entry queue: cars "+fmt(c[3])+" · freight "+fmt(c[4])+" · bus legs "+fmt(c[5]),
   "Cumulative entries "+fmt(r[2])+" · exits "+fmt(r[3]),
   "Density "+fmt(m[0])+" veh/km · interval in/out "+m[2].toFixed(3)+" / "+m[1].toFixed(3)+" veh/s"]);
  else detailText(wrap.querySelector(".link-detail"),"Selected link",["Choose a colored directed link on either map."]);
  const b=selectedBlock;
  if(b)detailText(wrap.querySelector(".block-detail"),"Block "+b.id+" · "+useLabels[b.use],[fmt(b.area_m2/10000)+" ha · "+fmt(b.residents)+" residents · "+fmt(b.jobs)+" jobs","Housing / job capacity: "+fmt(b.housing_capacity)+" / "+fmt(b.job_capacity)]);
  else detailText(wrap.querySelector(".block-detail"),"City districts",[fmt(data.city.blocks.length)+" mapped land-use blocks · select a block on either map."]);
 }
}
function show(index){
 if(!Number.isInteger(index)||index<0||index>=times.length)throw RangeError("frame");current=index;by("timeline").value=index;
 by("clock").textContent=clock(times[index]);by("position").textContent="Recorded state "+(index+1)+" of "+times.length+" · t = "+fmt(times[index])+" s";
 by("previous").disabled=index===0;by("next").disabled=index===times.length-1;
 for(const v of views){
  const f=v.arm.frames[index],rows=decoded(v.arm,index),stock=v.stock.frames[index],classes=stock.rows;
  v.wrap.querySelector(".panel-head span").textContent=fmt(v.arm.link_count)+" links · "+fmt(f.nonempty_links)+" occupied · max "+fmt(f.max_density_vehicles_per_km)+" veh/km · "+fmt(f.adaptive.enroute_switches)+" reroutes";
  if(classes.length!==rows.length)throw Error("class count length");
  const totals=stock.totals;v.rows=rows;v.classRows=classes;
  for(let i=0;i<rows.length;i++){
   const row=rows[i],c=classes[i],link=v.arm.links[i];
   if(c[0]+c[1]+c[2]!==row[0]||c[3]+c[4]+c[5]!==row[1])throw Error("class and total ledger differ");
   const metric=by("metric").value, count=metric==="all"?row[0]:c[Number(metric)],density=metric==="all"?f.link_metrics[i][0]:stock.density_by_class[i][Number(metric)];
   const color=density===0?0:density<=10?1:density<=40?2:density<=100?3:density<=200?4:5;
   const hidden=by("direction").value!=="both"&&Number(by("direction").value)!==link.direction;
   const path=v.paths[i];path.dataset.count=String(count);path.dataset.bin=String(color);path.style.display=hidden?"none":"";path.setAttribute("stroke",colors[color]);path.setAttribute("stroke-width",color===0?0.7:color===1?1.35:color<=3?2.1:2.9);
   v.symbols[i][0].style.display=!hidden&&c[1]>0&&(metric==="all"||metric==="1")?"":"none";
   v.symbols[i][1].style.display=!hidden&&c[2]>0&&(metric==="all"||metric==="2")?"":"none";
  }
  const values=[f.total_atoms,f.total_pending,totals[0],totals[1],totals[2]];values.forEach((val,i)=>{v.metrics[i].textContent=typeof val==="number"?fmt(val):val;});
 }
 updateDetails();
}
function pause(){if(timer!==null)clearTimeout(timer);timer=null;by("play").textContent="Play";}
function schedule(){if(current+1>=times.length){pause();return;}timer=setTimeout(()=>{show(current+1);schedule();},(times[current+1]-times[current])*1000/Number(by("speed").value));}
function setFrame(i){pause();show(i);return i;}
by("timeline").max=times.length-1;by("timeline").addEventListener("input",()=>setFrame(Number(by("timeline").value)));
by("previous").addEventListener("click",()=>setFrame(current-1));by("next").addEventListener("click",()=>setFrame(current+1));
by("play").addEventListener("click",()=>{if(timer!==null){pause();return;}if(current+1===times.length)show(0);by("play").textContent="Pause";schedule();});
by("speed").addEventListener("change",()=>{if(timer!==null){clearTimeout(timer);schedule();}});
for(const id of ["metric","direction"])by(id).addEventListener("change",()=>show(current));
by("zoom").addEventListener("click",()=>{const v=views.find(v=>v.arm.links.some(l=>l.id===selectedLink));if(!v)return;const l=v.arm.links.find(l=>l.id===selectedLink),ps=v.sectionPoints[l.section],cx=(ps[0][0]+ps[ps.length-1][0])/2,cy=(ps[0][1]+ps[ps.length-1][1])/2;for(const x of views)x.map.setAttribute("viewBox",[cx-800,cy-550,1600,1100].join(" "));zoomed=true;});
by("reset").addEventListener("click",()=>{for(const v of views)v.map.setAttribute("viewBox",fullBox.join(" "));zoomed=false;});
by("zoom-zone").addEventListener("click",()=>{if(!selectedZone)return;const ps=selectedZone.outline.flat().map(id=>nodeXY.get(id)),xs=ps.map(p=>p[0]),ys=ps.map(p=>p[1]);const pad=120,x0=Math.min(...xs)-pad,y0=Math.min(...ys)-pad,w=Math.max(...xs)-x0+pad,h=Math.max(...ys)-y0+pad,side=Math.max(w,h*1.45);for(const v of views)v.map.setAttribute("viewBox",[x0+w/2-side/2,y0+h/2-side/2/1.45,side,side/1.45].join(" "));zoomed=true;});
window.metroflowPresentation=Object.freeze({setFrame,get currentFrame(){return current;},get frameCount(){return times.length;},get currentTime(){return times[current];},snapshot:()=>views.map(v=>({counts:v.metrics.map(e=>e.textContent),links:v.paths.length,visible:v.paths.filter(p=>p.style.display!=="none").length,selectedLink,selectedBlock:selectedBlock?.id??null,selectedZone:selectedZone?.id??null,zones:v.zoneLines.size,zoneLayer:by("zone-layer").value})),get zoomed(){return zoomed;},linkRender:()=>views.map(v=>v.paths.map((p,i)=>[Number(p.dataset.count),Number(p.dataset.bin),p.style.display!=="none",v.symbols[i][0].style.display!=="none",v.symbols[i][1].style.display!=="none",p.getAttribute("stroke")]))});
applyZoneLayer();show(0);document.documentElement.dataset.ready="true";
</script></main></body></html>"""
