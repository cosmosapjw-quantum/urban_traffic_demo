"""Standalone read-only presentation of a Rust QIM replay projection."""
import html
import json
from . import NativeReceipt

def render_html(receipt: NativeReceipt) -> str:
    data = receipt.payload
    if data.get("schema") != "metroflow_qim_replay_v1":
        raise ValueError("HTML replay requires a native metroflow_qim_replay_v1 projection")
    if not isinstance(data.get("bins"), list) or not isinstance(data.get("hourly"), list) or not isinstance(data.get("ledger"), dict):
        raise ValueError("invalid native replay presentation structure")
    # JSON inside a non-executable script element: prevent HTML/script breakout.
    encoded = json.dumps(data, ensure_ascii=True, allow_nan=False, separators=(",",":"))
    encoded = encoded.replace("<", "\\u003c").replace(">", "\\u003e").replace("&", "\\u0026")
    digest = html.escape(receipt.sha256)
    # Only selection and text formatting occur here; no physics, flux integration,
    # interpolation or new acceptance status is computed by Python or JavaScript.
    page = """<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>MetroFlow native day replay</title><style>
:root{color-scheme:light dark;font-family:system-ui,sans-serif}body{max-width:1000px;margin:32px auto;padding:0 20px}
h1{font-size:1.8rem}h2{font-size:1.15rem;margin-top:1.8rem}p{line-height:1.5}.muted{opacity:.75}
section{border:1px solid #8887;border-radius:12px;padding:16px;margin:18px 0}label{display:block;margin:8px 0}
input{width:100%}pre{white-space:pre-wrap;overflow-wrap:anywhere;font-size:.85rem}
dl{display:grid;grid-template-columns:1fr 1fr;gap:10px}dt,dd{margin:0}dd{font-variant-numeric:tabular-nums}
table{border-collapse:collapse;width:100%}th,td{text-align:right;border-bottom:1px solid #8885;padding:6px}
th:first-child,td:first-child{text-align:left}.scroll{overflow-x:auto}code{overflow-wrap:anywhere}
</style></head><body>
<h1>MetroFlow native day replay</h1>
<p class="muted">Read-only replay. Atom counts are computational representations, not people or vehicles. Sample envelopes are not continuous-time extrema or integrated flows. Native hourly ledgers remain separate.</p>
<p>Projection SHA-256: <code>__DIGEST__</code><br>Source SHA-256: <code id="source"></code></p>
<p id="identity"></p><section><h2>Observed time window</h2>
<label for="window">Select a native sample bin</label><input id="window" type="range" min="0" value="0" max="0">
<p id="position" role="status" aria-live="polite"></p><dl id="stock"></dl></section>
<section><h2>Native hourly ledger</h2><div class="scroll"><table><thead><tr>
<th>Hour index</th><th>Max atoms</th><th>Max pending</th><th>Transfers</th><th>Sinks</th><th>Admissions</th>
</tr></thead><tbody id="hours"></tbody></table></div></section>
<section><h2>Native terminal ledgers</h2><pre id="ledger"></pre></section>
<noscript>Enable JavaScript to select a native bin. The embedded JSON is the original Rust projection.</noscript>
<script id="native-data" type="application/json">__DATA__</script>
<script>
"use strict";
const d=JSON.parse(document.getElementById("native-data").textContent);
const byId=id=>document.getElementById(id);
const put=(id,value)=>{byId(id).textContent=String(value??"not present");};
put("source",d.source_sha256);
put("identity",d.model_identity);
put("ledger",JSON.stringify(d.ledger,null,2));
const input=byId("window");
input.max=String(Math.max(0,d.bins.length-1));
input.disabled=d.bins.length===0;
const fields=[["First sample (s)","first_s"],["Last sample (s)","last_s"],
 ["Samples","samples"],["Atoms minimum","atoms_min"],["Atoms maximum","atoms_max"],
 ["Pending minimum","pending_min"],["Pending maximum","pending_max"]];
function show(){
 const b=d.bins[Number(input.value)];
 byId("stock").replaceChildren();
 if(!b){put("position","No observed minute samples");return;}
 put("position","Bin "+(Number(input.value)+1)+" of "+d.bins.length);
 for(const [label,key] of fields){
   const dt=document.createElement("dt");dt.textContent=label;
   const dd=document.createElement("dd");dd.textContent=String(b[key]??"not present");
   byId("stock").append(dt,dd);
 }
}
input.addEventListener("input",show);show();
for(const h of d.hourly){
 const tr=document.createElement("tr");
 for(const key of ["hour","max_atoms_on_road","max_pending","transfers","sinks","admissions"]){
  const td=document.createElement("td");td.textContent=String(h[key]??"not present");tr.append(td);
 }
 byId("hours").append(tr);
}
</script></body></html>"""
    return page.replace("__DIGEST__", digest).replace("__DATA__", encoded)
