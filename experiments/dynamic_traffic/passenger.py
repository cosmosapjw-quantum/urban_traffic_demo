"""Draw passenger-level decompositions exported by the Rust river-attribution program.

Usage:
    python3 passenger.py RIVER/results --dynamic RIVER/dynamic --png passengers.png
Can also render a single fixed study without --dynamic. No traffic, passenger,
or causal-model estimates are calculated here; plotted values are direct inputs.
"""
import argparse
import json
from functools import lru_cache
from pathlib import Path
import os

from PIL import Image, ImageDraw, ImageFont

W = 2000
INK, MUTED, PALE = "#10283a", "#3f586a", "#eef3f5"
FIX, DYN = "#3059af", "#08786b"
LINE, PAPER = "#c7d3da", "#ffffff"

PARTS = [
    ("first", "첫 승차 대기"),
    ("transfer", "환승 대기"),
    ("road", "정류장 사이 주행"),
    ("dwell", "탑승 중 정차"),
    ("access", "걷기"),
    ("total", "편도 소요시간 전체"),
]
GROUPS = {
    "same_runs": "모든 운행편 동일",
    "first_lost_capacity": "첫 승차  ·  개통 후 만석",
    "first_won_capacity": "첫 승차  ·  개통 전 만석",
    "first_lost_connection": "첫 승차  ·  개통 후 놓침",
    "first_won_connection": "첫 승차  ·  개통 전 놓침",
    "first_other_change": "첫 승차  ·  그 밖의 변화",
    "transfer_lost_capacity": "환승  ·  개통 후 만석",
    "transfer_won_capacity": "환승  ·  개통 전 만석",
    "transfer_lost_connection": "환승  ·  개통 후 놓침",
    "transfer_won_connection": "환승  ·  개통 전 놓침",
    "transfer_other_change": "환승  ·  그 밖의 변화",
    "itinerary_changed": "노선·승하차 지점 등 변경",
}


@lru_cache(None)
def font(size, bold, numeric):
    face = ("NotoSansCJK-Bold.ttc" if bold else "NotoSansCJK-Regular.ttc")
    name = os.getenv("METROFONT_BOLD" if bold else "METROFONT",
                     "/usr/share/fonts/opentype/noto/" + face)
    num = Path("/usr/share/fonts/truetype/dejavu/DejaVuSans" + ("-Bold" if bold else "") + ".ttf")
    if numeric and num.exists():
        name = str(num)
    return ImageFont.truetype(name, size, index=1 if name.endswith(".ttc") else 0,
                              layout_engine=ImageFont.Layout.BASIC)


def text(d, x, y, s, size=36, color=INK, bold=False, anchor="lm", numeric=False, max_width=None):
    face = font(size, bold, numeric)
    if max_width:
        while size > 26 and d.textlength(s, font=face) > max_width:
            size -= 1
            face = font(size, bold, numeric)
    left, top, right, bottom = d.textbbox((int(x), int(y)), s, font=face, anchor=anchor)
    if left < 0 or right > W or top < 0 or bottom > d._image.height:
        raise ValueError(f"Unplaced text {s!r}")
    d.text((int(x), int(y)), s, fill=color, font=face, anchor=anchor)


def signed(v, digits=2):
    # Avoid suggesting signed negative zero at the display precision.
    if f"{abs(v):.{digits}f}" == f"{0:.{digits}f}":
        return f"{0:.{digits}f}"
    return f"{v:+,.{digits}f}".replace("-", "−")


def read(path):
    with open(Path(path)/"summary.json", encoding="utf-8") as source:
        obj = json.load(source)
    if not set(obj["categories"]).issubset(GROUPS):
        raise ValueError("Encountered a new classification. Add its display label before plotting.")
    return obj


def panel_title(d, x, y, tag, name):
    d.rounded_rectangle((x, y-29, x+61, y+30), 10, fill=INK)
    text(d, x+30, y-1, tag, 35, PAPER, True, "mm")
    text(d, x+91, y-2, name, 44, INK, True)


