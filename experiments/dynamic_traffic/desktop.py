"""MetroFlow paired native desktop viewer. Rust receipts only. No network or HTML."""
import argparse, csv, gzip, json, lzma, math, os, subprocess, sys, time
from pathlib import Path
from functools import lru_cache
from PIL import Image, ImageDraw, ImageFont

ROOT=Path(__file__).resolve().parent
CITIES=[("river_weekday_s17","polycentric_river_s17","하천형","평일","다핵 도시"),
        ("coastal_weekend_s41","coastal_port_s41","해안형","주말","항만 도시"),
        ("valley_weekday_s7","valley_city_s7","계곡형","평일","선형 도시")]
W,H=1920,1080
INK="#10283a";MUT="#496071";LIGHT="#dae3e7";BG="#eff3f5";WHITE="#ffffff"
BLUE="#2958b0";TEAL="#007d76";RED="#d04628";GOLD="#ffa85a";CYAN="#58dfc1"
class Palette:
    land="#e8eadd"
    water="#a6d5e6"
    parks="#bfd9bf"
    uses={"residential":"#e5dbcb","commercial":"#d3c5c7","industrial":"#c1c6d0","mixed":"#efd4af","open_space":"#c3dab7","buffer":"#c8dabc"}
    blocks={"residential":"#c4b7a8","commercial":"#b396a2","industrial":"#95a0b1","mixed":"#ccab84"}

@lru_cache(None)
def font(sz,bold=False,num=False):
    if num:
        p=Path("/usr/share/fonts/truetype/dejavu/DejaVuSans"+("-Bold" if bold else "")+".ttf")
        if p.exists():return ImageFont.truetype(str(p),sz,layout_engine=ImageFont.Layout.BASIC)
    base=Path("/usr/share/fonts/opentype/noto")
    file=os.environ.get("METROFONT_BOLD" if bold else "METROFONT",str(base/("NotoSansCJK-Bold.ttc" if bold else "NotoSansCJK-Regular.ttc")))
    return ImageFont.truetype(file,sz,index=1 if file.endswith(".ttc") else 0,layout_engine=ImageFont.Layout.BASIC)
def label(d,x,y,st,sz=20,col=INK,b=False,a="lm",n=False,halo=0):
    d.text((int(x),int(y)),str(st),font=font(sz,b,n),fill=col,anchor=a,stroke_width=halo,stroke_fill=WHITE)
def rr(d,box,c,r=12,stroke=None,w=1):d.rounded_rectangle(box,radius=r,fill=c,outline=stroke,width=w)
def tick(t):return f"{int(t)//3600:02}:{(int(t)%3600)//60:02}"
def arrow(d,x,y,dx,dy,col,L=7):
    t=math.atan2(dy,dx)
    d.polygon([(x+L*math.cos(t+u),y+L*math.sin(t+u)) for u in [0,2.36,-2.36]],fill=col)
def veh(d,x,y,i,col):
    if i==0:
        d.polygon([(x+1,y+9),(x+5,y+6),(x+10,y),(x+22,y),(x+28,y+6),(x+34,y+8),(x+34,y+15),(x,y+15)],fill=col)
        d.polygon([(x+8,y+6),(x+12,y+2),(x+21,y+2),(x+25,y+6)],fill=WHITE)
    elif i==1:
        rr(d,(x,y-2,x+22,y+14),col,2)
        d.polygon([(x+24,y+2),(x+31,y+2),(x+36,y+9),(x+36,y+14),(x+24,y+14)],fill=col)
        d.rectangle((x+26,y+5,x+30,y+8),fill=WHITE)
    else:
        rr(d,(x,y-2,x+38,y+15),col,3)
        for u in [3,10,17,24,31]:d.rectangle((x+u,y+1,x+u+4,y+6),fill=WHITE)
    for k in [7,28]:d.ellipse((x+k-4,y+11,x+k+4,y+19),fill=INK,outline=WHITE,width=1)
