"""Read-only SVG presentation of Rust-projected native QIM observations."""
import html
import json
from . import NativeReceipt


def _encoded(value) -> str:
    return json.dumps(value, ensure_ascii=True, allow_nan=False, separators=(",", ":")).replace("<", "\\u003c").replace(">", "\\u003e").replace("&", "\\u0026")


def _validate_spatial(spatial):
    if spatial.get("schema") != "metroflow_qim_spatial_v1":
        raise ValueError("HTML spatial replay requires a native spatial projection")
    if not all(isinstance(spatial.get(k), list) for k in ("sections", "links", "frames", "view_box", "unobserved_digest_times_s")) or not spatial["frames"]:
        raise ValueError("invalid spatial presentation structure")
    last_t = None
    observed_times = set()
    for frame in spatial["frames"]:
        t = frame.get("time_s")
        if not isinstance(t, (int, float)) or isinstance(t, bool) or (last_t is not None and t <= last_t):
            raise ValueError("spatial frame times must be strictly increasing")
        last_t = t
        observed_times.add(float(t))
        sha = frame.get("state_sha256")
        if sha is not None and (not isinstance(sha, str) or len(sha) != 64 or any(c not in "0123456789abcdef" for c in sha)):
            raise ValueError("invalid spatial frame state_sha256")
        if "link_metrics" in frame:
            metrics = frame["link_metrics"]
            if not isinstance(metrics, list) or len(metrics) != spatial["link_count"] or any(not isinstance(row, list) or len(row) != 3 for row in metrics):
                raise ValueError("native link metrics must align with directed links")
    for ut in spatial["unobserved_digest_times_s"]:
        if isinstance(ut, (int, float)) and not isinstance(ut, bool) and float(ut) in observed_times:
            raise ValueError("observed frame time cannot also be marked unobserved")
    if "review" in spatial and not isinstance(spatial["review"], dict):
        raise ValueError("invalid native review metadata")


def _city_layer(spatial, city, zone_receipt):
    """Blocks and zones of the authoritative city input, in the projection's frame (x, -y)."""
    if spatial.get("city_identity") is None:
        raise ValueError("the projection names no city identity to bind the city to")
    if spatial["city_identity"] != city.get("identity"):
        raise ValueError("city identity differs")
    from .zones import city_zones
    return city_zones(city, zone_receipt, view="layer")


def render_spatial_html(receipt: NativeReceipt, time_replay: NativeReceipt | None = None, city=None, zone_receipt=None) -> str:
    spatial = receipt.payload
    _validate_spatial(spatial)
    if zone_receipt is not None and city is None:
        raise ValueError("zones need the city input")
    temporal = None
    if time_replay is not None:
        temporal = time_replay.payload
        if temporal.get("schema") != "metroflow_qim_replay_v1":
            raise ValueError("matched time replay requires native time projection")
        for key in ("source_sha256", "manifest_sha256", "model_identity", "run_spec", "time_s"):
            if key not in spatial or key not in temporal or spatial[key] != temporal[key]:
                raise ValueError(f"spatial/time replay binding differs: {key}")
        if not isinstance(temporal.get("bins"), list):
            raise ValueError("invalid matched time replay bins")
    data = {"spatial": spatial, "temporal": temporal}
    if isinstance(spatial.get("city_layer"), dict) and zone_receipt is None:
        if city is not None and spatial.get("city_identity") != city.get("identity"):
            raise ValueError("city identity differs")
        data["city"] = spatial["city_layer"]
    elif city is not None:
        data["city"] = _city_layer(spatial, city, zone_receipt)
    return _SPATIAL_PAGE.replace("__DIGEST__", html.escape(receipt.sha256)).replace("__DATA__", _encoded(data))