def passenger_figure(fixed, dynamic=None):
    """Side-by-side route policies, with one shared horizontal scale."""
    datasets = [("고정 경로", FIX, fixed)]
    if dynamic is not None:
        datasets.append(("동적 경로", DYN, dynamic))
    paired = [data["paired"] for name, c, data in datasets]
    union = [key for key in GROUPS if any(key in d["categories"] for _, _, d in datasets)]
    y0 = 995
    height = y0 + 78*len(union) + 248
    im = Image.new("RGB", (W, height), PAPER)
    d = ImageDraw.Draw(im)
    panel_title(d, 34, 48, "가", "우회로 개통으로 달라진 편도당 평균 시간")
    text(d, 1960, 48, "개통 후 − 개통 전   /   초", 35, INK, True, "rm")
    x0, xm, x1 = 471, 880, 1289
    xnum = [1598, 1946] if dynamic else [1898]
    peak = max((abs(v) for p in paired for v in [p["mean_delta_s"], *p["mean_components_s"].values()]), default=0.) or 1.
    text(d, 50, 147, "통행의 단계", 34, MUTED, True)
    text(d, x0, 147, "단축", 33, MUTED, True)
    text(d, xm, 147, "0", 32, INK, True, "mm", True)
    text(d, x1, 147, "증가", 33, MUTED, True, "rm")
    for j, (name, c, obj) in enumerate(datasets):
        text(d, xnum[j], 147, name, 37, c, True, "rm")
        d.rounded_rectangle((xnum[j]-226, 138, xnum[j]-164, 155), 4, fill=c)
    d.line((36, 190, 1960, 190), fill=LINE, width=2)
    for row, (key, title) in enumerate(PARTS):
        yy = 242+94*row
        if key == "total":
            d.rounded_rectangle((31, yy-42, 1969, yy+42), 11, fill=PALE)
        elif row:
            d.line((45, yy-47, 1955, yy-47), fill="#e4ebef", width=2)
        text(d, 50, yy, title, 36, INK, key == "total")
        for j, (name, c, obj) in enumerate(datasets):
            p = paired[j]
            value = p["mean_delta_s"] if key == "total" else p["mean_components_s"][key]
            end = xm+(x1-xm)*value/peak
            by = yy+([-15, 15][j] if dynamic else 0)
            if end != xm:
                d.rectangle((min(xm, end), by-10, max(xm, end), by+10), fill=c)
            text(d, xnum[j], yy, signed(value, 4), 36, c, True, "rm", True)
    d.line((xm, 192, xm, 752), fill="#8396a1", width=3)
    panel_title(d, 34, 830, "나", "두 여정에서 처음으로 다른 버스에 탄 정황")
    text(d, 1960, 830, "전체 편도 소요시간 차이 합계   /   인·초", 34, MUTED, True, "rm")
    text(d, 50, 926, "첫 차이 또는 동일 여부", 33, MUTED, True)
    cells = [(951, 1260), (1597, 1946)] if dynamic else [(1210, 1902)]
    for (num_x, val_x), (name, c, obj) in zip(cells, datasets):
        text(d, num_x, 924, name+" (건)", 33, c, True, "rm")
        text(d, val_x, 924, "시간 차이 합계", 33, c, True, "rm")
    d.line((36, 962, 1960, 962), fill=LINE, width=2)
    for r, key in enumerate(union + [None]):
        y = y0+78*r
        if not key or r % 2 == 1:
            d.rounded_rectangle((31, y-34, 1970, y+34), 8, fill="#e5edf1" if not key else "#f5f8f9")
        text(d, 50, y, GROUPS.get(key, "완료 편도 전체"), 36, INK, not key, max_width=604)
        for (nx, vx), (name, c, obj) in zip(cells, datasets):
            info = obj["categories"].get(key) if key else obj["paired"]
            n = f"{info['n']:,}" if info else "—"
            val = signed(info["delta"]["total"], 1) if info else "—"
            text(d, nx, y, n, 35, c, True, "rm", True)
            text(d, vx, y, val, 35, c, True, "rm", True, max_width=294)
    text(d, 42, height-133, "‘만석’은 정원으로 인한 승차 거절, ‘놓침’은 승차할 준비가 되기 전에 문이 닫힌 경우다.", 32, MUTED)
    text(d, 42, height-72, "각 조건에서 같은 통행끼리 비교했다. 표의 합계는 각 집단의 편도 전체 시간 차이로, 해당 사건만의 효과를 뜻하지 않는다.", 32, MUTED, max_width=1918)
    return im


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("fixed", type=Path)
    p.add_argument("--dynamic", type=Path)
    p.add_argument("--png", required=True, type=Path)
    args = p.parse_args()
    im = passenger_figure(read(args.fixed), read(args.dynamic) if args.dynamic else None)
    args.png.parent.mkdir(parents=True, exist_ok=True)
    im.save(args.png)
    print(args.png.name, im.size)


if __name__ == "__main__":
    main()
