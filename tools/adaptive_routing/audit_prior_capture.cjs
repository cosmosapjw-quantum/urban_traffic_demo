"use strict";
// Capture the existing SVG frontend. No traffic computation or video interpolation.
const fs=require("node:fs"),os=require("node:os"),path=require("node:path"),assert=require("node:assert/strict");
const {spawn}=require("node:child_process"),{pathToFileURL}=require("node:url"),crypto=require("node:crypto");
const [inputArg,outputArg,widthArg="1600",heightArg="1000"]=process.argv.slice(2);
if(!inputArg||!outputArg)throw Error("usage: node tools/q05_capture.cjs HTML OUTPUT_DIRECTORY [WIDTH HEIGHT]");
const input=path.resolve(inputArg),folder=path.resolve(outputArg),width=Number(widthArg),height=Number(heightArg);
assert.ok(Number.isInteger(width)&&width>=1000&&width<=3840);assert.ok(Number.isInteger(height)&&height>=800&&height<=2160);
if(fs.existsSync(path.join(folder,"browser_validation.json")))throw Error("capture output already completed; choose a new directory");
fs.mkdirSync(path.join(folder,"frames"),{recursive:true});
const html=fs.readFileSync(input,"utf8"),match=html.match(/<script id="comparison-data" type="application\/json">([\s\S]*?)<\/script>/);
assert.ok(match,"paired native HTML required");
const pair=JSON.parse(match[1]),payloads=[pair.left,pair.right],times=pair.left.frames.map(f=>f.time_s);
assert.deepEqual(times,pair.right.frames.map(f=>f.time_s));
const peak=pair.left.review?.peak_frame_index;
assert.ok(Number.isInteger(peak)&&peak>=0&&peak<times.length,"native review.peak_frame_index required");
const overview=times.indexOf(28800)>=0?times.indexOf(28800):0,late=times.indexOf(68400)>=0?times.indexOf(68400):times.length-1;
const profile=fs.mkdtempSync(path.join(os.tmpdir(),"metroflow-review-chrome-"));
const log=fs.openSync(path.join(folder,"chrome.stderr"),"w");
const chrome=spawn("/usr/bin/google-chrome",["--headless=new","--disable-background-networking","--disable-default-apps","--disable-extensions","--no-first-run","--remote-debugging-address=127.0.0.1","--remote-debugging-port=0","--user-data-dir="+profile,"about:blank"],{stdio:["ignore","ignore",log]});
fs.closeSync(log);
const wait=ms=>new Promise(r=>setTimeout(r,ms));let socket,exited=false,sequence=0,pending=new Map(),exceptions=[];
chrome.on("exit",()=>{exited=true;});
const evidence={schema:"metroflow_q05_review_browser_v1",input_html:input,input_html_sha256:crypto.createHash("sha256").update(html).digest("hex"),viewport:[width,height],recording:"screenshots of existing SVG; sample-and-hold; no added trajectories",checks:[],screenshots:{},runtime_exceptions:0};
async function retry(f,n=150){for(let i=0;i<n;i++){try{const v=await f();if(v)return v;}catch(e){if(i===n-1)throw e;}if(exited)throw Error("Chrome exited");await wait(100);}throw Error("browser readiness timeout");}
function call(method,params={}){return new Promise((resolve,reject)=>{const id=++sequence,timer=setTimeout(()=>{pending.delete(id);reject(Error("CDP timeout "+method));},20000);pending.set(id,{resolve,reject,timer});socket.send(JSON.stringify({id,method,params}));});}
async function evaluate(expression){const r=await call("Runtime.evaluate",{expression,returnByValue:true,awaitPromise:true});if(r.exceptionDetails)throw Error(JSON.stringify(r.exceptionDetails));return r.result.value;}
async function capture(filename){const result=await call("Page.captureScreenshot",{format:"png",fromSurface:true});const bytes=Buffer.from(result.data,"base64"),target=path.join(folder,filename);fs.writeFileSync(target,bytes);return {path:filename,bytes:bytes.length,sha256:crypto.createHash("sha256").update(bytes).digest("hex")};}
function decoded(p,index){let rows=[];for(let k=0;k<=index;k++){const f=p.frames[k];if(f.encoding==="dense")rows=f.rows.slice();else for(const [i,row]of f.rows)rows[i]=row;}return rows;}
async function select(id,value){await evaluate("(()=>{const e=document.getElementById("+JSON.stringify(id)+");e.value="+JSON.stringify(String(value))+";e.dispatchEvent(new Event('change',{bubbles:true}));return true})()");}
async function inspectFrame(index){
 const view=await evaluate("(()=>{window.metroflowPresentation.setFrame("+index+");return {index:window.metroflowPresentation.currentFrame,label:document.getElementById('frame-position').textContent,panes:['left-pane','right-pane'].map(id=>{const w=document.getElementById(id).contentWindow,d=w.document,get=k=>d.getElementById(k).textContent;return {index:w.metroflowPresentation.currentFrame,atoms:get('total-atoms'),pending:get('total-pending'),maximum:get('maximum'),state:get('state'),observed:get('observed'),metric:d.getElementById('metric').value,selected:Number(d.getElementById('link').value),selected_atoms:get('link-atoms'),selected_pending:get('link-pending'),selected_entered:get('link-entered'),selected_exited:get('link-exited'),selected_density:get('link-density'),map_width:d.getElementById('map').getBoundingClientRect().width,dom_scroll_width:d.documentElement.scrollWidth,viewport:w.innerWidth};})};})()");
 assert.equal(view.index,index);assert.ok(view.label.includes("t = "+times[index]+" s"));
 for(let side=0;side<2;side++){
  const p=payloads[side],f=p.frames[index],v=view.panes[side],rows=decoded(p,index),r=rows[v.selected];
  assert.equal(v.index,index);assert.equal(v.atoms,String(f.total_atoms));assert.equal(v.pending,String(f.total_pending));assert.equal(v.maximum,String(f.max_atoms));assert.equal(v.state,f.state_sha256??"not observed");assert.ok(v.observed.includes("no interpolation"));
  assert.equal(v.metric,f.link_metrics?"density":"atoms");assert.equal(v.selected_atoms,String(r[0]));assert.equal(v.selected_pending,String(r[1]));assert.equal(v.selected_entered,String(r[2]));assert.equal(v.selected_exited,String(r[3]));
  if(f.link_metrics)assert.equal(v.selected_density,new Intl.NumberFormat("en-US",{maximumFractionDigits:3}).format(f.link_metrics[v.selected][0]));
  assert.ok(v.map_width>100);assert.ok(v.dom_scroll_width<=v.viewport+1);
 }
 const geometry=await evaluate(`(()=>{const box=e=>{if(!e)return null;const r=e.getBoundingClientRect();return [r.x,r.y,r.right,r.bottom]};const ids=['map','observed','total-atoms','total-pending','link-count','selected-id','link-entered','link-exited','link-density','link-outflow','link-inflow','review-summary'];const outer={width:innerWidth,height:innerHeight,scrollWidth:document.documentElement.scrollWidth,scrollHeight:document.documentElement.scrollHeight,footer:box(document.querySelector('main>p:last-of-type'))};return {outer,panes:['left-pane','right-pane'].map(id=>{const p=document.getElementById(id),w=p.contentWindow,d=p.contentDocument,fr=box(p);const translated=i=>{let b=box(d.getElementById(i)); if(!b)return null;return [b[0]+fr[0]+p.clientLeft,b[1]+fr[1]+p.clientTop,b[2]+fr[0]+p.clientLeft,b[3]+fr[1]+p.clientTop]};let rect={};for(let i of ids)rect[i]=translated(i);const caption=[...d.querySelectorAll('h2')].map(e=>[e.textContent,box(e).map((v,i)=>v+fr[i%2]+(i%2?p.clientTop:p.clientLeft))]);let actualVisibleBottom=Math.min(outer.height,fr[3]-p.clientTop);let outOfView=Object.entries(rect).filter(([id,b])=>b && (b[1]>=actualVisibleBottom||b[3]>actualVisibleBottom)).map(([id,b])=>[id,b.map(Math.round)]);return {iframe:fr,innerWidth:w.innerWidth,innerHeight:w.innerHeight,scrollHeight:d.documentElement.scrollHeight,scrollWidth:d.documentElement.scrollWidth,actualVisibleBottom,outOfView,headerBounds:caption.map(([name,b])=>[name,b.map(Math.round)])}})}})()`);
 return {frame:index,time_s:times[index],left_atoms:payloads[0].frames[index].total_atoms,right_atoms:payloads[1].frames[index].total_atoms,selected_link_and_native_density_exact:true,geometry};
}
async function main(){
 const port=await retry(()=>{const file=path.join(profile,"DevToolsActivePort");return fs.existsSync(file)&&fs.readFileSync(file,"utf8").split("\n")[0];});
 const targets=await (await fetch("http://127.0.0.1:"+port+"/json/list")).json();socket=new WebSocket(targets.find(x=>x.type==="page").webSocketDebuggerUrl);
 await new Promise((res,rej)=>{socket.addEventListener("open",res,{once:true});socket.addEventListener("error",rej,{once:true});});
 socket.addEventListener("message",event=>{const value=JSON.parse(event.data);if(value.method==="Runtime.exceptionThrown")exceptions.push(value.params);if(value.id&&pending.has(value.id)){const p=pending.get(value.id);pending.delete(value.id);clearTimeout(p.timer);value.error?p.reject(Error(JSON.stringify(value.error))):p.resolve(value.result);}});
 await call("Page.enable");await call("Runtime.enable");await call("Emulation.setDeviceMetricsOverride",{width,height,deviceScaleFactor:1,mobile:false});
 await call("Page.navigate",{url:pathToFileURL(input).href});
 await retry(()=>evaluate("document.documentElement.dataset.ready==='true'"));
 assert.equal(await evaluate("window.metroflowPresentation.frameCount"),times.length);
 const layout=await evaluate("({width:innerWidth,scroll:document.documentElement.scrollWidth})");assert.ok(layout.scroll<=layout.width+1);
 // Real playback event: one advancing native sample, then pause and prove stability.
 if(times.length>1){
  await select("speed",2400);await evaluate("window.metroflowPresentation.setFrame(0);document.getElementById('play').click()");
  await retry(()=>evaluate("window.metroflowPresentation.currentFrame>0"));
  await evaluate("document.getElementById('play').click()");
  const held=await evaluate("window.metroflowPresentation.currentFrame");await wait(100);
  assert.equal(await evaluate("window.metroflowPresentation.currentFrame"),held);
  evidence.play_pause_verified=true;
 }
 await select("speed",1200);await select("direction",1);
 await inspectFrame(peak);evidence.reverse_direction_native_values_verified=true;
 await select("direction",0);
 for(let i=0;i<times.length;i++){
  evidence.checks.push(await inspectFrame(i));
  const filename="frames/frame_"+String(i).padStart(6,"0")+".png",saved=await capture(filename);
  if(i===overview){fs.copyFileSync(path.join(folder,filename),path.join(folder,"overview.png"));evidence.screenshots.overview={...saved,path:"overview.png",frame:i,time_s:times[i]};}
  if(i===peak){fs.copyFileSync(path.join(folder,filename),path.join(folder,"congestion.png"));evidence.screenshots.congestion={...saved,path:"congestion.png",frame:i,time_s:times[i],selection:"native left review.peak_frame_index"};}
  if(i===late){fs.copyFileSync(path.join(folder,filename),path.join(folder,"late.png"));evidence.screenshots.late={...saved,path:"late.png",frame:i,time_s:times[i]};}
  if(i%48===0)console.log(JSON.stringify({captured:i+1,total:times.length}));
 }
 // Real keyboard selection on the shared native range input.
 if(times.length>1){await evaluate("window.metroflowPresentation.setFrame(0);document.getElementById('timeline').focus()");await call("Input.dispatchKeyEvent",{type:"keyDown",key:"ArrowRight",code:"ArrowRight",windowsVirtualKeyCode:39});await call("Input.dispatchKeyEvent",{type:"keyUp",key:"ArrowRight",code:"ArrowRight",windowsVirtualKeyCode:39});assert.equal(await evaluate("window.metroflowPresentation.currentFrame"),1);evidence.keyboard_verified=true;}
 assert.equal(exceptions.length,0,JSON.stringify(exceptions).slice(0,2000));evidence.runtime_exceptions=0;evidence.frames=times.length;evidence.status="VERIFIED_NATIVE_PRESENTATION";

}
(async()=>{
 try{await main();}
 catch(error){console.error(error.stack||String(error));process.exitCode=1;evidence.status="FAILED";evidence.error=String(error);evidence.runtime_exceptions=exceptions.length;}
 finally{
  if(socket)socket.close();
  if(!exited){const closed=new Promise(r=>chrome.once("exit",r));chrome.kill("SIGTERM");await Promise.race([closed,wait(3000)]);}
  if(!exited){const closed=new Promise(r=>chrome.once("exit",r));chrome.kill("SIGKILL");await Promise.race([closed,wait(3000)]);}
  if(profile.startsWith(path.join(os.tmpdir(),"metroflow-review-chrome-"))){
   try{fs.rmSync(profile,{recursive:true,force:true,maxRetries:10,retryDelay:100});evidence.chrome_profile_cleanup="removed owned temporary profile";}
   catch(error){evidence.chrome_profile_cleanup="retained after browser exit: "+profile;evidence.cleanup_error=String(error);}
  }
  fs.writeFileSync(path.join(folder,evidence.status==="FAILED"?"browser_failure.json":"browser_validation.json"),JSON.stringify(evidence,null,2)+"\n");
  console.log(JSON.stringify({status:evidence.status,frames:evidence.frames,exceptions:evidence.runtime_exceptions,cleanup:evidence.chrome_profile_cleanup,screenshots:evidence.screenshots}));
 }
})();