def lerp(a,b,t):return (a[0]+t*(b[0]-a[0]),a[1]+t*(b[1]-a[1]))
def xyplus(p,q):return p[0]+q[0],p[1]+q[1]
def sub(a,b):return a[0]-b[0],a[1]-b[1]
def road_shape(path):
    legs=[math.dist(x,y) for x,y in zip(path,path[1:])]
    ln=sum(legs);u=ln/2
    for j,r in enumerate(legs):
        if r>0 and u<=r:
            p,q=path[j:j+2]
            return lerp(p,q,u/r),math.atan2(q[1]-p[1],q[0]-p[0])
        u-=r
    return path[0],0

class Pair:
    def __init__(self,idx,*,root=ROOT):
        self.idx=idx
        self.key,geo,self.name,self.day,self.title=CITIES[idx]
        self.base=root/self.key/"view"
        with gzip.open(self.base/"replay.json.gz","rt") as g:self.data=json.load(g)
        with lzma.open(root/"maps"/f"primary_{geo}.json.xz","rt") as g:self.map=json.load(g)
        with open(self.base/"changes.csv") as g:self.changes=list(csv.DictReader(g))
        self.bus=False
        with open(root/self.key/"source"/"mm.json") as fp:self.mm=json.load(fp)
        self.service=self.mm["service"]
        self.passengers=[]
        for arm in ("base","alt"):
            with open(root/self.key/(arm+".controls.json")) as fp:self.passengers.append(json.load(fp)["multimodal"]["by_mode"]["transit"])
        self.arms=self.data["arms"]
        self.d=self.data["design"]; self.b=self.d["b"]; self.k=self.d["new"]
        self.nodes=self.data["nodes"];self.links=self.data["links"]
        self.raw=self.map["roadmap"];self.land=self.map["landscape"]
        self.coords={p["id"]:p["xyz"][:2] for p in self.raw["nodes"]}
        self.routes={q["id"]:q for q in self.raw["sections"]}
        self.polys=[]
        for i,link in enumerate(self.links):
            name,tail,head=link[:3]
            if i==self.k:
                x,y=self.d["xy"];v=sub(y,x)
                # A schematic two-segment alignment, with the prescribed length.
                h=math.sqrt(1.08**2-1)/2
                side= -1 if self.idx in (1,2) else 1
                mid=xyplus(lerp(x,y,.5),(side*h*v[1],-side*h*v[0]))
                z=[x,mid,y]
            else:
                sec=self.routes[name.rsplit("|",1)[0]]
                z=[p[:2] for p in sec["points"]]
                if sec["start"]!=self.nodes[tail][0]:z.reverse()
            self.polys.append(z)
        self.focus=lerp(road_shape(self.polys[self.b])[0],road_shape(self.polys[self.k])[0],.5)
        self.zoom=1.;self.center=(4000.,4000.);self.selected=None;self.layer="flow"
        self.boxes=[(32,185,632,747),(976,185,1576,747)]
        self.redraw()
    def redraw(self):
        self.panes=[]
        for side in range(2):
            self.panes.append(Panel(self,side,600,562,self.center,8050/self.zoom,False))
            self.panes.append(Panel(self,side,280,252,self.focus,1480 if self.idx==0 else 1080,True))
        self.back=self.baseframe()
    def baseframe(self):
        im=Image.new("RGB",(W,H),BG);d=ImageDraw.Draw(im)
        d.rectangle((0,0,W,97),fill=INK)
        for j in [0,1,2]:
            x=35+12*j
            d.line([(x,64),(x+8,52),(x+8,39),(x+17,27)],fill=[CYAN,WHITE,GOLD][j],width=6)
        label(d,100,49,"MetroFlow",33,WHITE,True,n=True)
        d.line((340,23,340,75),fill="#456173",width=2)
        label(d,370,49,self.name+"  "+self.title,34,WHITE,True)
        label(d,667,50,f"{self.day}  /  10만 명  /  합성 도로망",22,"#bed1dc")
        label(d,1290,49,"우회로 개통 전후",23,WHITE,True,a="rm")
        label(d,1508,49,"5분 관측",21,"#a4c3d5",a="rm")
        for side,(x,y,r,b) in enumerate(self.boxes):
            color=[BLUE,TEAL][side]
            rr(d,(x-9,116,x+897,762),WHITE,16)
            rr(d,(x+7,132,x+51,170),color,9)
            label(d,x+29,151,"AB"[side],22,WHITE,True,"mm",True)
            label(d,x+68,149,["기존 도로망","우회로 개통"][side],26,INK,True)
            label(d,x+593,150,["기존 병목  ●","기존 병목  +  우회로"][side],18,[RED,TEAL][side],True,"rm")
            col=x+612
            label(d,col+4,151,"병목 확대",21,INK,True)
            label(d,col+274,152,"화살표는 진행 방향",15,MUT,False,"rm")
            label(d,col+4,464,"직전 5분 통과",18,MUT,True)
            for j,(st,c) in enumerate([("기존 구간",RED),("우회로",TEAL),("단면 순방향",INK)]):
                yy=504+43*j
                d.ellipse((col+5,yy-5,col+15,yy+5),fill=c)
                label(d,col+26,yy,st,20,INK)
            d.line((col+4,621,col+273,621),fill=LIGHT,width=2)
            label(d,col+4,652,"도로 위 차량",19,MUT)
            label(d,col+4,692,"진입 대기",19,MUT)
            label(d,col+4,731,"누적 대기",19,MUT)
        rr(d,(23,779,1240,1034),WHITE,14)
        label(d,48,811,"병목 구간 24시간 통과량",23,INK,True)
        label(d,346,814,"대 / 5분",17,MUT)
        for j,(name,cl) in enumerate([("기존 구간 A",BLUE),("기존 구간 B",RED),("우회로 B",TEAL)]):
            x=489+169*j;d.line((x,813,x+27,813),fill=cl,width=4);label(d,x+38,812,name,17,INK)
        label(d,1216,813,"전체 기록",16,MUT,False,"rm")
        self.chart=(93,848,1196,984);x,y,r,b=self.chart
        peak=max(self.arms[j]["summary"]["peak"] for j in range(2))
        lim=math.ceil(peak/50)*50
        for j in range(3):
            yy=b-(b-y)*j/2
            label(d,x-12,yy,f"{int(lim*j/2)}",16,MUT,False,"rm",True)
            d.line((x,yy,r,yy),fill=LIGHT)
        for j in range(9):
            xx=x+(r-x)*j/8;label(d,xx,1006,f"{3*j:02}:00",15,MUT,False,"mm",True)
            d.line((xx,y,xx,b),fill="#e8edf0",width=1)
        self.curves=[]
        for ai,kind,cl in [(0,"m",BLUE),(1,"m",RED),(1,"b",TEAL)]:
            pts=[(x+(r-x)*(i+1)/288,b-(b-y)*min(1,z[kind]/lim)) for i,z in enumerate(self.arms[ai]["frames"])]
            self.curves.append((pts,cl));d.line(pts,fill=cl,width=3,joint="curve")
        rr(d,(1257,779,1897,1034),WHITE,14)
        label(d,1280,811,"차종별 현재 대수",23,INK,True)
        label(d,1874,812,"진입 대기 포함",17,MUT,False,"rm")
        for j,st in enumerate(["승용차","화물차","버스"]):
            x=1427+148*j;veh(d,x-41,852,j,"#526e80");label(d,x+5,858,st,18,INK,True)
        d.line((1279,884,1871,884),fill=LIGHT,width=2)
        for j,st in enumerate(["A   기존","B   개통"]):label(d,1281,916+j*46,st,20,[BLUE,TEAL][j],True)
        label(d,1281,1006,"누적 유출  B − A",18,MUT)
        for j,(c,name) in enumerate([("#e5dbcb","주거"),("#bc95ab","상업"),("#95a0b1","산업"),("#b9d3ab","녹지"),("#95cbdf","수역")]):
            x=30+j*96;rr(d,(x,1050,x+18,1068),c,3);label(d,x+25,1058,name,16,INK)
        label(d,536,1058,"도로 색",16,MUT,True)
        for j,cl in enumerate(COLORS):d.rectangle((608+28*j,1052,634+28*j,1064),fill=cl)
        label(d,765,1058,"통과 1 → 60대 이상 / 5분" if self.layer=="flow" else "재고 1 → 10대 이상",16,MUT)
        label(d,1882,1058,"건물·우회선 도식  ·  누적 대기 단위는 차량·시간  ·  점선은 집계 단면",16,MUT,False,"rm")
        return im
    def render(self,i):
        im=self.back.copy();d=ImageDraw.Draw(im)
        label(d,1878,49,tick(self.arms[0]["frames"][i]["t"]),51,WHITE,True,"rm",True)
        label(d,1596,49,f"{i+1:03}/288",17,CYAN,False,"mm",True)
        for side,(x,y,r,b) in enumerate(self.boxes):
            f=self.arms[side]["frames"][i];col=x+612
            im.paste(self.panes[2*side].paint(f),(x,y))
            im.paste(self.panes[2*side+1].paint(f),(col,y))
            for j,(key,c) in enumerate([("m",RED),("b",TEAL),("fw",INK)]):
                label(d,col+272,504+j*43,"—" if j==1 and side==0 else f"{f[key]:,}",28,c,True,"rm",True)
            for key,yy in zip(["total","pending","wait"],[652,692,731]):
                st=f"{f[key]:,.3f}" if key=="wait" else f"{f[key]:,}"
                label(d,col+272,yy,st,24,INK,True,"rm",True)
            for j,num in enumerate(f["mix"]):
                label(d,1441+148*j,916+46*side,f"{num:,}",25,[BLUE,TEAL][side],True,"mm",True)
        label(d,1872,1006,f"{int(self.changes[i]['delta_exits']):+,}",22,INK,True,"rm",True)
        xx=self.curves[0][0][i][0]
        d.line((xx,843,xx,985),fill=INK,width=2)
        for pts,cl in self.curves:
            x,y=pts[i];d.ellipse((x-5,y-5,x+5,y+5),fill=cl,outline=WHITE,width=1)
        if self.bus:self.bus_info(d)
        return im
    def bus_info(self,d):
        rr(d,(23,779,1240,1034),WHITE,14)
        label(d,48,810,"대중교통   /   하루 전체",23,INK,True)
        label(d,1216,811,f"정류장 {self.service['stops']}곳   ·   운행 {self.service['runs']:,}회   ·   정류장 위치는 계획 기준",18,MUT,False,"rm")
        for x,t in [(450,"완료 / 요청"),(706,"평균 소요 (초)"),(934,"평균 대기 (초)"),(1206,"승차 거절 경험 (명)")]:
            label(d,x,861,t,18,MUT,True,"rm")
        for side,tr in enumerate(self.passengers):
            y=909+side*46;c=[BLUE,TEAL][side]
            label(d,49,y,["A   기존","B   개통"][side],21,c,True)
            for x,t in [(450,f"{tr['completed']:,} / {tr['requested']:,}"),(706,f"{tr['door_to_door_s']['mean']:,.3f}"),(934,f"{tr['wait_s']['mean']:,.3f}"),(1206,f"{tr['persons_denied_at_least_once']:,}")]:
                label(d,x,y,t,24,c,True,"rm",True)
        label(d,48,1003,"보라색은 운행 경로, 원은 정류장  ·  지도에 표시한 버스 경로는 시간표상의 경로이며 승객 통계는 완료 편도 기준",17,MUT)
    def final(self):
        im=self.render(287);d=ImageDraw.Draw(im)
        a,b=(z["summary"] for z in self.arms)
        rr(d,(21,117,1898,761),INK,15)
        label(d,64,171,"하루 동안 달라진 교통량",36,WHITE,True)
        label(d,1846,173,"동일 수요  /  방향별 집계  /  24시간",23,CYAN,True,"rm")
        for x,s in [(76,"측정 항목"),(985,"A   기존"),(1395,"B   개통"),(1810,"변화량   B − A")]:
            label(d,x,241,s,24,"#abc8d7",True,"lm" if x<500 else "rm")
        for j,(name,k,prec) in enumerate([("기존 병목 구간  (회)","original",0),("우회로  (회)","bypass",0),("단면 순방향 합계  (회)","forward",0),("기존 구간 최대 통과량  (대 / 5분)","peak",0),("진입 및 교차로 대기  (차량·시간)","wait_h",3),("통행 출발부터 도로 유출까지  (차량·시간)","road_time_h",3)]):
            yy=308+64*j
            d.line((72,yy-32,1810,yy-32),fill="#365063")
            label(d,76,yy,name,25,WHITE,True)
            for x,v in [(985,a[k]),(1395,b[k])]:label(d,x,yy,f"{v:,.{prec}f}",28,WHITE,True,"rm",True)
            v=self.data["delta"][k]["delta"] if k!="bypass" else b[k]
            label(d,1810,yy,f"{v:+,.{prec}f}" if v else "0",30,CYAN if v else GOLD,True,"rm",True)
        label(d,74,708,"우회로 이용량과 단면 통과량의 증가는 서로 다른 양이다.   한 도시의 하루를 고정한 모의실험으로, 장기 수요 반응은 포함하지 않았다.",23,"#c2dae8")
        return im

