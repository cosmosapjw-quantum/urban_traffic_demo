"""Read-only spatial replay of Rust-projected native QIM observations."""
import html
import json
from . import NativeReceipt

def render_spatial_html(receipt: NativeReceipt, time_replay: NativeReceipt | None = None) -> str:
    spatial = receipt.payload
    if spatial.get("schema") != "metroflow_qim_spatial_v1":
        raise ValueError("HTML spatial replay requires a native spatial projection")
    if not all(isinstance(spatial.get(k), list) for k in ("sections","links","frames","view_box","unobserved_digest_times_s")) or not spatial["frames"]:
        raise ValueError("invalid spatial presentation structure")
    temporal = None
    if time_replay is not None:
        temporal = time_replay.payload
        if temporal.get("schema") != "metroflow_qim_replay_v1":
            raise ValueError("matched time replay requires native time projection")
        for key in ("source_sha256","manifest_sha256","model_identity","run_spec","time_s"):
            if key not in spatial or key not in temporal or spatial[key] != temporal[key]:
                raise ValueError(f"spatial/time replay binding differs: {key}")
        if not isinstance(temporal.get("bins"), list):
            raise ValueError("invalid matched time replay bins")
    encoded = json.dumps({"spatial":spatial,"temporal":temporal},ensure_ascii=True,allow_nan=False,separators=(",",":"))
    encoded = encoded.replace("<","\\u003c").replace(">","\\u003e").replace("&","\\u0026")
    page = """<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>MetroFlow · Spatial replay</title>
<style>
:root{--surface:#f6f8fa;--paper:#fff;--ink:#17212b;--muted:#475569;--border:#64748b;--focus:#075985;--empty:#657184;--low:#0f766e;--mid:#b45309;--high:#9f1239;font-family:system-ui,sans-serif;color:var(--ink);background:var(--surface);color-scheme:light}
*,*::before,*::after{box-sizing:border-box}body{margin:0;padding:20px}main{max-width:1240px;margin:0 auto;min-width:0}
h1{font-size:clamp(1.65rem,4vw,2.3rem);margin:0 0 8px;letter-spacing:-.025em}h2{font-size:1.12rem;margin:0 0 12px}
p{line-height:1.5;margin:8px 0}.muted,small{color:var(--muted)}small,code{overflow-wrap:anywhere}
.controls{display:grid;grid-template-columns:1fr 1fr 2fr;gap:12px;align-items:end}
label{font-weight:650;display:block;margin-bottom:6px}select{width:100%;min-width:0;max-width:100%;font:inherit;color:var(--ink);background:var(--paper);border:1px solid var(--border);border-radius:6px;padding:9px}
select:focus-visible,summary:focus-visible{outline:3px solid var(--focus);outline-offset:2px}
.layout{display:grid;grid-template-columns:minmax(0,2.2fr) minmax(0,1fr);gap:16px;align-items:start}
section,aside,details{background:var(--paper);border:1px solid var(--border);border-radius:8px;padding:16px;margin-top:16px;min-width:0}
.map-wrap{background:#edf1f4;border:1px solid var(--border);border-radius:6px}
svg{display:block;width:100%;height:clamp(300px,52vh,550px)}
.base-road{fill:none;stroke:#c0c7d0;stroke-width:1;vector-effect:non-scaling-stroke;pointer-events:none}
.link-road{fill:none;stroke-width:2.2;vector-effect:non-scaling-stroke;cursor:pointer;stroke-linecap:round;stroke-linejoin:round}
.link-road.empty{stroke:var(--empty);stroke-width:1.35}.link-road.low{stroke:var(--low)}.link-road.mid{stroke:var(--mid);stroke-width:3}.link-road.high{stroke:var(--high);stroke-width:4}
.link-road.selected{stroke:#14213d;stroke-width:5}
.legend{display:flex;gap:12px;flex-wrap:wrap;font-size:.84rem;margin:10px 0}.legend span{display:inline-flex;align-items:center;gap:5px}.swatch{width:18px;height:4px;border-radius:2px}
dl{display:grid;grid-template-columns:minmax(0,1fr) minmax(0,1fr);gap:9px 12px;margin:8px 0}
dt,dd{margin:0;overflow-wrap:anywhere}dt{color:var(--muted)}dd{font-variant-numeric:tabular-nums;font-weight:650}
.big{font-size:1.65rem;line-height:1.2;font-weight:750}.status{border-left:3px solid var(--focus);padding-left:10px}
summary{cursor:pointer;font-weight:650}pre{white-space:pre-wrap;overflow-wrap:anywhere;font-size:.85rem}
@media(max-width:760px){.layout{display:block}.controls{grid-template-columns:1fr 1fr}.controls .wide{grid-column:1/-1}}
@media(max-width:480px){body{padding:16px}.controls{display:block}.controls>div+div{margin-top:10px}section,aside,details{padding:12px}svg{height:340px}.legend{gap:8px}dl{gap:7px}}
</style></head><body><main>
<header><h1>MetroFlow spatial replay</h1><p class="muted">Synthetic city · native directed-link observations · read only</p>
<p>Choose a recorded checkpoint and road direction. The map displays atom counts, not density, speed, travel time or person counts. No spatial state is inferred between checkpoints.</p></header>
<section aria-label="Replay controls" class="controls"><div><label for="frame">Recorded checkpoint</label><select id="frame"></select></div>
<div><label for="direction">Road direction</label><select id="direction"><option value="0">Forward (|0)</option><option value="1">Reverse (|1)</option></select></div>
<div class="wide"><label for="link">Directed link</label><select id="link"></select></div></section>
<div class="layout"><section><h2>Road network</h2><div class="map-wrap"><svg id="map" role="img" aria-label="Synthetic city road network; select a directed link using the link control"><g id="base"></g><g id="active"></g></svg></div>
<div class="legend" aria-label="Atom count legend"><span><i class="swatch" style="background:var(--empty)"></i>0</span><span><i class="swatch" style="background:var(--low)"></i>1–4</span><span><i class="swatch" style="background:var(--mid)"></i>5–14</span><span><i class="swatch" style="background:var(--high)"></i>15+</span><span>Dark outline: selected link</span></div>
<p class="muted">Gray context roads do not imply a measured empty opposite direction. Direction refers to the stored section orientation, not compass bearing.</p>
<p id="observed" class="status" role="status" aria-live="polite"></p></section>
<aside><h2>Observed network</h2><p class="muted">Atoms on road</p><div id="total-atoms" class="big"></div>
<dl><dt>Pending atoms</dt><dd id="total-pending"></dd><dt>Nonempty links</dt><dd id="nonempty"></dd><dt>Maximum atoms / link</dt><dd id="maximum"></dd><dt>Directed links</dt><dd id="link-count"></dd></dl>
<h2>Selected link</h2><p id="selected-id"></p><dl><dt>From</dt><dd id="tail"></dd><dt>To</dt><dd id="head"></dd><dt>Length (m)</dt><dd id="length"></dd><dt>Atoms on road</dt><dd id="link-atoms"></dd><dt>Pending atoms</dt><dd id="link-pending"></dd><dt>Cumulative entered</dt><dd id="link-entered"></dd><dt>Cumulative exited</dt><dd id="link-exited"></dd></dl>
<h2>Matched time replay</h2><p id="time-context" class="muted">No matched time replay supplied.</p><dl id="time-values"></dl></aside></div>
<details><summary>Source identity and unobserved times</summary><p>Spatial projection SHA-256: <code>__DIGEST__</code></p><p>Source receipt SHA-256: <code id="source"></code></p><p>Model: <code id="model"></code></p><p>Canonical state SHA-256: <code id="state"></code></p><p id="missing"></p><p>The internal solver speed field is retained in the data but not presented as observed travel speed.</p></details>
<noscript>Enable JavaScript to select recorded native frames. The embedded JSON remains the original Rust projection.</noscript>
<script id="native-data" type="application/json">__DATA__</script>
<script>
"use strict";
const data=JSON.parse(document.getElementById("native-data").textContent),d=data.spatial,t=data.temporal;
const byId=id=>document.getElementById(id);
const put=(id,v)=>{byId(id).textContent=String(v??"not observed");};
const frame=byId("frame"),direction=byId("direction"),link=byId("link"),map=byId("map"),base=byId("base"),active=byId("active");
const ns="http://www.w3.org/2000/svg";
const road=(points,cls)=>{const p=document.createElementNS(ns,"polyline");p.setAttribute("points",points);p.setAttribute("class",cls);return p;};
map.setAttribute("viewBox",d.view_box.join(" "));
for(const s of d.sections){base.append(road(s.points_xy,"base-road"));}
for(let i=0;i<d.frames.length;i++){const f=d.frames[i],o=document.createElement("option");o.value=String(i);o.textContent=String(f.time_s)+" s";frame.append(o);}
frame.value=String(d.frames.length-1);frame.disabled=d.frames.length===1;
put("source",d.source_sha256);put("model",d.model_identity);put("link-count",d.link_count);
put("missing",d.unobserved_digest_times_s.length?"No spatial arrays at "+d.unobserved_digest_times_s.join(", ")+" s; those times are not observed here.":"All listed digest times contain spatial arrays.");
let rows=[],paths=new Map();
function decode(i){
 let j=i;while(j>0&&d.frames[j].encoding!=="dense")j--;
 if(d.frames[j].encoding!=="dense")throw Error("native frame has no dense base");
 const out=d.frames[j].rows.slice();
 for(let k=j+1;k<=i;k++){const f=d.frames[k];if(f.encoding==="dense")out.splice(0,out.length,...f.rows);else for(const [index,row] of f.rows)out[index]=row;}
 return out;
}
function category(n){return n===0?"empty":n<=4?"low":n<=14?"mid":"high";}
function detail(){
 const i=Number(link.value),l=d.links[i],r=rows[i];
 if(!l||!r||link.value===""){for(const id of ["selected-id","tail","head","length","link-atoms","link-pending","link-entered","link-exited"])put(id,"not observed");return;}
 put("selected-id",l.id);put("tail",l.tail);put("head",l.head);put("length",l.length_m);
 put("link-atoms",r[0]);put("link-pending",r[1]);put("link-entered",r[2]);put("link-exited",r[3]);
}
function paint(){for(const [i,p] of paths){p.setAttribute("class","link-road "+category(rows[i][0])+(String(i)===link.value?" selected":""));}detail();}
function setDirection(){
 const previous=link.value===""?null:d.links[Number(link.value)]?.section;
 active.replaceChildren();link.replaceChildren();paths=new Map();let same=null;
 for(let i=0;i<d.links.length;i++){const l=d.links[i];if(String(l.direction)!==direction.value)continue;
  const o=document.createElement("option");o.value=String(i);o.textContent=l.id;link.append(o);
  const p=road(d.sections[l.section].points_xy,"link-road");p.dataset.link=String(i);
  p.addEventListener("click",()=>{link.value=String(i);paint();});active.append(p);paths.set(i,p);if(l.section===previous)same=String(i);}
 link.disabled=paths.size===0;if(same!==null)link.value=same;paint();
}
function show(){
 const i=Number(frame.value),f=d.frames[i];rows=decode(i);
 if(rows.length!==d.link_count)throw Error("native link count differs");
 put("total-atoms",f.total_atoms);put("total-pending",f.total_pending);put("nonempty",f.nonempty_links);put("maximum",f.max_atoms);
 put("observed","Recorded checkpoint: "+f.time_s+" s. "+f.encoding+" frame; no interpolation.");
 put("state",f.state_sha256);
 const values=byId("time-values");values.replaceChildren();
 if(t){const b=t.bins.find(x=>x.first_s<=f.time_s&&f.time_s<=x.last_s);
  put("time-context",b?"Native minute-sample envelope (not a spatial estimate).":"No native time bin covers this checkpoint.");
  if(b)for(const [name,key] of [["First sample (s)","first_s"],["Last sample (s)","last_s"],["Min atoms","atoms_min"],["Max atoms","atoms_max"],["Min pending","pending_min"],["Max pending","pending_max"]]){
   const dt=document.createElement("dt");dt.textContent=name;const dd=document.createElement("dd");dd.textContent=String(b[key]);values.append(dt,dd);}}
 paint();
}
frame.addEventListener("change",show);direction.addEventListener("change",setDirection);link.addEventListener("change",paint);
show();setDirection();document.documentElement.dataset.ready="true";
</script></main></body></html>"""
    return page.replace("__DIGEST__",html.escape(receipt.sha256)).replace("__DATA__",encoded)
