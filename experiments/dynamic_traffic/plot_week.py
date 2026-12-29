"""Draw the weekly traces exported by the Rust model. No traffic or response estimation."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont
import argparse
import csv
import os
from functools import lru_cache

CITIES = (
    ("river_weekday_s17", "하천형  ·  평일", (15000, 15000.05, 15000.10, 15000.15), 2),
    ("coastal_weekend_s41", "해안형  ·  주말", (40000, 40000.0005, 40000.0010, 40000.0015), 4),
    ("valley_weekday_s7", "계곡형  ·  평일", (15000, 15000.02, 15000.04, 15000.06), 2),
)
INK, GREY, GRID = "#10283a", "#475a6b", "#d9e0e4"
BLUE, TEAL, PLUM, ORANGE = "#305195", "#006f65", "#784095", "#b64019"
BASE = Path(__file__).resolve().parent

@lru_cache(None)
def font(size, bold=False, latin=False):
    if latin:
        kind = "DejaVuSans-Bold.ttf" if bold else "DejaVuSans.ttf"
        f = Path("/usr/share/fonts/truetype/dejavu") / kind
        if f.exists():
            return ImageFont.truetype(str(f), size)
    kind = "NotoSansCJK-Bold.ttc" if bold else "NotoSansCJK-Regular.ttc"
    f = os.environ.get("METROFONT_BOLD" if bold else "METROFONT",
                       "/usr/share/fonts/opentype/noto/" + kind)
    return ImageFont.truetype(f, size, index=1 if f.endswith(".ttc") else 0)

def render(src, outfile):
    out = Image.new("RGB", (2440, 1800), "white")
    g = ImageDraw.Draw(out)
    def text(x, y, s, size=40, fill=INK, bold=False, anchor="lm", latin=False):
        f = font(size, bold, latin)
        box = g.textbbox((x, y), s, font=f, anchor=anchor)
        if box[0] < 0 or box[1] < 0 or box[2] > out.width or box[3] > out.height:
            raise ValueError(f"clipped {s}: {box}")
        g.text((x, y), s, font=f, anchor=anchor, fill=fill)
    def dash(a,b,y,colour,step=34,wd=5):
        for x in range(a,b,step):
            g.line((x,y,min(b,x+int(.58*step)),y),fill=colour,width=wd)
    def dot(x,y,r,c):
        g.ellipse((x-r,y-r,x+r,y+r),fill=c,outline="white",width=3)

    text(16,43,"주별 잠재 수요",52,INK,True)
    text(355,47,"명 / 대표일",37,GREY)
    text(2062,43,"반올림 경계와의 비교",48,INK,True,"mm")
    for x,colour,s,style in [(35,BLUE,"기존 도로망 A",0),(520,TEAL,"개통 도로망 B",1),
                             (1025,PLUM,"개통 후 목표",2)]:
        if style == 2:
            dash(x,x+90,126,colour)
        else:
            g.line((x,126,x+90,126),fill=colour,width=7)
            if style: dot(x+45,126,12,colour)
        text(x+116,124,s,42,colour,True)
    text(2062,124,"초기값에서 +0.5명까지",37,ORANGE,True,"mm")
    for j,(name,city,ticks,prec) in enumerate(CITIES):
        with (src/name/"weekly.csv").open(newline="",encoding="utf-8") as f:
            rows=list(csv.DictReader(f))
        a=[z for z in rows if z["arm"]=="A"]
        b=[z for z in rows if z["arm"]=="B"]
        if not a or not b:
            raise ValueError(name)
        y=181+j*501
        g.line((12,y,2428,y),fill="#95a6ad",width=3)
        text(15,y+53,["(가)","(나)","(다)"][j],42,GREY,True)
        text(113,y+53,city,46,INK,True)
        text(1640,y+55,f"목표  {float(b[0]['target']):,.6f}명",40,PLUM,True,"rm")
        left,right=340,1640
        high,low=y+126,y+396
        x=lambda w: left+(right-left)*float(w)/14
        yval=lambda v: low-(low-high)*(float(v)-ticks[0])/(ticks[-1]-ticks[0])
        for t in ticks:
            yy=yval(t)
            text(left-23,yy,f"{t:,.{prec}f}",40,GREY,anchor="rm",latin=True)
            g.line((left,yy,right,yy),fill=GRID,width=2)
        for t in range(0,15,2):
            xx=x(t)
            g.line((xx,high,xx,low),fill=GRID,width=2)
            text(xx,y+445,str(t),40,GREY,anchor="mm",latin=True)
        ax=[(x(z["week"]),yval(z["latent"])) for z in a]
        bx=[(x(z["week"]),yval(z["latent"])) for z in b]
        if any(not (left<=xx<=right and high-7<=yy<=low) for xx,yy in ax+bx):
            raise ValueError("trace out of frame")
        g.line((left,low,right,low),fill=GREY,width=2)
        g.line(ax,fill=BLUE,width=7)
        g.line(bx,fill=TEAL,width=8,joint="curve")
        dash(left,int(bx[-1][0]),yval(b[0]["target"]),PLUM,wd=4)
        for xx,yy in bx:dot(xx,yy,13,TEAL)
        text(1785,y+57,"정수 배정",40,GREY,True)
        text(2400,y+57,f"{int(b[0]['quota']):,}명",45,INK,True,"rm")
        origin=float(a[0]["latent"])
        lo,hi=1800,2370
        xpos=lambda v:lo+(hi-lo)*(float(v)-origin)/.5
        hy=y+237
        g.rectangle((lo,hy-32,hi,hy+32),fill="#e7edf0")
        g.rectangle((lo,hy-32,xpos(b[0]["target"]),hy+32),fill="#b1ddd5")
        g.line((hi,hy-78,hi,hy+81),fill=ORANGE,width=7)
        g.line((lo,hy-48,lo,hy+48),fill=BLUE,width=5)
        dot(xpos(b[0]["target"]),hy,18,PLUM)
        text(lo,hy+86,"0",40,BLUE,True,"mm",True)
        text(hi,hy+118,"+0.5",40,ORANGE,True,"mm",True)
        text(2085,y+407,"정원 도달" if j==1 else "정원 여유",39,GREY,True,"mm")
    text(990,1742,"개통 후 경과 시간  (주)",43,INK,True,"mm")
    text(2085,1742,"●  목표 위치",39,PLUM,True,"mm")
    outfile.parent.mkdir(parents=True,exist_ok=True)
    out.save(outfile,dpi=(400,400))

if __name__=="__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("--root",type=Path,default=BASE)
    parser.add_argument("--out",type=Path,default=BASE/"report"/"week.png")
    args=parser.parse_args()
    render(args.root,args.out)