_SPATIAL_PAGE = """<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>MetroFlow · Spatial replay</title>
<style>
:root{--surface:#f6f8fa;--paper:#fff;--ink:#17212b;--muted:#475569;--border:#64748b;--focus:#075985;--empty:#657184;--low:#0f766e;--mid:#b45309;--high:#9f1239;font-family:system-ui,sans-serif;color:var(--ink);background:var(--surface);color-scheme:light}
*,*::before,*::after{box-sizing:border-box}body{margin:0;padding:20px}main{max-width:1240px;margin:0 auto;min-width:0}
h1{font-size:clamp(1.65rem,4vw,2.3rem);margin:0 0 8px;letter-spacing:-.025em}h2{font-size:1.12rem;margin:0 0 12px}
p{line-height:1.5;margin:8px 0}.muted,small{color:var(--muted)}small,code{overflow-wrap:anywhere}
.controls{display:grid;grid-template-columns:1fr 1fr 2fr;gap:12px;align-items:end}.playback{display:flex;gap:10px;align-items:center;flex-wrap:wrap;margin-top:12px}
label{font-weight:650;display:block;margin-bottom:6px}select,button{min-width:0;max-width:100%;font:inherit;color:var(--ink);background:var(--paper);border:1px solid var(--border);border-radius:6px;padding:8px}
select{width:100%}button{cursor:pointer}button:disabled{cursor:default;opacity:.55}
select:focus-visible,summary:focus-visible,button:focus-visible{outline:3px solid var(--focus);outline-offset:2px}
.layout{display:grid;grid-template-columns:minmax(0,2.2fr) minmax(0,1fr);gap:16px;align-items:start}
section,aside,details{background:var(--paper);border:1px solid var(--border);border-radius:8px;padding:16px;margin-top:16px;min-width:0}
.map-wrap{background:#edf1f4;border:1px solid var(--border);border-radius:6px}
svg{display:block;width:100%;height:clamp(300px,52vh,550px)}
.base-road{fill:none;stroke:#c0c7d0;stroke-width:1;vector-effect:non-scaling-stroke;pointer-events:none}
.block{stroke:#b3bcaf;stroke-width:.5;vector-effect:non-scaling-stroke;cursor:pointer}.block.chosen{stroke:#14213d;stroke-width:2}
.zone-line{fill:none;stroke:#0d4d5c;stroke-width:1.6;stroke-dasharray:6 3;vector-effect:non-scaling-stroke;pointer-events:none}.zone-line.chosen{stroke:#be123c;stroke-width:3;stroke-dasharray:none}
.zone-label{fill:#0d3b47;font-weight:700;paint-order:stroke;stroke:#ffffffd0;stroke-width:3px;stroke-linejoin:round;text-anchor:middle;dominant-baseline:central;pointer-events:none}
.link-road{fill:none;stroke-width:2.2;vector-effect:non-scaling-stroke;cursor:pointer;stroke-linecap:round;stroke-linejoin:round}
.link-road.empty{stroke:var(--empty);stroke-width:1.35}.link-road.low{stroke:var(--low)}.link-road.mid{stroke:var(--mid);stroke-width:3}.link-road.high{stroke:var(--high);stroke-width:4}
.link-road.selected{stroke:#14213d;stroke-width:5}.overlay-road{fill:none;stroke:#2563eb;stroke-width:8;stroke-opacity:.3;vector-effect:non-scaling-stroke;pointer-events:none}
.legend{display:flex;gap:12px;flex-wrap:wrap;font-size:.84rem;margin:10px 0}.legend span{display:inline-flex;align-items:center;gap:5px}.swatch{width:18px;height:4px;border-radius:2px}
dl{display:grid;grid-template-columns:minmax(0,1fr) minmax(0,1fr);gap:9px 12px;margin:8px 0}
dt,dd{margin:0;overflow-wrap:anywhere}dt{color:var(--muted)}dd{font-variant-numeric:tabular-nums;font-weight:650}
.big{font-size:1.65rem;line-height:1.2;font-weight:750}.status{border-left:3px solid var(--focus);padding-left:10px}
summary{cursor:pointer;font-weight:650}pre{white-space:pre-wrap;overflow-wrap:anywhere;font-size:.85rem}
html[data-embedded] body{padding:12px}html[data-embedded] h1{font-size:1.35rem}html[data-embedded] .controls,html[data-embedded] .playback,html[data-embedded] .standalone-intro{display:none}
html[data-embedded] .layout{display:flex;flex-direction:column;gap:0}html[data-embedded] .network-map{width:100%;margin-top:10px}html[data-embedded] aside{width:100%;margin-top:10px}
html[data-embedded] svg{height:420px}html[data-embedded] .context-note{font-size:.75rem}
html[data-embedded] .network-inline{display:block} .network-inline{display:none;font-size:.9rem;font-weight:650;margin-top:6px}
@media(max-width:760px){.layout{display:block}.controls{grid-template-columns:1fr 1fr}.controls .wide{grid-column:1/-1}}
@media(max-width:480px){body{padding:16px}.controls{display:block}.controls>div+div{margin-top:10px}section,aside,details{padding:12px}svg{height:340px}.legend{gap:8px}dl{gap:7px}}
</style></head><body><main>
<header><h1 id="heading">MetroFlow spatial replay</h1><p id="subtitle" class="muted">Synthetic city · native directed-link observations · read only</p>
<p class="standalone-intro" id="intro">Choose a recorded checkpoint and road direction. The map displays atom counts, not density, speed, travel time or person counts. No spatial state is inferred between checkpoints.</p>
<p id="network-inline" class="network-inline"></p></header>
<section aria-label="Replay controls" class="controls"><div><label for="frame">Recorded checkpoint</label><select id="frame"></select></div>
<div><label for="direction">Road direction</label><select id="direction"><option value="0">Forward (|0)</option><option value="1">Reverse (|1)</option></select></div>
<div class="wide"><label for="link">Directed link</label><select id="link"></select></div>
<div><label for="metric">Map measure</label><select id="metric"><option value="atoms">Atoms on road</option><option value="density">Vehicle density (veh/km)</option></select></div>
<div><label for="speed">Playback rate</label><select id="speed"><option value="300">300×</option><option value="600">600×</option><option value="1200" selected>1200×</option><option value="2400">2400×</option></select></div></section>
<div class="playback"><button id="previous" type="button">Previous</button><button id="play" type="button">Play</button><button id="next" type="button">Next</button><span id="clock" class="big"></span><span id="cadence" class="muted"></span></div>
<div class="layout"><section class="network-map"><h2 id="map-label">Road network · atoms</h2><div class="map-wrap"><svg id="map" role="img" aria-label="Synthetic city road network; select a directed link using the link control"><g id="land"></g><g id="zone-lines"></g><g id="base"></g><g id="overlay"></g><g id="active"></g><g id="zone-names"></g></svg></div>
<div class="legend" aria-label="Map measure legend"><span><i class="swatch" style="background:var(--empty)"></i>0</span><span><i class="swatch" style="background:var(--low)"></i><b id="legend-low">1–4</b></span><span><i class="swatch" style="background:var(--mid)"></i><b id="legend-mid">5–14</b></span><span><i class="swatch" style="background:var(--high)"></i><b id="legend-high">15+</b></span><span id="legend-unit">atoms / link</span><span>Dark: selected link</span></div>
<div class="legend" id="land-legend" hidden></div>
<p id="overlay-note" class="muted"></p><p class="muted context-note">Gray context roads do not imply a measured empty opposite direction. Direction follows the stored section orientation.</p>
<p id="observed" class="status" role="status" aria-live="polite"></p></section>
<aside><h2>Observed network</h2><p class="muted">Atoms on road</p><div id="total-atoms" class="big"></div>
<dl><dt>Pending atoms</dt><dd id="total-pending"></dd><dt>Nonempty links</dt><dd id="nonempty"></dd><dt>Maximum atoms / link</dt><dd id="maximum"></dd><dt>Maximum vehicle density (veh/km)</dt><dd id="max-density"></dd><dt>Directed links</dt><dd id="link-count"></dd></dl>
<h2>Selected link</h2><p id="selected-id"></p><dl><dt>From</dt><dd id="tail"></dd><dt>To</dt><dd id="head"></dd><dt>Length (m)</dt><dd id="length"></dd><dt>Atoms on road</dt><dd id="link-atoms"></dd><dt>Pending atoms</dt><dd id="link-pending"></dd><dt>Cumulative entered</dt><dd id="link-entered"></dd><dt>Cumulative exited</dt><dd id="link-exited"></dd><dt>Density (veh/km)</dt><dd id="link-density"></dd><dt>Outflow (veh/s)</dt><dd id="link-outflow"></dd><dt>Inflow (veh/s)</dt><dd id="link-inflow"></dd><dt>Travel speed</dt><dd>Not observed</dd></dl>
<div id="zone-box" hidden><h2>Selected zone</h2><p id="zone-title"></p><dl id="zone-values"></dl></div>
<h2>Matched time replay</h2><p id="time-context" class="muted">No matched time replay supplied.</p><dl id="time-values"></dl></aside></div>
<details id="review-summary"><summary>Native run summary</summary><dl id="summary-values"></dl></details>
<details><summary>Source identity and unobserved times</summary><p>Spatial projection SHA-256: <code>__DIGEST__</code></p><p>Source receipt SHA-256: <code id="source"></code></p><p>Model: <code id="model"></code></p><p>Canonical state SHA-256: <code id="state"></code></p><p id="missing"></p><p>The internal solver speed field is retained in historical data but not presented as observed travel speed.</p></details>
<noscript>Enable JavaScript to select recorded native frames. The embedded JSON remains the original Rust projection.</noscript>
<script id="native-data" type="application/json">__DATA__</script>
<script>
"use strict";
const data=JSON.parse(document.getElementById("native-data").textContent),d=data.spatial,t=data.temporal,review=d.review||null;
const byId=id=>document.getElementById(id),put=(id,v)=>{byId(id).textContent=String(v??"not observed");};
const format=v=>v==null?"not observed":typeof v==="number"?new Intl.NumberFormat("en-US",{maximumFractionDigits:3}).format(v):String(v);
const clock=s=>{const h=Math.floor(s/3600),m=Math.floor((s%3600)/60),sec=s%60;return [h,m,sec].map(v=>String(v).padStart(2,"0")).join(":");};
const frame=byId("frame"),direction=byId("direction"),link=byId("link"),metric=byId("metric"),map=byId("map"),base=byId("base"),active=byId("active");
const ns="http://www.w3.org/2000/svg",hasMetrics=d.frames.every(f=>Array.isArray(f.link_metrics)),overlayIds=new Set(review?.overlay_link_ids||[]);
const road=(points,cls)=>{const p=document.createElementNS(ns,"polyline");p.setAttribute("points",points);p.setAttribute("class",cls);return p;};
map.setAttribute("viewBox",d.view_box.join(" "));
const city=data.city,uses={residential:["#dbe7c5","Residential"],mixed:["#f0dfac","Mixed use"],commercial:["#eed2c4","Commercial"],industrial:["#cfc4df","Industrial"],open_space:["#bed7bc","Open space"],buffer:["#d8e2dd","Buffer"]};
const zoneOf=new Map(),zoneLines=new Map(),blockShapes=new Map();let chosenZone=null;
function showZone(z){
 chosenZone=z;for(const [id,p] of zoneLines)p.setAttribute("class","zone-line"+(z&&z.id===id?" chosen":""));
 byId("zone-box").hidden=!z;if(!z)return;
 put("zone-title",z.id+" · mostly "+(uses[z.use]?.[1]??z.use).toLowerCase());
 const dl=byId("zone-values");dl.replaceChildren();
 const rows=[["Area (ha)",format(z.area_m2/1e4)],["Blocks",z.blocks.length],["Residents",format(z.residents)],["Jobs",format(z.jobs)],["Land use by area",z.mix.map(([u,x])=>(uses[u]?.[1]??u).toLowerCase()+" "+Math.round(100*x)+"%").join(", ")]];
 if(z.district)rows.push(["Generator district",z.district.class+" · "+z.district.band+" band"],["Block statistics from",z.district.donor_town??"none (unbuilt land)"]);
 for(const [k,v] of rows){const dt=document.createElement("dt"),dd=document.createElement("dd");dt.textContent=k;dd.textContent=String(v);dl.append(dt,dd);}
}
if(city){
 const size=d.view_box[2]/70;
 for(const z of city.zones){for(const id of z.blocks)zoneOf.set(id,z);
  const p=document.createElementNS(ns,"path");p.setAttribute("d",z.segments.map(s=>"M"+s[0]+","+s[1]+"L"+s[2]+","+s[3]).join(""));p.setAttribute("class","zone-line");byId("zone-lines").append(p);zoneLines.set(z.id,p);
  const t=document.createElementNS(ns,"text");t.setAttribute("x",z.label_xy[0]);t.setAttribute("y",z.label_xy[1]);t.setAttribute("font-size",size.toFixed(1));t.setAttribute("class","zone-label");t.textContent=z.id;byId("zone-names").append(t);}
 for(const b of city.blocks){const p=document.createElementNS(ns,"polygon");p.setAttribute("points",b.ring.map(q=>q.join(",")).join(" "));p.setAttribute("class","block");p.setAttribute("fill",uses[b.use]?.[0]??"#e5e7eb");
  p.addEventListener("click",()=>{for(const q of blockShapes.values())q.classList.remove("chosen");p.classList.add("chosen");showZone(zoneOf.get(b.id)??null);});byId("land").append(p);blockShapes.set(b.id,p);}
 const legend=byId("land-legend");legend.hidden=false;
 for(const [u,[c,name]] of Object.entries(uses)){const sp=document.createElement("span"),i=document.createElement("i");i.className="swatch";i.style.background=c;i.style.height="10px";sp.append(i,document.createTextNode(name));legend.append(sp);}
 const zs=document.createElement("span");zs.textContent="Dashed: zone outline (blocks joined across local streets) · "+city.zones.length+" zones"+(city.zones.some(z=>z.district)?", named by the generator's districts":"");legend.append(zs);
 showZone(city.zones[0]??null);
}
for(const s of d.sections)base.append(road(s.points_xy,"base-road"));
for(let i=0;i<d.frames.length;i++){const f=d.frames[i],o=document.createElement("option");o.value=String(i);o.textContent=clock(f.time_s)+" · "+f.time_s+" s";frame.append(o);}
frame.value=String(review?0:d.frames.length-1);frame.disabled=d.frames.length===1;
metric.querySelector('[value="density"]').disabled=!hasMetrics;metric.value=hasMetrics?"density":"atoms";
put("source",d.source_sha256);put("model",d.model_identity);put("link-count",d.link_count);
put("missing",d.unobserved_digest_times_s.length?"No spatial arrays at "+d.unobserved_digest_times_s.join(", ")+" s; those times are not observed here.":"All listed observation times contain spatial arrays.");
byId("review-summary").hidden=!review;
if(review){
 put("heading",review.label||"MetroFlow native review");
 put("subtitle",format(review.population)+" residents · native committed states · information refresh "+review.information_refresh_s+" s · en-route "+(review.enroute?"on":"off"));
 put("intro","Recorded native states; sample-and-hold playback, no interpolation. Vehicle density and interval flows are computed by Rust. Travel speed is not observed.");
 put("cadence","Physical step "+review.physical_step_s+" s · observation "+review.observation_interval_s+" s");
 for(const [key,value] of Object.entries(review.summary||{})){if(value!==null&&typeof value==="object")continue;const dt=document.createElement("dt"),dd=document.createElement("dd");dt.textContent=key.replaceAll("_"," ");dd.textContent=format(value);byId("summary-values").append(dt,dd);}
}
put("overlay-note",overlayIds.size?"Blue halo: added legal detour; endpoint connector is schematic. Physical length follows the native manifest.":"");
let rows=[],paths=new Map(),timer=null;
function decode(i){
 let j=i;while(j>0&&d.frames[j].encoding!=="dense")j--;
 if(d.frames[j].encoding!=="dense")throw Error("native frame has no dense base");
 const out=d.frames[j].rows.slice();
 for(let k=j+1;k<=i;k++){const f=d.frames[k];if(f.encoding==="dense")out.splice(0,out.length,...f.rows);else for(const [index,row] of f.rows)out[index]=row;}
 return out;
}
function category(n){return n===0?"empty":n<=(metric.value==="density"?10:4)?"low":n<=(metric.value==="density"?40:14)?"mid":"high";}
function detail(){
 const i=Number(link.value),l=d.links[i],r=rows[i],m=d.frames[Number(frame.value)].link_metrics?.[i];
 if(!l||!r||link.value===""){for(const id of ["selected-id","tail","head","length","link-atoms","link-pending","link-entered","link-exited","link-density","link-outflow","link-inflow"])put(id,"not observed");return;}
 put("selected-id",l.id);put("tail",l.tail);put("head",l.head);put("length",l.length_m);
 put("link-atoms",r[0]);put("link-pending",r[1]);put("link-entered",r[2]);put("link-exited",r[3]);
 put("link-density",format(m?.[0]));put("link-outflow",format(m?.[1]));put("link-inflow",format(m?.[2]));
}
function paint(){
 const f=d.frames[Number(frame.value)],density=metric.value==="density";
 for(const [i,p] of paths)p.setAttribute("class","link-road "+category(density?f.link_metrics[i][0]:rows[i][0])+(String(i)===link.value?" selected":""));
 put("legend-low",density?"0–10":"1–4");put("legend-mid",density?">10–40":"5–14");put("legend-high",density?">40":"15+");put("legend-unit",density?"veh/km · presentation bins":"atoms / link");
 put("map-label","Road network · "+(density?"Vehicle density":"atoms")+" · direction "+direction.value);
 detail();
}
function setDirection(){
 const previous=link.value===""?null:d.links[Number(link.value)]?.section;
 active.replaceChildren();byId("overlay").replaceChildren();link.replaceChildren();paths=new Map();let same=null;
 for(let i=0;i<d.links.length;i++){const l=d.links[i];if(String(l.direction)!==direction.value)continue;
  const o=document.createElement("option");o.value=String(i);o.textContent=l.id;link.append(o);
  const p=road(d.sections[l.section].points_xy,"link-road");p.dataset.link=String(i);
  if(overlayIds.has(l.id))byId("overlay").append(road(d.sections[l.section].points_xy,"overlay-road"));
  p.addEventListener("click",()=>{link.value=String(i);paint();});active.append(p);paths.set(i,p);if(l.section===previous)same=String(i);}
 link.disabled=paths.size===0;if(same!==null)link.value=same;paint();
}
function show(){
 const i=Number(frame.value),f=d.frames[i];rows=decode(i);
 if(rows.length!==d.link_count)throw Error("native link count differs");
 put("total-atoms",f.total_atoms);put("total-pending",f.total_pending);put("nonempty",f.nonempty_links);put("maximum",f.max_atoms);put("max-density",format(f.max_density_vehicles_per_km));
 put("clock",clock(f.time_s));put("observed","Recorded checkpoint: "+f.time_s+" s. "+f.encoding+" frame; no interpolation.");
 put("network-inline","On road "+format(f.total_atoms)+" atoms · pending "+format(f.total_pending)+" · max density "+format(f.max_density_vehicles_per_km)+" veh/km");
 put("state",f.state_sha256);byId("previous").disabled=i===0;byId("next").disabled=i===d.frames.length-1;
 const values=byId("time-values");values.replaceChildren();
 if(t){const b=t.bins.find(x=>x.first_s<=f.time_s&&f.time_s<=x.last_s);put("time-context",b?"Native minute-sample envelope (not a spatial estimate).":"No native time bin covers this checkpoint.");
  if(b)for(const [name,key] of [["First sample (s)","first_s"],["Last sample (s)","last_s"],["Min atoms","atoms_min"],["Max atoms","atoms_max"],["Min pending","pending_min"],["Max pending","pending_max"]]){const dt=document.createElement("dt"),dd=document.createElement("dd");dt.textContent=name;dd.textContent=String(b[key]);values.append(dt,dd);}}
 paint();
}
function pause(){if(timer!==null)clearTimeout(timer);timer=null;put("play","Play");}
function setFrame(index){if(!Number.isInteger(index)||index<0||index>=d.frames.length)throw RangeError("native frame index out of range");frame.value=String(index);show();return index;}
function schedule(){
 const i=Number(frame.value);if(i>=d.frames.length-1){pause();return;}
 const wait=(d.frames[i+1].time_s-d.frames[i].time_s)*1000/Number(byId("speed").value);
 timer=setTimeout(()=>{setFrame(i+1);schedule();},wait);
}
byId("play").addEventListener("click",()=>{if(timer!==null){pause();return;}if(Number(frame.value)===d.frames.length-1)setFrame(0);put("play","Pause");schedule();});
byId("previous").addEventListener("click",()=>{pause();setFrame(Number(frame.value)-1);});
byId("next").addEventListener("click",()=>{pause();setFrame(Number(frame.value)+1);});
byId("speed").addEventListener("change",()=>{if(timer!==null){clearTimeout(timer);schedule();}});
frame.addEventListener("change",()=>{pause();show();});direction.addEventListener("change",setDirection);link.addEventListener("change",paint);metric.addEventListener("change",paint);
window.metroflowPresentation=Object.freeze({setFrame:index=>{pause();return setFrame(index);},get currentFrame(){return Number(frame.value);},get frameCount(){return d.frames.length;},get zones(){return city?city.zones.length:0;},get chosenZone(){return chosenZone?.id??null;}});
// deep links: ?frame=INDEX selects a recorded checkpoint, ?zone=ID a zone
const query=new URLSearchParams(location.search);
if(query.has("frame")){const k=Number(query.get("frame"));if(Number.isInteger(k)&&k>=0&&k<d.frames.length)frame.value=String(k);}
show();setDirection();
if(city&&query.has("zone"))showZone(city.zones.find(z=>z.id===query.get("zone"))??chosenZone);
document.documentElement.dataset.ready="true";
</script></main></body></html>"""