COLORS=["#508bbb","#2565aa","#594699","#c04479","#bc3824"]
class Panel:
    def __init__(self,p,side,w,h,center,span,inset):
        self.p=p;self.side=side;self.w=w;self.h=h;self.inset=inset
        self.scale=s=h/span
        def proj(pt):return ((pt[0]-center[0])*s+w/2,(center[1]-pt[1])*s+h/2)
        self.proj=proj
        def on(v):
            x,y=zip(*v)
            return min(x)<=w+4 and max(x)>=-4 and max(y)>=-4 and min(y)<=h+4
        def hires(pts):return [(round(2*x),round(2*y)) for x,y in pts]
        im=Image.new("RGB",(w*2,h*2),Palette.land);d=ImageDraw.Draw(im)
        for key,col in [("protected",Palette.parks),("water",Palette.water)]:
            for o in p.land[key]:
                pts=[proj(a) for a in o["points"]]
                if len(pts)>2 and on(pts):d.polygon(hires(pts),fill=col,outline="#92b9b3")
        for b in p.map["blocks"]:
            use=b["use"];g=[proj(p.coords[q]) for q in b["boundary"]]
            if not on(g):continue
            d.polygon(hires(g),fill=Palette.uses.get(use,Palette.land))
            if use in Palette.blocks and len(g)==4:
                def at(u,v):return lerp(lerp(g[0],g[1],u),lerp(g[3],g[2],u),v)
                for r in [(.17,.14,.43,.86),(.52,.14,.82,.47),(.52,.56,.82,.86)]:
                    x,y,x2,y2=r
                    d.polygon(hires([at(x,y),at(x2,y),at(x2,y2),at(x,y2)]),fill=Palette.blocks[use])
        for col,add in [("#a9aaa3",2),("#fffef6",0)]:
            for r in p.raw["sections"]:
                g=[proj(a) for a in r["points"]]
                if not on(g):continue
                width=(3 if r["hierarchy"]=="arterial" else 2)*(3 if inset else 1 if s<.12 else 2)
                d.line(hires(g),fill=col,width=width+add,joint="curve")
        nx,ny,cc=p.data["section"]
        hit=cc-nx*center[0]-ny*center[1]
        cx=w/2+s*hit*nx;cy=h/2-s*hit*ny
        for t in range(-1200,1200,10):
            d.line(hires([(cx+ny*t,cy+nx*t),(cx+ny*(t+5),cy+nx*(t+5))]),fill="#52616b",width=3)
        self.base=im.resize((w,h),Image.Resampling.LANCZOS)
        self.lines={}
        for i,g in enumerate(p.polys):
            if not side and i==p.k:continue
            points=[proj(u) for u in g]
            if not on(points):continue
            mid,angle=road_shape(points)
            off=2.6 if inset else min(2,s*6)
            shift=(-math.sin(angle)*off,math.cos(angle)*off)
            pts=[xyplus(u,shift) for u in points]
            self.lines[i]=(pts,xyplus(mid,shift),angle)
        self.length=100 if inset else (1000 if span>=4500 else 500 if span>=2400 else 200 if span>=1000 else 100)
        self.focus=proj(p.focus)
    def paint(self,f):
        p=self.p;w=self.w;h=self.h;big=self.inset
        im=self.base.copy();d=ImageDraw.Draw(im)
        for row in f["x"]:
            i=row[0]
            if i not in self.lines:continue
            flow=p.layer=="flow";v=row[3 if flow else 1]
            if v==0:continue
            idx=(v>=5)+(v>=15)+(v>=30)+(v>=60) if flow else (v>=2)+(v>=4)+(v>=6)+(v>=10)
            pts,(x,y),a=self.lines[i];c=COLORS[idx]
            d.line(pts,fill=c,width=(3 if big else 1)+idx//2,joint="curve")
            if big or self.scale>.19:
                arrow(d,x,y,math.cos(a),math.sin(a),c,4)
        if not big:
            x,y=self.focus;u=74 if p.idx==0 else 54
            u*=p.zoom
            if self.scale<.15:
                d.rectangle((x-u*.68,y-u*.58,x+u*.68,y+u*.58),outline=INK,width=1)
        if p.bus:
            for line in p.service["lines"]:
                for leg in line["legs"]:
                    for j in leg:
                        if j in self.lines:d.line(self.lines[j][0],fill="#713ab6",width=4 if big else 2)
            for line in p.service["lines"]:
                for stop in line["stops"]:
                    sx,sy=self.proj(p.mm["xy"][stop])
                    r=6 if big else 4
                    d.ellipse((sx-r,sy-r,sx+r,sy+r),fill=WHITE,outline="#592888",width=2)
        for i,c in [(p.b,RED),(p.k,TEAL),(p.selected,"#7326a7")]:
            if i not in self.lines:continue
            pts,(x,y),a=self.lines[i];lw=7 if big else 5
            d.line(pts,fill=WHITE,width=lw+3,joint="curve")
            d.line(pts,fill=c,width=lw,joint="curve")
            arrow(d,x,y,math.cos(a),math.sin(a),WHITE,lw+1)
            arrow(d,x,y,math.cos(a),math.sin(a),c,lw-2)
        dist=self.length*self.scale
        rr(d,(6,h-29,75+dist,h-5),WHITE,5)
        d.line((13,h-21,13,h-14,13+dist,h-14,13+dist,h-21),fill=INK,width=2)
        label(d,20+dist,h-18,"1 km" if self.length==1000 else f"{self.length} m",12,INK,True)
        if not big:
            rr(d,(w-38,9,w-8,57),WHITE,6);label(d,w-23,20,"N",15,INK,True,"mm",True)
            d.polygon([(w-23,30),(w-30,50),(w-23,45),(w-16,50)],fill=INK)
        d.rectangle((0,0,w-1,h-1),outline="#b2c2ca")
        return im

def record(p,path):
    ff=["ffmpeg","-hide_banner","-loglevel","error","-y","-f","rawvideo","-pixel_format","rgb24","-video_size","1920x1080","-framerate","6","-i","pipe:0","-an","-vf","fps=24","-c:v","libx264","-threads","2","-crf","15","-preset","veryfast","-pix_fmt","yuv420p","-metadata","title=MetroFlow "+p.name+" "+p.day+" / 24 h","-movflags","+faststart",str(path)]
    proc=subprocess.Popen(ff,stdin=subprocess.PIPE)
    try:
        for i in range(288):
            im=p.render(i)
            proc.stdin.write(im.tobytes())
        last=im.tobytes()
        for _ in range(12):proc.stdin.write(last)
        end=p.final().tobytes()
        for _ in range(42):proc.stdin.write(end)
    finally:
        proc.stdin.close()
        if proc.wait():raise RuntimeError("ffmpeg")
    print(path,"288 paired observations, including t=86400, then 2s hold and 7s table",flush=True)

class Viewer:
    def __init__(self,p,check=False):
        import tkinter as tk
        from tkinter import ttk
        from PIL import ImageTk
        self.tk=tk;self.ImageTk=ImageTk;self.win=r=tk.Tk()
        r.title("MetroFlow   /   24시간 교통 관측실")
        r.geometry(f"{min(1560,r.winfo_screenwidth()-60)}x{min(970,r.winfo_screenheight()-88)}")
        r.minsize(1000,595)
        self.p=p;self.i=0;self.active=False;self.job=None;self.summary=False
        self.speed=tk.StringVar(value="6");self.info=tk.StringVar()
        top=ttk.Frame(r,padding=(8,5));top.pack(side="top",fill="x")
        self.city=box=ttk.Combobox(top,values=[v[2]+" · "+v[3] for v in CITIES],width=14,state="readonly")
        box.current(p.idx);box.bind("<<ComboboxSelected>>",self.switch);box.pack(side="left")
        def button(t,fn,w=5):
            b=ttk.Button(top,text=t,command=fn,width=w);b.pack(side="left",padx=2);return b
        button("처음",lambda:self.goto(0))
        button("−5분",lambda:self.goto(self.i-1))
        self.play=button("재생",self.toggle,7)
        button("+5분",lambda:self.goto(self.i+1))
        ttk.Combobox(top,values=["1","3","6","12"],width=3,state="readonly",textvariable=self.speed).pack(side="left")
        ttk.Label(top,text=" 칸/초  ").pack(side="left")
        button("통과량",lambda:self.layer("flow"),7);button("차량 수",lambda:self.layer("mass"),7)
        button("전체 지도",self.reset,9);button("하루 합계",self.card,9)
        button("버스망",self.bus,7);button("PNG",self.imageout,5)
        ttk.Label(r,textvariable=self.info,padding=(10,5),anchor="w").pack(side="bottom",fill="x")
        self.slider=ttk.Scale(r,from_=0,to=287,command=self.slide)
        self.slider.pack(side="bottom",fill="x",padx=18)
        self.cv=c=tk.Canvas(r,bg=INK,highlightthickness=0)
        c.pack(fill="both",expand=True)
        self.canvasimg=c.create_image(0,0,anchor="nw")
        self.resizing=None;self.scale=1.;self.offset=(0,0)
        c.bind("<Configure>",self.resize)
        c.bind("<ButtonPress-1>",self.start);c.bind("<ButtonRelease-1>",self.end)
        c.bind("<MouseWheel>",self.wheel);c.bind("<Button-4>",self.wheel);c.bind("<Button-5>",self.wheel)
        r.bind("<space>",lambda e:self.toggle())
        r.bind("<Left>",lambda e:self.goto(self.i-1));r.bind("<Right>",lambda e:self.goto(self.i+1))
        r.bind("<Escape>",lambda e:self.reset())
        self.goto(p.arms[0]["summary"]["peak_t"]//300-1)
        if check:r.after(300,self.test)
        r.mainloop()
    def resize(self,e):
        if self.resizing:self.win.after_cancel(self.resizing)
        self.resizing=self.win.after(75,self.show)
    def show(self):
        p=self.p;im=p.final() if self.summary else p.render(self.i)
        w,h=self.cv.winfo_width(),self.cv.winfo_height()
        self.scale=k=min(w/W,h/H)
        a,b=max(1,int(k*W)),max(1,int(k*H))
        self.offset=((w-a)//2,(h-b)//2)
        self.pic=self.ImageTk.PhotoImage(im.resize((a,b),Image.Resampling.BILINEAR))
        self.cv.coords(self.canvasimg,*self.offset);self.cv.itemconfig(self.canvasimg,image=self.pic)
        sel=p.selected
        if self.summary:self.info.set("하루 합계  |  슬라이더 또는 재생으로 시간 관측 화면에 복귀")
        elif sel is None:self.info.set("휠로 확대 · 드래그로 이동 · 도로 클릭으로 방향별 상세 · 그래프 클릭으로 시각 이동 · 좌우 키로 5분 이동 · 24:00 포함")
        else:
            def txt(arm):
                if arm==0 and sel==p.k:return "없음"
                row=next((z for z in p.arms[arm]["frames"][self.i]["x"] if z[0]==sel),[sel,0,0,0,0])
                return f"유입 {row[4]}  유출 {row[3]}  구간 {row[1]}  대기 {row[2]}"
            z=p.links[sel];self.info.set(f"{z[0]}   {z[3]:.1f} m  |  A  {txt(0)}  |  B  {txt(1)}  |  유입·유출은 직전 5분")
    def stop(self):
        self.active=False;self.play.configure(text="재생")
        if self.job is not None:self.win.after_cancel(self.job);self.job=None
    def goto(self,i,pause=True):
        if pause:self.stop()
        self.summary=False;self.i=max(0,min(287,round(i)))
        self.slider.set(self.i);self.show()
    def slide(self,v):
        if round(float(v))!=self.i or self.summary:self.goto(float(v))
    def toggle(self):
        if self.active:return self.stop()
        if self.i>=287:self.goto(0)
        self.active=True;self.play.configure(text="정지");self.advance()
    def advance(self):
        t=time.monotonic()
        self.job=None
        if self.i>=287:return self.stop()
        self.goto(self.i+1,False)
        self.job=self.win.after(max(1,int(1000/float(self.speed.get())-1000*(time.monotonic()-t))),self.advance)
    def switch(self,event=None):
        self.stop();self.p=Pair(self.city.current());self.goto(self.i)
    def layer(self,kind):
        self.p.layer=kind;self.p.back=self.p.baseframe();self.goto(self.i)
    def bus(self):
        self.p.bus=not self.p.bus;self.goto(self.i)
    def reset(self):
        p=self.p;p.zoom=1;p.center=(4000,4000);p.selected=None;p.redraw();self.goto(self.i)
    def card(self):
        if self.summary:return self.goto(self.i)
        self.stop();self.summary=True;self.show()
    def point(self,e):return tuple((a-b)/self.scale for a,b in zip((e.x,e.y),self.offset))
    def pane(self,x,y):
        for j,(u,v,_,_) in enumerate(self.p.boxes):
            for k,dx in enumerate([0,612]):
                a=self.p.panes[2*j+k]
                if 0<=x-u-dx<a.w and 0<=y-v<a.h:return a,x-u-dx,y-v
    def wheel(self,e):
        at=self.pane(*self.point(e))
        if self.summary or not at or at[0].inset:return
        a,x,y=at;p=self.p
        direction=1 if e.num==4 or e.delta>0 else -1
        z=max(1,min(10,p.zoom*1.5**direction))
        if z==1:return self.reset()
        gain=(1-p.zoom/z)/a.scale
        p.center=xyplus(p.center,((x-a.w/2)*gain,(a.h/2-y)*gain))
        p.zoom=z;p.redraw();self.goto(self.i)
    def start(self,e):
        self.stop();self.first=self.point(e)
    def end(self,e):
        x,y=self.first;cx,cy=self.point(e);p=self.p
        if (not p.bus or self.summary) and 85<=x<=1205 and 835<=y<=1025:return self.goto((x-93)*288/1103-1)
        at=self.pane(x,y)
        if self.summary or not at:return
        a,u,v=at
        if math.dist((x,y),(cx,cy))>6 and not a.inset:
            p.center=tuple(max(0,min(8000,val)) for val in xyplus(p.center,((x-cx)/a.scale,(cy-y)/a.scale)))
            p.redraw()
        else:
            def dist(pt,qt):
                dx,dy=sub(qt,pt)
                t=((u-pt[0])*dx+(v-pt[1])*dy)/max(dx*dx+dy*dy,1e-12)
                return math.dist(lerp(pt,qt,min(1,max(0,t))),(u,v))
            ds,ix=min(((dist(pt,qt),j) for j,(g,_,_) in a.lines.items() for pt,qt in zip(g,g[1:])),default=(999,None))
            p.selected=ix if ds<10 else None
        self.show()
    def imageout(self):
        from tkinter.filedialog import asksaveasfilename
        self.stop();dst=asksaveasfilename(defaultextension=".png",filetypes=[("PNG","*.png")])
        if dst:(self.p.final() if self.summary else self.p.render(self.i)).save(dst)
    def test(self):
        from types import SimpleNamespace
        self.goto(287);self.card();self.layer("mass");self.bus();assert self.p.bus
        def ev(x,y):return SimpleNamespace(x=x*self.scale+self.offset[0],y=y*self.scale+self.offset[1],num=4,delta=120)
        self.wheel(ev(330,430));assert self.p.zoom>1
        x,y=self.p.panes[1].lines[self.p.b][1];u=ev(x+644,y+185)
        self.start(u);self.end(u);assert self.p.selected is not None
        self.city.current(1);self.switch();self.bus();self.city.current(2);self.switch();self.goto(12);self.toggle();assert self.i==13;self.bus()
        self.stop();self.win.update_idletasks();print("native controls ok",flush=True);self.win.destroy()

if __name__=="__main__":
    ap=argparse.ArgumentParser();ap.add_argument("--bus",action="store_true");ap.add_argument("--city",type=int,choices=range(3),default=0)
    ap.add_argument("--record");ap.add_argument("--png");ap.add_argument("--check",action="store_true")
    args=ap.parse_args();p=Pair(args.city);p.bus=args.bus
    if args.record:record(p,args.record)
    elif args.png:p.render(p.arms[0]["summary"]["peak_t"]//300-1).save(args.png)
    else:Viewer(p,args.check)
