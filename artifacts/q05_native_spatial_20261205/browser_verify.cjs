"use strict";
const fs=require("node:fs"),os=require("node:os"),path=require("node:path");
const {spawn}=require("node:child_process"),{pathToFileURL}=require("node:url");
const assert=require("node:assert/strict");
const folder=path.resolve(__dirname,"spatial"),profile=fs.mkdtempSync(path.join(os.tmpdir(),"metroflow-spatial-chrome-"));
const wait=ms=>new Promise(r=>setTimeout(r,ms));
const captureFolder=path.join(__dirname,"browser");fs.mkdirSync(captureFolder,{recursive:true});
const err=fs.openSync(path.join(captureFolder,"chrome.stderr"),"w");
const chrome=spawn("/usr/bin/google-chrome",["--headless=new","--disable-background-networking","--disable-default-apps",
 "--disable-extensions","--no-first-run","--remote-debugging-address=127.0.0.1","--remote-debugging-port=0",
 "--user-data-dir="+profile,"about:blank"],{stdio:["ignore","ignore",err]});
let socket,exited=false;chrome.on("exit",()=>{exited=true;});fs.closeSync(err);
const evidence={schema:"metroflow-q05-browser-verification-v1",chrome_process:"isolated headless profile; no user profile",checks:[]};
let seq=0,pending=new Map(),exceptions=[];
async function retry(f,limit=150){for(let i=0;i<limit;i++){try{const v=await f();if(v)return v;}catch(_){}if(exited)throw Error("headless Chrome exited");await wait(100);}throw Error("browser timeout");}
function call(method,params={}){
 return new Promise((resolve,reject)=>{
  const id=++seq,timer=setTimeout(()=>{pending.delete(id);reject(Error("CDP timeout "+method));},15000);
  pending.set(id,{resolve,reject,timer});socket.send(JSON.stringify({id,method,params}));
 });
}
async function evaluate(expression){
 const r=await call("Runtime.evaluate",{expression,returnByValue:true,awaitPromise:true});
 if(r.exceptionDetails)throw Error(JSON.stringify(r.exceptionDetails));
 return r.result.value;
}
async function open(name,width,height){
 await call("Emulation.setDeviceMetricsOverride",{width,height,deviceScaleFactor:1,mobile:false});
 const u=pathToFileURL(path.join(folder,name+".html")).href;
 await call("Page.navigate",{url:u});
 await retry(async()=>await evaluate("location.href=== "+JSON.stringify(u)+" && document.documentElement.dataset.ready==='true'"));
 const layout=await evaluate("({width:innerWidth,scroll:document.documentElement.scrollWidth,height:innerHeight,view:document.getElementById('map').getBoundingClientRect().width})");
 assert.equal(layout.width,width);assert.ok(layout.scroll<=width+1,JSON.stringify(layout));assert.ok(layout.view>100);
 return layout;
}
function decode(p,i){let a=[];for(let j=0;j<=i;j++){const f=p.frames[j];if(f.encoding==="dense")a=f.rows.map(r=>[...r]);else for(const [k,row] of f.rows)a[k]=[...row];}return a;}
async function choose(id,value){await evaluate("(()=>{const e=document.getElementById("+JSON.stringify(id)+");e.value="+JSON.stringify(String(value))+";e.dispatchEvent(new Event('change',{bubbles:true}));return true})()");}
async function frameCheck(p,j){
 await choose("frame",j);
 const f=p.frames[j],v=await evaluate("({frame:document.getElementById('frame').value,atoms:document.getElementById('total-atoms').textContent,pending:document.getElementById('total-pending').textContent,state:document.getElementById('state').textContent,observed:document.getElementById('observed').textContent})");
 assert.equal(v.frame,String(j));assert.equal(v.atoms,String(f.total_atoms));assert.equal(v.pending,String(f.total_pending));
 assert.equal(v.state,f.state_sha256);assert.ok(v.observed.includes(String(f.time_s)+" s"));assert.ok(v.observed.includes("no interpolation"));
 return v;
}
async function linkCheck(p,j,dir){
 await choose("direction",dir);
 const rows=decode(p,j),ids=p.links.map((l,i)=>[l,i]).filter(([l])=>l.direction===dir);
 assert.ok(ids.length);
 const active=await evaluate("document.querySelectorAll('#active polyline').length");assert.equal(active,ids.length);
 const index=(ids.find(([,i])=>rows[i][0]>0)||ids[0])[1];
 // Actual browser click event on the selected directed polyline.
 await evaluate("(()=>{document.querySelector('#active [data-link=\""+index+"\"]').dispatchEvent(new MouseEvent('click',{bubbles:true}));return true})()");
 const r=rows[index],l=p.links[index];
 const result=await evaluate("({selected:document.getElementById('link').value,id:document.getElementById('selected-id').textContent,tail:document.getElementById('tail').textContent,head:document.getElementById('head').textContent,atoms:document.getElementById('link-atoms').textContent,pending:document.getElementById('link-pending').textContent,entered:document.getElementById('link-entered').textContent,exited:document.getElementById('link-exited').textContent,selectedPaths:document.querySelectorAll('#active .selected').length})");
 assert.deepEqual(result,{selected:String(index),id:l.id,tail:l.tail,head:l.head,atoms:String(r[0]),pending:String(r[1]),entered:String(r[2]),exited:String(r[3]),selectedPaths:1});
 return {direction:dir,index,active,atom_count:r[0],id:l.id};
}
async function screenshot(name){
 const r=await call("Page.captureScreenshot",{format:"png",fromSurface:true});
 const out=path.join(captureFolder,name+".png");fs.writeFileSync(out,Buffer.from(r.data,"base64"));return path.basename(out);
}
async function main(){
 const dev=await retry(()=>{const p=path.join(profile,"DevToolsActivePort");return fs.existsSync(p)&&fs.readFileSync(p,"utf8").split("\n")[0];});
 const targets=await (await fetch("http://127.0.0.1:"+dev+"/json/list")).json();
 socket=new WebSocket(targets.find(x=>x.type==="page").webSocketDebuggerUrl);
 await new Promise((resolve,reject)=>{socket.addEventListener("open",resolve,{once:true});socket.addEventListener("error",reject,{once:true});});
 socket.addEventListener("message",e=>{const o=JSON.parse(e.data);
  if(o.method==="Runtime.exceptionThrown")exceptions.push(o.params);
  if(o.id&&pending.has(o.id)){const p=pending.get(o.id);pending.delete(o.id);clearTimeout(p.timer);o.error?p.reject(Error(JSON.stringify(o.error))):p.resolve(o.result);}
 });
 await call("Page.enable");await call("Runtime.enable");
 const p=JSON.parse(fs.readFileSync(path.join(folder,"valley_fresh.json"),"utf8"));
 for(const [w,h] of [[1280,800],[800,900],[375,812]]){
  const layout=await open("valley_fresh",w,h);
  const fchecks=[];
  for(const j of [0,1,2,3])fchecks.push(await frameCheck(p,j));
  const directions=[await linkCheck(p,3,0),await linkCheck(p,3,1)];
  await choose("direction",0);
  await evaluate("document.getElementById('frame').focus()");
  const focus=await evaluate("document.activeElement.id");assert.equal(focus,"frame");
  // Keyboard-controlled selection, native select behavior.
  await call("Input.dispatchKeyEvent",{type:"keyDown",key:"ArrowUp",code:"ArrowUp",windowsVirtualKeyCode:38});
  await call("Input.dispatchKeyEvent",{type:"keyUp",key:"ArrowUp",code:"ArrowUp",windowsVirtualKeyCode:38});
  const selectedAfterKey=await evaluate("document.getElementById('frame').value");assert.equal(selectedAfterKey,"2");
  await frameCheck(p,3);
  const contrast=await evaluate("(()=>{const s=getComputedStyle(document.documentElement);const hex=k=>s.getPropertyValue(k).trim();const lum=h=>{const a=h.slice(1).match(/../g).map(x=>parseInt(x,16)/255).map(v=>v<=.04045?v/12.92:((v+.055)/1.055)**2.4);return .2126*a[0]+.7152*a[1]+.0722*a[2]};const ratio=(a,b)=>(Math.max(lum(a),lum(b))+.05)/(Math.min(lum(a),lum(b))+.05);return {ink:ratio(hex('--ink'),'#ffffff'),muted:ratio(hex('--muted'),'#ffffff'),focus:ratio(hex('--focus'),'#ffffff'),empty:ratio(hex('--empty'),'#edf1f4'),low:ratio(hex('--low'),'#edf1f4'),mid:ratio(hex('--mid'),'#edf1f4'),high:ratio(hex('--high'),'#edf1f4')}})()");
  assert.ok(contrast.ink>=4.5&&contrast.muted>=4.5&&contrast.focus>=3);
  assert.ok(["empty","low","mid","high"].every(k=>contrast[k]>=3),JSON.stringify(contrast));
  assert.ok((await evaluate("document.getElementById('time-context').textContent")).includes("Native minute-sample envelope"));
  const image=await screenshot("valley_"+w+"x"+h);
  evidence.checks.push({case:"valley_fresh",viewport:[w,h],layout,frames:fchecks,directions,focus,keyboard_selected: selectedAfterKey,contrast,screenshot:image});
 }
 for(const name of ["river","coastal","valley"]){
  const p=JSON.parse(fs.readFileSync(path.join(folder,name+".json"),"utf8"));
  const layout=await open(name,1280,800);
  assert.equal(await evaluate("document.getElementById('frame').disabled"),true);
  assert.equal(await evaluate("document.getElementById('frame').options.length"),1);
  const f=await frameCheck(p,0);
  assert.ok((await evaluate("document.getElementById('missing').textContent")).includes("86400"));
  const direction=await linkCheck(p,0,0);
  evidence.checks.push({case:name,viewport:[1280,800],layout,frame:f,direction,single_frame_disabled:true});
 }
 assert.equal(exceptions.length,0,JSON.stringify(exceptions).slice(0,1000));
 evidence.status="PASS_SCOPED_BROWSER_INTERACTIONS";evidence.runtime_exceptions=exceptions.length;
 fs.writeFileSync(path.join(captureFolder,"verification.json"),JSON.stringify(evidence,null,2)+"\n");
 console.log(JSON.stringify({status:evidence.status,checks:evidence.checks.length,exceptions:exceptions.length,screenshots:evidence.checks.filter(x=>x.screenshot).map(x=>x.screenshot)}));
}
(async()=>{try{await main();}catch(e){console.error(e.stack||String(e));process.exitCode=1;evidence.status="FAILED";evidence.error=String(e);fs.writeFileSync(path.join(captureFolder,"verification_failure.json"),JSON.stringify(evidence,null,2)+"\n");}finally{
 if(socket)socket.close();
 chrome.kill("SIGTERM");
 await Promise.race([new Promise(r=>chrome.once("exit",r)),wait(3000)]);
 if(!exited)chrome.kill("SIGKILL");
 // Remove only the newly allocated isolated Chrome profile.
 if(profile.startsWith(path.join(os.tmpdir(),"metroflow-spatial-chrome-")))fs.rmSync(profile,{recursive:true,force:true});
}})();
