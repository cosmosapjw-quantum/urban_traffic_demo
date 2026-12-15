"use strict";
// Browser presentation verification and capture. Physics is read from native receipts.
const fs=require("node:fs"),os=require("node:os"),path=require("node:path"),assert=require("node:assert/strict");
const {spawn}=require("node:child_process"),{pathToFileURL}=require("node:url"),crypto=require("node:crypto");
const [inputArg,outputArg,widthArg="1920",heightArg="1080",mode="all"]=process.argv.slice(2);
assert.ok(inputArg&&outputArg,"usage: node tools/adaptive_routing/capture_detailed.cjs HTML OUTPUT_DIR [WIDTH HEIGHT [all|layout]]");
const input=path.resolve(inputArg),folder=path.resolve(outputArg),width=Number(widthArg),height=Number(heightArg);
assert.ok(["all","layout"].includes(mode));
assert.ok(!fs.existsSync(folder),"capture output directory already exists");
fs.mkdirSync(path.join(folder,"frames"),{recursive:true});
const html=fs.readFileSync(input,"utf8"),match=html.match(/<script id="native-data" type="application\/json">([\s\S]*?)<\/script>/);
assert.ok(match,"native HTML required");
const payload=JSON.parse(match[1]),times=payload.arms[0].frames.map(f=>f.time_s),sha=b=>crypto.createHash("sha256").update(b).digest("hex");
if(mode==="all")assert.ok(payload.class_stock.every(s=>s.status==="VERIFIED_MATCHED_REPLAY"&&!s.fixture_only),"verified replay receipts required");
const profile=fs.mkdtempSync(path.join(os.tmpdir(),"metroflow-detailed-chrome-"));
const log=fs.openSync(path.join(folder,"chrome.stderr"),"w");
const chrome=spawn("/usr/bin/google-chrome",["--headless=new","--disable-background-networking","--disable-default-apps","--disable-extensions","--no-first-run","--remote-debugging-address=127.0.0.1","--remote-debugging-port=0","--user-data-dir="+profile,"about:blank"],{stdio:["ignore","ignore",log]});
fs.closeSync(log);
let socket,exited=false,sequence=0,pending=new Map(),exceptions=[];
const wait=ms=>new Promise(r=>setTimeout(r,ms));chrome.on("exit",()=>exited=true);
const evidence={schema:"metroflow_detailed_review_browser_v1",input_html_sha256:sha(html),viewport:[width,height],checks:[],screenshots:{},responsive:[],runtime_exceptions:0,mode};
async function retry(f,n=180){for(let i=0;i<n;i++){try{const v=await f();if(v)return v;}catch(e){if(i===n-1)throw e;}if(exited)throw Error("Chrome exited");await wait(100);}throw Error("browser readiness timeout");}
function call(method,params={}){return new Promise((resolve,reject)=>{const id=++sequence,timer=setTimeout(()=>{pending.delete(id);reject(Error("CDP timeout "+method));},30000);pending.set(id,{resolve,reject,timer});socket.send(JSON.stringify({id,method,params}));});}
async function ev(expression){const r=await call("Runtime.evaluate",{expression,returnByValue:true,awaitPromise:true});if(r.exceptionDetails)throw Error(JSON.stringify(r.exceptionDetails));return r.result.value;}
async function capture(filename){const result=await call("Page.captureScreenshot",{format:"png",fromSurface:true});const bytes=Buffer.from(result.data,"base64");fs.writeFileSync(path.join(folder,filename),bytes);return {path:filename,bytes:bytes.length,sha256:sha(bytes)};}
const layoutExpression=`(()=>{
 const root=document.documentElement, viewport=[innerWidth,innerHeight];
 const bad=[],texts=[];
 for(const e of document.querySelectorAll("header,.controls,.notes,.panel,.panel-head,.metric,.map,.detail-box,.legend,.summary,.source-note,button,select,input,label")){
   const r=e.getBoundingClientRect();
   if(r.width===0||r.height===0||r.left<-.5||r.right>innerWidth+.5||r.top<-.5||r.bottom>innerHeight+.5)bad.push({tag:e.tagName,cls:e.className?.baseVal??e.className,id:e.id,rect:[r.left,r.top,r.right,r.bottom]});
 }
 const iterator=document.createTreeWalker(document.body,NodeFilter.SHOW_TEXT);
 let n;while(n=iterator.nextNode()){
   if(!n.textContent.trim()||n.parentElement.closest("script,style,select,svg"))continue;
   const e=n.parentElement;if(getComputedStyle(e).display==="none")continue;
   const range=document.createRange();range.selectNodeContents(n);
   for(const r of range.getClientRects()){
      if(r.width===0||r.height===0)continue;
      if(r.left<-.5||r.right>innerWidth+.5||r.top<-.5||r.bottom>innerHeight+.5)bad.push({text:n.textContent.slice(0,100),rect:[r.left,r.top,r.right,r.bottom]});
      const holder=e.closest(".metric,.detail-box,.summary,.controls,.legend,.notes,header,.source-note");
      if(holder){const p=holder.getBoundingClientRect();if(r.left<p.left-.5||r.right>p.right+.5||r.top<p.top-.5||r.bottom>p.bottom+.5)bad.push({text:n.textContent.slice(0,100),reason:"outside holder"});}
      texts.push({text:n.textContent.slice(0,80),left:r.left,right:r.right,top:r.top,bottom:r.bottom});
   }
 }
 const overlap=[];
 for(let i=0;i<texts.length;i++)for(let j=i+1;j<texts.length;j++){
  const a=texts[i],b=texts[j],w=Math.min(a.right,b.right)-Math.max(a.left,b.left),h=Math.min(a.bottom,b.bottom)-Math.max(a.top,b.top);
  if(w>2&&h>3)overlap.push([a.text,b.text]);
 }
 return {viewport,doc:[root.scrollWidth,root.scrollHeight],outside:bad,overlap,checkedTextRects:texts.length,svgSizes:[...document.querySelectorAll(".map")].map(x=>{let r=x.getBoundingClientRect();return[r.width,r.height]})};
})()`;
async function inspectFrame(index,video=true){
 const value=await ev("(()=>{window.metroflowPresentation.setFrame("+index+");return {index:window.metroflowPresentation.currentFrame,time:window.metroflowPresentation.currentTime,snapshot:window.metroflowPresentation.snapshot(),rendered:window.metroflowPresentation.linkRender(),clock:document.getElementById('clock').textContent,blocks:[...document.querySelectorAll('.map')].map(x=>x.querySelectorAll('.block').length),layout:"+layoutExpression+"};})()");
 assert.equal(value.index,index);assert.equal(value.time,times[index]);
 assert.deepEqual(value.blocks,[payload.city.blocks.length,payload.city.blocks.length]);
 for(let j=0;j<2;j++){
  const f=payload.arms[j].frames[index],s=payload.class_stock[j].frames[index],c=[0,0,0];
  for(const row of s.rows)for(let k=0;k<3;k++)c[k]+=row[k];
  const toInt=x=>Number(x.replaceAll(",",""));
  assert.deepEqual(value.snapshot[j].counts.map(toInt),[f.total_atoms,f.total_pending,...c]);
  assert.equal(value.snapshot[j].links,payload.arms[j].link_count);
  assert.equal(value.snapshot[j].visible,payload.arms[j].link_count);
  const expected=s.rows.map((row,i)=>{
   const total=row[0]+row[1]+row[2],k=f.link_metrics[i][0];
   const bin=k===0?0:k<=10?1:k<=40?2:k<=100?3:k<=200?4:5;
   return [total,bin,true,row[1]>0,row[2]>0,["#aab8b6","#23877f","#dca341","#df8447","#bf4355","#731f47"][bin]];
  });
  assert.deepEqual(value.rendered[j],expected);
 }
 if(video){
  assert.ok(value.layout.doc[0]<=width+1&&value.layout.doc[1]<=height+1,JSON.stringify(value.layout).slice(0,6000));
  assert.equal(value.layout.outside.length,0,JSON.stringify(value.layout.outside).slice(0,6000));
  assert.equal(value.layout.overlap.length,0,JSON.stringify(value.layout.overlap).slice(0,6000));
 }
 return {frame:index,time_s:times[index],snapshot:value.snapshot,all_link_bins_and_class_markers_match:true,layout:value.layout};
}
async function change(id,value){await ev("(()=>{const e=document.getElementById("+JSON.stringify(id)+");e.value="+JSON.stringify(String(value))+";e.dispatchEvent(new Event('change',{bubbles:true}));return true})()");}
async function viewport(w,h){await call("Emulation.setDeviceMetricsOverride",{width:w,height:h,deviceScaleFactor:1,mobile:false});await wait(80);}
async function main(){
 const port=await retry(()=>{const f=path.join(profile,"DevToolsActivePort");return fs.existsSync(f)&&fs.readFileSync(f,"utf8").split("\n")[0];});
 const targets=await (await fetch("http://127.0.0.1:"+port+"/json/list")).json();
 socket=new WebSocket(targets.find(x=>x.type==="page").webSocketDebuggerUrl);
 await new Promise((res,rej)=>{socket.addEventListener("open",res,{once:true});socket.addEventListener("error",rej,{once:true});});
 socket.addEventListener("message",event=>{const value=JSON.parse(event.data);if(value.method==="Runtime.exceptionThrown")exceptions.push(value.params);if(value.id&&pending.has(value.id)){const p=pending.get(value.id);pending.delete(value.id);clearTimeout(p.timer);value.error?p.reject(Error(JSON.stringify(value.error))):p.resolve(value.result);}});
 await call("Page.enable");await call("Runtime.enable");await viewport(width,height);
 await call("Page.navigate",{url:pathToFileURL(input).href});
 await retry(()=>ev("document.documentElement.dataset.ready==='true'"));
 assert.equal(await ev("window.metroflowPresentation.frameCount"),times.length);
 const peak=payload.arms[0].review.peak_frame_index,indices=mode==="layout"?[0,15,peak,times.length-1]:times.map((_,i)=>i);
 for(const i of indices){
   evidence.checks.push(await inspectFrame(i));
   const filename="frames/frame_"+String(i).padStart(6,"0")+".png",saved=await capture(filename);
   if(i===0||i===15||i===peak||i===times.length-1){const name=i===0?"first":i===15?"overview":i===peak?"congestion":"last";fs.copyFileSync(path.join(folder,filename),path.join(folder,name+".png"));evidence.screenshots[name]={...saved,path:name+".png",frame:i,time_s:times[i]};}
   if(i%12===0)console.log(JSON.stringify({captured:i+1,total:times.length}));
 }
 // Inspect class and directional controls using actual nonempty traffic.
 await ev("window.metroflowPresentation.setFrame("+peak+")");
 for(const k of ["0","1","2"]){
  await change("metric",k);
  const actual=await ev("window.metroflowPresentation.linkRender()");
  for(let j=0;j<2;j++)for(let i=0;i<actual[j].length;i++){
   const frame=payload.class_stock[j].frames[peak],row=frame.rows[i],d=frame.density_by_class[i][Number(k)];
   const bin=d===0?0:d<=10?1:d<=40?2:d<=100?3:d<=200?4:5;
   assert.deepEqual(actual[j][i],[row[Number(k)],bin,true,k==="1"&&row[1]>0,k==="2"&&row[2]>0,["#aab8b6","#23877f","#dca341","#df8447","#bf4355","#731f47"][bin]]);
  }
 }
 await change("metric","all");await change("direction","1");
 const reversed=await ev("window.metroflowPresentation.snapshot()");
 assert.deepEqual(reversed.map(s=>s.visible),payload.arms.map(a=>a.links.filter(l=>l.direction===1).length));
 await change("direction","both");await ev("document.getElementById('zoom').click()");assert.ok(await ev("window.metroflowPresentation.zoomed"));await ev("document.getElementById('reset').click()");assert.ok(!await ev("window.metroflowPresentation.zoomed"));
 // Additional detail image at the actual strongest transit/freight occupancy link.
 let best={count:-1,frame:0,id:payload.arms[0].links[0].id};
 for(let k=0;k<times.length;k++)for(let j=0;j<2;j++)for(let i=0;i<payload.class_stock[j].frames[k].rows.length;i++){
   const row=payload.class_stock[j].frames[k].rows[i], count=row[1]+row[2];
   if(count>best.count)best={count,frame:k,id:payload.arms[j].links[i].id};
 }
 await ev("window.metroflowPresentation.setFrame("+best.frame+")");await change("link-select",best.id);
 await ev("document.getElementById('zoom').click()");
 const detailLayout=await ev(layoutExpression);assert.ok(detailLayout.doc[0]<=width+1&&detailLayout.doc[1]<=height+1&&!detailLayout.outside.length&&!detailLayout.overlap.length,JSON.stringify(detailLayout).slice(0,4000));
 evidence.screenshots.detail={...await capture("detail_zoom.png"),...best,time_s:times[best.frame],selection:"maximum contemporaneous freight plus bus-leg stock on a directed link"};
 await ev("document.getElementById('reset').click()");
 const link=payload.arms[0].links[100].id,block=payload.city.blocks[3].id;
 await change("link-select",link);await change("block-select",block);
 assert.ok((await ev("window.metroflowPresentation.snapshot()")).every(s=>s.selectedLink===link&&s.selectedBlock===block));
 await change("speed","2400");await ev("window.metroflowPresentation.setFrame(0);document.getElementById('play').click()");
 await retry(()=>ev("window.metroflowPresentation.currentFrame>0"));
 await ev("document.getElementById('play').click()");const held=await ev("window.metroflowPresentation.currentFrame");await wait(150);assert.equal(await ev("window.metroflowPresentation.currentFrame"),held);
 await change("speed","1200");await ev("window.metroflowPresentation.setFrame(0);document.getElementById('timeline').focus()");
 await call("Input.dispatchKeyEvent",{type:"keyDown",key:"ArrowRight",code:"ArrowRight",windowsVirtualKeyCode:39});await call("Input.dispatchKeyEvent",{type:"keyUp",key:"ArrowRight",code:"ArrowRight",windowsVirtualKeyCode:39});assert.equal(await ev("window.metroflowPresentation.currentFrame"),1);
 evidence.interactions={class_filters:true,both_directions:true,zoom_reset:true,link_block_selection:true,play_pause:true,keyboard:true};
 for(const [w,h] of [[1280,800],[390,844],[320,740]]){
  await viewport(w,h);const l=await ev(layoutExpression);assert.ok(l.doc[0]<=w+1,JSON.stringify(l).slice(0,3000));
  evidence.responsive.push({viewport:[w,h],doc:l.doc,scrolling_vertical:true,horizontal_overflow:false});await capture("layout_"+w+".png");
 }
 await viewport(width,height);
 assert.equal(exceptions.length,0,JSON.stringify(exceptions).slice(0,3000));evidence.frames=indices.length;evidence.status=mode==="all"?"VERIFIED_NATIVE_PRESENTATION":"VERIFIED_LAYOUT_FIXTURE";
}
(async()=>{try{await main();}catch(error){console.error(error.stack||String(error));process.exitCode=1;evidence.status="FAILED";evidence.error=String(error);}
finally{if(socket)socket.close();if(!exited){const p=new Promise(r=>chrome.once("exit",r));chrome.kill("SIGTERM");await Promise.race([p,wait(3000)]);}
if(!exited){const p=new Promise(r=>chrome.once("exit",r));chrome.kill("SIGKILL");await Promise.race([p,wait(3000)]);}
if(exited){try{fs.rmSync(profile,{recursive:true,force:true,maxRetries:3,retryDelay:150});evidence.profile_cleanup="removed";}catch(error){evidence.profile_cleanup=String(error);}}evidence.runtime_exceptions=exceptions.length;fs.writeFileSync(path.join(folder,"browser_validation.json"),JSON.stringify(evidence,null,2)+"\n");console.log(JSON.stringify({status:evidence.status,frames:evidence.frames}));}})();