def render_comparison_html(left: NativeReceipt, right: NativeReceipt) -> str:
    """Reuse the same SVG page in same-origin panes with a shared observed timeline."""
    for receipt in (left, right):
        _validate_spatial(receipt.payload)
    times = [frame["time_s"] for frame in left.payload["frames"]]
    if times != [frame["time_s"] for frame in right.payload["frames"]]:
        raise ValueError("comparison observation times differ")
    pair = {"left": left.payload, "right": right.payload, "left_sha256": left.sha256, "right_sha256": right.sha256}
    # One copy of each payload and one shared existing renderer template.
    template = _SPATIAL_PAGE.replace("__DIGEST__", "__REVIEW_DIGEST__").replace("__DATA__", "__REVIEW_PAYLOAD__")
    return _COMPARISON_PAGE.replace("__PAIR__", _encoded(pair)).replace("__TEMPLATE__", _encoded(template))


_COMPARISON_PAGE = r"""<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>MetroFlow · Same-demand road comparison</title><style>
:root{font-family:system-ui,sans-serif;color:#17212b;background:#f6f8fa;color-scheme:light}*{box-sizing:border-box}body{margin:0;padding:18px}
main{max-width:1800px;margin:auto}h1{font-size:1.6rem;margin:0 0 8px}p{margin:6px 0;line-height:1.4}.muted{color:#475569}
.controls{display:flex;gap:12px;align-items:center;flex-wrap:wrap;background:#fff;border:1px solid #64748b;border-radius:8px;padding:12px;margin:12px 0}
button,select{font:inherit;color:inherit;background:white;border:1px solid #64748b;border-radius:5px;padding:7px}button{cursor:pointer}button:focus-visible,select:focus-visible,input:focus-visible{outline:3px solid #075985;outline-offset:2px}
#timeline{min-width:200px;flex:1}#physical-time{font-size:1.4rem;font-weight:750;font-variant-numeric:tabular-nums}.panes{display:grid;grid-template-columns:1fr 1fr;gap:12px}
iframe{width:100%;height:840px;border:1px solid #64748b;border-radius:8px;background:#fff}.meta{display:flex;gap:24px;flex-wrap:wrap;font-size:.88rem}
@media(max-width:850px){.panes{grid-template-columns:1fr}body{padding:12px}iframe{height:840px}}
</style></head><body><main>
<h1>MetroFlow · Same-demand road comparison</h1>
<p class="muted">Actual Rust simulation observations · shared physical-time playback · native density and interval flows</p>
<div class="controls"><button id="previous" type="button">Previous</button><button id="play" type="button">Play</button><button id="next" type="button">Next</button>
<label for="timeline">Recorded state</label><input id="timeline" type="range" min="0" max="0" value="0"><span id="physical-time"></span>
<label for="speed">Replay</label><select id="speed"><option value="300">300×</option><option value="600">600×</option><option value="1200" selected>1200×</option><option value="2400">2400×</option></select>
<label for="direction">Direction</label><select id="direction"><option value="0">Forward</option><option value="1">Reverse</option></select>
<label for="metric">Map</label><select id="metric"><option value="density">Vehicle density</option><option value="atoms">Atom count</option></select></div>
<div class="meta"><span id="cadence"></span><span id="frame-position"></span><span id="playback-label">Sample-and-hold · no interpolation · speed not observed</span></div>
<div class="panes"><iframe id="left-pane" title="Baseline native city observations"></iframe><iframe id="right-pane" title="Legal detour native city observations"></iframe></div>
<p class="muted">Colored links display recorded values. Playback holds each measured state until the next sample; it adds no vehicle trajectories or interpolated physical states. En-route rerouting and delay assumptions are shown in each native run.</p>
<script id="comparison-data" type="application/json">__PAIR__</script>
<script id="comparison-template" type="application/json">__TEMPLATE__</script>
<script>
"use strict";
const pair=JSON.parse(document.getElementById("comparison-data").textContent),template=JSON.parse(document.getElementById("comparison-template").textContent);
const byId=id=>document.getElementById(id),put=(id,v)=>{byId(id).textContent=String(v??"not observed");};
const panes=[byId("left-pane"),byId("right-pane")],payloads=[pair.left,pair.right],times=pair.left.frames.map(f=>f.time_s),timeline=byId("timeline");
let current=0,timer=null,ready=false;
const clock=s=>[Math.floor(s/3600),Math.floor(s%3600/60),s%60].map(v=>String(v).padStart(2,"0")).join(":");
function selectInside(id,value){for(const pane of panes){const e=pane.contentDocument.getElementById(id);e.value=String(value);e.dispatchEvent(new Event("change",{bubbles:true}));}}
function pause(){if(timer!==null)clearTimeout(timer);timer=null;put("play","Play");}
function setFrame(i){
 if(!ready)throw Error("native panes not ready");
 if(!Number.isInteger(i)||i<0||i>=times.length)throw RangeError("native frame index out of range");
 for(const p of panes)p.contentWindow.metroflowPresentation.setFrame(i);
 current=i;timeline.value=String(i);put("physical-time",clock(times[i]));put("frame-position","Recorded state "+(i+1)+" / "+times.length+" · t = "+times[i]+" s");
 byId("previous").disabled=i===0;byId("next").disabled=i===times.length-1;return i;
}
function schedule(){
 if(current>=times.length-1){pause();return;}
 const next=current+1,wait=(times[next]-times[current])*1000/Number(byId("speed").value);
 timer=setTimeout(()=>{setFrame(next);schedule();},wait);
}
window.metroflowPresentation=Object.freeze({setFrame:i=>{pause();return setFrame(i);},get currentFrame(){return current;},get frameCount(){return times.length;}});
timeline.max=String(times.length-1);timeline.addEventListener("input",()=>{pause();setFrame(Number(timeline.value));});
byId("play").addEventListener("click",()=>{if(timer!==null){pause();return;}if(current===times.length-1)setFrame(0);put("play","Pause");schedule();});
byId("previous").addEventListener("click",()=>{pause();setFrame(current-1);});byId("next").addEventListener("click",()=>{pause();setFrame(current+1);});
byId("speed").addEventListener("change",()=>{if(timer!==null){clearTimeout(timer);schedule();}});
byId("direction").addEventListener("change",()=>selectInside("direction",byId("direction").value));
byId("metric").addEventListener("change",()=>selectInside("metric",byId("metric").value));
Promise.all(panes.map((pane,i)=>new Promise(resolve=>{
 pane.addEventListener("load",()=>{
  if(pane.contentDocument.documentElement.dataset.ready!=="true")throw Error("native renderer did not become ready");
  pane.contentDocument.documentElement.dataset.embedded="true";resolve();
 },{once:true});
 const safe=JSON.stringify({spatial:payloads[i],temporal:null}).replace(/</g,"\\u003c").replace(/>/g,"\\u003e").replace(/&/g,"\\u0026");
 pane.srcdoc=template.replace("__REVIEW_DIGEST__",i===0?pair.left_sha256:pair.right_sha256).replace("__REVIEW_PAYLOAD__",safe);
}))).then(()=>{
 ready=true;
 const density=payloads.every(p=>p.frames.every(f=>Array.isArray(f.link_metrics)));
 byId("metric").querySelector('[value="density"]').disabled=!density;byId("metric").value=density?"density":"atoms";selectInside("metric",byId("metric").value);
 const r=pair.left.review||{};
 put("cadence","Physical step "+(r.physical_step_s??pair.left.step_s)+" s · observation interval "+(r.observation_interval_s??"variable")+" s");
 setFrame(0);document.documentElement.dataset.ready="true";
});
</script></main></body></html>"""
