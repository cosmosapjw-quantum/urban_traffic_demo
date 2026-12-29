"""Native paired daily and inter-week viewer for Rust MetroFlow receipts.

Only axes, text, colours and object positions are calculated here. Intervention,
route decisions, passenger metrics and the stopping decision come from Rust.
The frame at 24:00 always means the measurement immediately before midnight.
"""
from __future__ import annotations

import argparse
import gzip
import json
import math
import re
import subprocess
import time
import zlib
from pathlib import Path

from PIL import Image, ImageDraw

if __package__:
    from . import desktop as atlas
else:
    import desktop as atlas
CITIES, W, H, Pair = atlas.CITIES, atlas.W, atlas.H, atlas.Pair
INK, MUT, LIGHT, BG, WHITE = atlas.INK, atlas.MUT, atlas.LIGHT, atlas.BG, atlas.WHITE
BLUE, TEAL, RED, GOLD, CYAN = atlas.BLUE, atlas.TEAL, atlas.RED, atlas.GOLD, atlas.CYAN
COLORS, label, rr, tick, veh = atlas.COLORS, atlas.label, atlas.rr, atlas.tick, atlas.veh

ROOT = Path(__file__).resolve().parent
FIG = "#6654a6"
PALE = "#e5f5f2"
EDGE = "#cad9de"
DRIFT = "#cf562c"
A_COL, B_COL = BLUE, TEAL
SERIES = (
    ("demand", "정수화한 외출 수요", "명 / 대표일"),
    ("vehicles", "도로 주행 요청", "건 / 대표일"),
    ("forward", "단면 순방향 통과", "회 / 대표일"),
    ("wait_h", "입구와 교차로의 누적 대기", "차량·시간"),
    ("transit_mean", "대중교통 평균 소요", "초 / 완료 편도"),
    ("bypass", "우회로 통과", "회 / 대표일"),
    ("latent", "반올림 전 외출 수요", "명 / 대표일"),
    ("cost_s", "서비스 통행 비용", "초 / 미완료 포함"),
    ("target", "관측 비용에 대응하는 목표 수요", "명 / 대표일"),
)
ROWS = (
    ("demand", "정수화한 외출 수요", "명", 0),
    ("vehicles", "도로 주행 요청", "건", 0),
    ("original", "기존 병목 통과", "회", 0),
    ("bypass", "우회로 통과", "회", 0),
    ("forward", "단면 순방향 통과", "회", 0),
    ("departure", "출발 시 경로 변경", "회", 0),
    ("enroute", "주행 중 경로 변경", "회", 0),
    ("wait_h", "입구·교차로 대기", "차량·시간", 3),
    ("road_time_h", "출발부터 도로 유출까지", "차량·시간", 3),
    ("completed", "대중교통 완료", "건", 0),
    ("transit_mean", "완료 승객 평균 소요", "초", 3),
)
DEMAND_ROWS = (
    ("latent", "반올림 전 수요", "명", 6),
    ("target", "목표 수요", "명", 6),
    ("cost_s", "서비스 통행 비용", "초", 6),
    ROWS[0], ("service_requests", "실제 서비스 통행 요청", "건", 0),
    ROWS[1], ROWS[2], ROWS[3], ROWS[4], ROWS[5], ROWS[6],
)


def num(v, digits=0):
    return "—" if v is None else f"{v:,.{digits}f}"


def read_epochs(path):
    """Load one week at a time; retain the Rust-produced source, not millions of lists."""
    # read() counts Unicode code points, so chunk boundaries never split UTF-8.
    with gzip.open(path, "rt", encoding="utf-8") as source:
        buf = source.read(6 << 20)
        head = re.search(r'"periods"\s*:\s*\[', buf)
        if not head:
            raise ValueError(f"{path} must be an object with an array named periods")
        meta, buf = buf[:head.end()], buf[head.end():]
        decoder = json.JSONDecoder()
        records = []
        by_demand = {}
        need_comma = False
        while True:
            if not buf.strip():
                buf = source.read(6 << 20)
            buf = buf.lstrip()
            if buf.startswith("]"):
                meta = json.loads(meta + buf + source.read())
                break
            if need_comma:
                if not buf.startswith(","):
                    raise ValueError(f"Incomplete or malformed periods: {path}")
                buf = buf[1:].lstrip()
            while True:
                try:
                    period, end = decoder.raw_decode(buf)
                    break
                except json.JSONDecodeError:
                    rest = source.read(6 << 20)
                    if not rest:
                        raise
                    buf = (buf + rest).lstrip()
            if period["week"] != len(records) or len(period["arms"]) != 2:
                raise ValueError("Expected weeks 0…n; each requires A and B in order")
            refs = []
            for side, day in enumerate(period["arms"]):
                frames = day.get("frames")
                key = (side, day["summary"]["demand"])
                if frames:
                    if len(frames) != 288 or any(f["t"] != (i + 1) * 300 for i, f in enumerate(frames)):
                        raise ValueError("Each day requires 288 five-minute samples, ending at 24:00")
                    by_demand[key] = period["week"]
                elif key not in by_demand:
                    raise ValueError(f"No earlier measured day for arm and demand {key}")
                elif len(period.get("delta_exits", [])) != 288:
                    raise ValueError("Reused map data require 288 current Rust delta_exits")
                refs.append(by_demand[key])
                for k in ("peak", "peak_t", "requested", *(r[0] for r in ROWS)):
                    if k not in day["summary"]:
                        raise ValueError(f"Missing Rust daily summary field {k}")
            records.append(([day["summary"] for day in period["arms"]],
                            (zlib.compress(buf[:end].encode("utf-8"), 1), refs)))
            del day, frames, period
            need_comma = True
            buf = buf[end:]
    if not records or meta["status"] not in ("cycle", "fixed", "open"):
        raise ValueError("Expected observed weeks and an explicit stopping state")
    return records, meta


def badge(d, x, y, w, msg, bg=PALE, fg=TEAL, sz=19):
    rr(d, (x, y-19, x+w, y+19), bg, 8)
    label(d, x+w/2, y-1, msg, sz, fg, True, "mm")


def logo(d):
    d.rectangle((0, 0, W, 96), fill=INK)
    for j, c in enumerate((CYAN, WHITE, GOLD)):
        x = 27+13*j
        d.line([(x, 67), (x+8, 53), (x+8, 40), (x+17, 26)], fill=c, width=6)
    label(d, 94, 48, "MetroFlow", 32, WHITE, True, n=True)
    d.line((310, 22, 310, 74), fill="#42636f", width=2)


def week_projection(x0, x1, index, n):
    return x0+(x1-x0)*index/n if n else (x0+x1)*.5


def legend(d, x, y):
    for j, (t, c) in enumerate((("A   기존 도로망", A_COL), ("B   우회로 개통", B_COL))):
        xx = x+j*206
        if j:
            d.line((xx, y, xx+33, y), fill=c, width=4)
        else:
            for k in range(3):
                d.line((xx+12*k, y, xx+12*k+8, y), fill=c, width=4)
        label(d, xx+46, y-1, t, 19, INK, True)


def draw_marker(d, x, y, c, side, selected):
    r = (8 if selected else 5) if side == 0 else (6 if selected else 4)
    box = (x-r, y-r, x+r, y+r)
    if side:
        d.ellipse(box, fill=c, outline=WHITE, width=2 if selected else 1)
    else:
        d.rectangle(box, fill=WHITE, outline=c, width=3 if selected else 2)


def dashed(d, p, q, c, width=3):
    l = math.dist(p, q)
    if l:
        for t in range(0, int(l)+1, 14):
            d.line([atlas.lerp(p, q, t/l), atlas.lerp(p, q, min(1, (t+8)/l))],
                   fill=c, width=width)


class Study(Pair):
    """Map geometry comes from the fixed study. Dynamic observations stay separate."""
    def __init__(self, idx=0, *, root=ROOT):
        self.root = Path(root)
        self.periods = None
        self.week = None
        self.alternate = False
        super().__init__(idx, root=self.root)
        self.fixed_arms = self.arms
        self.fixed_changes = self.changes
        self.fixed_summary = []
        for side, arm in enumerate(self.fixed_arms):
            src = arm["summary"]
            self.fixed_summary.append(dict(
                original=src["original"], bypass=src["bypass"], forward=src["forward"],
                wait_h=src["wait_h"], road_time_h=src["road_time_h"], departure=0,
                enroute=0, completed=src["transit_completed"], requested=src["transit_requested"],
                transit_mean=src["transit_time"]["mean"],
                vehicles=src["vehicles"]["trips_created"], peak=src["peak"], peak_t=src["peak_t"]))
        self.periods, self.meta = read_epochs(self.root/self.key/"dynamic.json.gz")
        self.last = len(self.periods)-1
        self.source_ids = [-2, -2]
        self.source_days = [None, None]
        self.latent = all(all(key in arm for key in ("latent","target","cost_s")) for arms, _ in self.periods for arm in arms)
        self.select(0)

    def status(self):
        if self.meta["status"] == "fixed":
            return "수렴 기준 충족"
        if self.meta["status"] == "cycle":
            return f"{self.meta['cycle']}주 주기 반복"
        return "수렴 미확인"

    def epoch(self, i=None):
        i = self.week if i is None else i
        return "고정 경로" if i < 0 else "개통 직후" if i == 0 else f"개통 {i}주 후"

    def select(self, i):
        if i == self.week:
            return
        if i < -1 or i > self.last:
            raise IndexError(f"week {i}, expected -1…{self.last}")
        if i == -1:
            self.arms = self.fixed_arms
            self.changes = self.fixed_changes
            self.summary = self.fixed_summary
        else:
            self.summary, (block, refs) = self.periods[i]
            current = json.loads(zlib.decompress(block))
            sources = {i: current}
            self.arms = []
            for side, idx in enumerate(refs):
                if self.source_ids[side] != idx:
                    if idx not in sources:
                        sources[idx] = json.loads(zlib.decompress(self.periods[idx][1][0]))
                    self.source_days[side] = sources[idx]["arms"][side]["frames"]
                    self.source_ids[side] = idx
                self.arms.append({"frames": self.source_days[side], "summary": self.summary[side]})
            if current.get("delta_exits"):
                if len(current["delta_exits"]) != 288:
                    raise ValueError("Expected 288 paired differences")
                self.changes = [{"delta_exits": n} for n in current["delta_exits"]]
            else:
                self.changes = [{"delta_exits": f["dexit"]} for f in self.arms[1]["frames"]]
        self.week = i
        self.back = self.baseframe()

    def header(self, d, page=""):
        logo(d)
        label(d, 339, 31, self.name+"  "+self.title, 27, WHITE, True)
        label(d, 339, 67, self.day+"  ·  10만 명  ·  합성 도시", 18, "#bdd3dc")
        if page == "결산":
            label(d, 831, 48, "개통 직후와 마지막 대표일 비교", 28, WHITE, True)
            badge(d, 1668, 49, 210, self.status(), "#194b53", CYAN, 20)
            return
        x0, x1 = 1074, 1524
        fixed = self.week < 0
        label(d, 695, 31, self.epoch(), 27, CYAN if not fixed else GOLD, True)
        label(d, 695, 67, "이전 고정 수요 실험" if fixed else "동적 경로  ·  수요 적응", 18, "#bdd3dc")
        if not fixed:
            d.line((x0, 37, x1, 37), fill="#426171", width=4)
            q = week_projection(x0, x1, self.week, self.last)
            d.line((x0, 37, q, 37), fill=CYAN, width=4)
            for i in range(self.last+1):
                x = week_projection(x0, x1, i, self.last)
                r = 3 if self.last < 45 else 1
                d.ellipse((x-r, 37-r, x+r, 37+r), fill=CYAN if i <= self.week else "#7c96a3")
            d.ellipse((q-8, 29, q+8, 45), fill=INK, outline=CYAN, width=4)
            label(d, x0, 69, "0주", 17, "#bad1db")
            label(d, x1, 69, f"{self.last}주", 17, "#bad1db", False, "rm")
            label(d, (x0+x1)/2, 69, f"관측 종료  ·  {self.status()}" if self.week == self.last else "1주 간격 대표일", 16, WHITE, False, "mm")
        if page:
            label(d, 1874, 48, page, 29, WHITE, True, "rm")
        else:
            label(d, 1642, 49, "5분 관측", 18, "#bdd3dc", False, "rm")


    def baseframe(self):
        if self.week is None:  # Called once from Pair's geometry constructor.
            return None
        im = super().baseframe()
        d = ImageDraw.Draw(im)
        self.header(d)
        # A bypass can have a higher five-minute maximum than the old bottleneck.
        # Scale from all three visible curves and never truncate exceptional samples.
        series = [(self.arms[0], "m", BLUE), (self.arms[1], "m", RED), (self.arms[1], "b", TEAL)]
        ymax = max(f[k] for arm, k, c in series for f in arm["frames"])
        lim = max(50, math.ceil(ymax/50)*50)
        d.rectangle((33, 832, 1223, 1022), fill=WHITE)
        x, y, r, b = self.chart
        for j in range(3):
            yy = b-(b-y)*j/2
            label(d, x-12, yy, int(lim*j/2), 16, MUT, False, "rm", True)
            d.line((x, yy, r, yy), fill=LIGHT)
        for j in range(9):
            xx = x+(r-x)*j/8
            label(d, xx, 1007, f"{3*j:02}:00", 16, MUT, False, "mm", True)
            d.line((xx, y, xx, b), fill="#e8edf0", width=1)
        self.curves = []
        for arm, kind, c in series:
            pts = [(x+(r-x)*(i+1)/288, b-(b-y)*f[kind]/lim) for i, f in enumerate(arm["frames"])]
            self.curves.append((pts, c))
            d.line(pts, fill=c, width=3, joint="curve")
        return im

    def render(self, i):
        im = super().render(i)
        d = ImageDraw.Draw(im)
        d.rectangle((1535, 5, W, 92), fill=INK)
        label(d, 1646, 32, "5분 관측", 17, "#bdd3dc", False, "rm")
        label(d, 1646, 64, f"{i+1:03}/288", 17, CYAN, False, "rm", True)
        label(d, 1880, 48, tick(self.arms[0]["frames"][i]["t"]), 50, WHITE, True, "rm", True)
        return im

    def bus_info(self, d):
        if self.week == -1:
            return super().bus_info(d)
        rr(d, (23, 779, 1240, 1034), WHITE, 14)
        label(d, 48, 813, "대중교통  /  대표일 전체", 23, INK, True)
        label(d, 1216, 812, f"정류장 {self.service['stops']}곳   ·   운행 {self.service['runs']:,}회", 19, MUT, False, "rm")
        for x, name in [(483, "완료 / 요청  (건)"), (815, "완료 평균  (초)"), (1206, "고정 경로 실험 평균  (초)")]:
            label(d, x, 859, name, 18, MUT, True, "rm")
        for side, s in enumerate(self.summary):
            y = 908+side*46
            c = (BLUE, TEAL)[side]
            label(d, 48, y, ("A   기존망", "B   개통망")[side], 21, c, True)
            for x, t in [(483, f"{num(s['completed'])} / {num(s['requested'])}"),
                         (815, num(s["transit_mean"], 3)),
                         (1206, num(self.fixed_summary[side]["transit_mean"], 3))]:
                label(d, x, y, t, 24, c, True, "rm", True)
        label(d, 48, 1003, "보라색은 계획 노선, 원은 정류장   ·   소요시간은 접근 보행과 환승을 포함한 완료 편도 기준", 18, MUT)

    def graph(self, d, row, indicator, j):
        key, name, units = SERIES[indicator]
        y = 188+row*270
        x0, x1 = 195, 1052
        rr(d, (28, y, 1102, y+254), WHITE, 13)
        label(d, 56, y+36, name, 24, INK, True)
        label(d, 1054, y+36, units, 18, MUT, False, "rm")
        values = [[arms[side][key] for arms, _ in self.periods] for side in (0, 1)]
        if any(v is None for vs in values for v in vs):
            label(d, 560, y+132, "결측이 있는 지표  ·  수치 표 참조", 24, MUT, False, "mm")
            return
        low = min(map(min, values))
        high = max(map(max, values))
        height = high-low
        precision = 6 if key in ("latent", "cost_s", "target") else 3 if key in ("wait_h", "transit_mean") else 0
        def px(k):
            return week_projection(x0, x1, k, self.last)
        def py(v):
            return y+139 if not height else y+202-(v-low)*128/height
        q = px(j)
        for z in ([low, high] if height else [low]):
            t = py(z)
            d.line((x0, t, x1, t), fill=LIGHT, width=2)
            label(d, x0-14, t, num(z, precision), 16 if precision == 6 else 19, MUT, True, "rm", True)
        if height:
            d.line((x0, y+138, x1, y+138), fill="#eef1f3")
        else:
            label(d, x0, y+91, "전 기간 동일", 17, MUT)
        stride = max(1, math.ceil(self.last/10))
        for k in range(self.last+1):
            if k == self.last or (k % stride == 0 and self.last-k >= stride):
                xx = px(k)
                d.line((xx, y+65, xx, y+213), fill="#ebeff1")
                label(d, xx, y+231, f"{k}주", 16, MUT, False, "mm")
        d.line((q, y+56, q, y+214), fill=INK, width=2)
        for side, c in [(1, B_COL), (0, A_COL)]:
            pts = [(px(k), py(v)) for k, v in enumerate(values[side])]
            for k, (a, b) in enumerate(zip(pts, pts[1:])):
                color = c if k < j else ("#b6c5eb", "#acdad8")[side]
                if side:
                    d.line([a, b], fill=color, width=4)
                else:
                    dashed(d, a, b, color)
        for side, c in enumerate([A_COL, B_COL]):
            for k, value in enumerate(values[side]):
                if k != j and self.last > 36 and k % stride:
                    continue
                color = c if k <= j else ("#aec0eb", "#96cbca")[side]
                draw_marker(d, px(k), py(value), color, side, k == j)

    def trends(self, alt=None, *, demand=False):
        if alt is None:
            alt = self.alternate
        i = max(0, self.week)
        demand = demand and self.latent
        arms = self.periods[i][0]
        im = Image.new("RGB", (W, H), BG)
        d = ImageDraw.Draw(im)
        self.header(d, "주차별 변화")
        label(d, 35, 142, "수요가 바뀌는 과정" if demand else "대기와 대중교통" if alt else "통행 수요와 교통량", 29, INK, True)
        legend(d, 670, 144)
        for n in range(3):
            self.graph(d, n, (6, 0, 7)[n] if demand else n+3 if alt else n, i)
        rr(d, (1122, 119, 1892, 983), WHITE, 14)
        label(d, 1150, 162, "대표일 24시간 집계", 26, INK, True)
        badge(d, 1685, 164, 178, self.epoch(i))
        d.line((1150, 207, 1865, 207), fill=LIGHT, width=2)
        label(d, 1150, 237, "지표", 20, MUT, True)
        for x, t, c in [(1680, "A   기존망", BLUE), (1860, "B   개통망", TEAL)]:
            label(d, x, 236, t, 21, c, True, "rm")
        for j, (k, name, unit, digits) in enumerate(DEMAND_ROWS if demand else ROWS):
            y = 292+61*j
            if j in ((0, 2, 3) if demand else (3, 7, 10) if alt else (0, 1, 4)):
                rr(d, (1137, y-28, 1875, y+29), "#f0f6f7", 6)
            label(d, 1150, y, name, 20, INK)
            label(d, 1493, y, unit, 16, MUT, False, "rm")
            for x, a, c in [(1680, 0, BLUE), (1860, 1, TEAL)]:
                label(d, x, y, num(arms[a].get(k), digits), 18 if digits == 6 else 23, c, True, "rm", True)
        label(d, 1150, 957, "정수화한 외출 수요와 실제 통행 요청은 일과 배정에 따라 다를 수 있음" if demand else "각 도로망에서 수요를 따로 갱신한 결과", 18, MUT)
        label(d, 38, 1030, "검은 선은 선택한 주  ·  연한 선은 이후 관측치  ·  각 그래프의 세로축은 관측 범위에 맞춤", 20, MUT)
        label(d, 1882, 1030, "0주는 개통 직후  ·  한 점은 해당 주의 대표일", 20, INK, True, "rm")
        return im

    def passenger_control(self):
        """River only. Copy displayed statistics straight from Rust output tables."""
        import csv
        with (self.root / "results/effects.csv").open(encoding="utf-8") as f:
            runs = {v["condition"]: v for v in csv.DictReader(f) if v["arm"] == "B"}
        pair = [json.loads((self.root / "rivertrace" / k / "summary.json").read_text(encoding="utf8"))["paired"]
                for k in ["results", "dynamic"]]
        im = Image.new("RGB", (W, H), BG)
        d = ImageDraw.Draw(im)
        logo(d)
        label(d, 335, 48, "하천형 다핵 도시    /    대중교통 소요시간", 28, WHITE, True)
        label(d, 1872, 48, "개통 직후   ·   완료한 편도 24,150건   ·   개통망 − 기존망", 22, CYAN, True, "rm")
        label(d, 46, 157, "승객은 어디에서 시간을 잃었을까?", 34, INK, True)
        label(d, 1872, 157, "평균 변화   + 지체    − 단축    /    초", 22, MUT, True, "rm")
        for x, b in [(32, 896), (918, 1888)]:
            rr(d, (x, 219, b, 836), WHITE, 17)
        label(d, 64, 271, "통행을 나누어 비교", 26, INK, True)
        label(d, 953, 271, "바꾼 조건에 따라 비교", 26, INK, True)
        for x, txt in [(66,"편도의 구성"), (953,"경로 변경"), (1264,"다음 도로 진입 속력")]:
            label(d, x, 344, txt, 21, MUT, True)
        for x, txt, col in [(601,"기존 고정 경로",BLUE),(860,"동적 경로",TEAL),(1850,"전체 변화",MUT)]:
            label(d, x, 344, txt, 21, col, True, "rm")
        for i,(k,title) in enumerate([("first","첫 승차 대기"),("transfer","환승 대기"),("road","정류장 사이 이동"),("dwell","차내 정차"),("access","걷기"),("total","합계")]):
            y = 418+70*i
            if i in (1,5):
                rr(d, (51,y-30,878,y+30), "#fef0eb" if i==1 else "#e9f2f5", 8)
            label(d, 66, y, title, 23, INK, i in (1,5))
            for j, p in enumerate(pair):
                v = p["mean_delta_s"] if k == "total" else p["mean_components_s"][k]
                label(d, (601,860)[j], y, f"{v:+.5f}" if abs(v)>0.000005 else "0.00000", 25, DRIFT if v>0.000005 else TEAL if v< -0.000005 else MUT, True, "rm", True)
        for i,(k,mode,speed) in enumerate([("fixed","기존 고정 경로","2초 규칙"),("active","허용","감속 반영"),("suppressed","변경 억제","감속 반영"),("legacy_speed","변경 억제","2초 규칙 복원")]):
            y=421+83*i
            if i>=2:
                rr(d, (939,y-34,1865,y+34), ("#e6f6f3" if i==2 else "#fff0eb"), 8)
            label(d, 953, y, mode, 23, INK, True)
            label(d, 1264, y, speed, 23, INK)
            v = float(runs[k]["delta_mean_B_minus_A_s"])
            label(d, 1850, y, f"{v:+.5f}", 27, DRIFT if v>0 else TEAL, True, "rm", True)
        label(d, 953, 748, "변경 억제 조건에서는 두 도로망 모두 실제로 길을 바꾼 차량이 없었다.", 20, MUT)
        label(d, 953, 787, "마지막 두 줄은 차량이 다음 도로로 속력을 넘기는 식만 다르다.", 20, MUT)
        rr(d, (32, 867, 1888, 1045), INK, 16)
        label(d, 69, 915, "기존 실험의 시간 손실은 주로 환승 대기에서 생겼다.", 29, WHITE, True)
        label(d, 69, 983, "경로 변경을 막아도 동적 실험의 평균은 그대로다. 진입 속력 계산을 되돌리면 기존의 시간 증가가 재현된다.", 24, CYAN, True)
        return im

    def comparison(self):
        im = Image.new("RGB", (W, H), BG)
        d = ImageDraw.Draw(im)
        self.header(d, "결산")
        rr(d, (29, 125, 1891, 957), WHITE, 16)
        label(d, 60, 173, "하루의 변화", 29, INK, True)
        label(d, 60, 229, "단위는 행마다 표시", 18, MUT)
        sets = (self.fixed_summary, self.periods[0][0], self.periods[-1][0])
        for n, name in enumerate(["기존 고정 경로 실험", "동적 경로  ·  개통 직후", "동적 경로  ·  "+self.epoch(self.last)]):
            x = 480+468*n
            rr(d, (x-14, 144, x+438, 203), ("#eaf0f3", "#e1ecff", "#dff4ef")[n], 8)
            label(d, x+212, 174, name, 23, INK, True, "mm")
            for s, c in enumerate([BLUE, TEAL]):
                label(d, x+186+s*220, 231, ("A   기존망", "B   개통망")[s], 20, c, True, "rm")
        for j, (k, name, unit, digits) in enumerate(ROWS):
            y = 290+j*60
            if j % 2 == 0:
                rr(d, (48, y-27, 1870, y+28), "#f5f8f9", 6)
            label(d, 62, y, name, 22, INK)
            label(d, 411, y, unit, 17, MUT, False, "rm")
            for n, pair in enumerate(sets):
                for s, c in enumerate((BLUE, TEAL)):
                    v = pair[s].get(k)
                    label(d, 666+n*468+s*220, y, num(v, digits), 24, c, True, "rm", True)
        label(d, 42, 997, "고정 경로 자료의 미집계 항목은 — 로 표시  ·  대중교통 소요는 완료한 편도 기준", 20, MUT)
        label(d, 42, 1041, "수요가 달라진 이후에는 A와 B가 같은 통행 집합을 가정하지 않는다.", 20, INK, True)
        label(d, 1868, 1018, f"대표일 관측  0 ~ {self.last}주", 22, MUT, True, "rm")
        return im


def slideshow(p):
    """Every period is represented. No invented intermediate simulation state."""
    # One recording frame is 1/12 s. Samples are repeated twice by ffmpeg.
    p.select(0)
    p.bus = False
    yield "opening", p.trends(), 36
    for i in range(288):
        yield "opening_day", p.render(i), (25 if i == 287 else 1)
    # The upper chart and badges distinguish a week from a five-minute timestamp.
    for j in range(p.last+1):
        p.select(j)
        yield f"week_{j}", p.trends(False, demand=True), (24 if p.last < 12 else 12)
        yield f"travel_{j}", p.trends(True), (18 if p.last < 12 else 12)
    # Keep the final spatial timestamp visible before the end card.
    if p.last > 0:
        for i in range(288):
            yield "last_day", p.render(i), (25 if i == 287 else 1)
    p.bus = True
    peak = int(p.summary[0]["peak_t"])//300-1
    yield "last_transit", p.render(max(0, peak)), 60
    p.bus = False
    yield "comparison", p.comparison(), 96
    if p.idx == 0:
        yield "river_passengers", p.passenger_control(), 168


def record(p, path):
    import csv
    dst = Path(path)
    dst.parent.mkdir(parents=True, exist_ok=True)
    movie = ["ffmpeg", "-hide_banner", "-loglevel", "error", "-y", "-f", "rawvideo",
             "-pixel_format", "rgb24", "-video_size", "1920x1080", "-framerate", "12",
             "-i", "pipe:0", "-an", "-vf", "fps=24", "-c:v", "libx264", "-threads", "2",
             "-crf", "15", "-preset", "veryfast", "-pix_fmt", "yuv420p",
             "-metadata", "title=MetroFlow  "+p.name+"  "+p.day+"  경로와 수요의 변화",
             "-movflags", "+faststart", str(dst)]
    log = []
    cursor = 0
    with subprocess.Popen(movie, stdin=subprocess.PIPE) as proc:
        for name, im, repeat in slideshow(p):
            raw = im.tobytes()
            if not log or log[-1][0] != name:
                week = 0 if name == "river_passengers" else p.week
                log.append([name, week, cursor*2, cursor/12])
            for _ in range(repeat):
                proc.stdin.write(raw)
            cursor += repeat
        proc.stdin.close()
        if proc.wait():
            raise RuntimeError("ffmpeg failed")
    log.append(["end", p.week, 2*cursor, cursor/12])
    with dst.with_suffix(".chapters.csv").open("w", encoding="utf-8", newline="") as fp:
        writer = csv.writer(fp, lineterminator="\n")
        writer.writerow(["scene", "week", "frame0", "seconds"])
        writer.writerows(log)
    print(dst.name, "frames", cursor*2, "sec", cursor/12, "last", p.last, p.meta["status"])


def audit(p):
    """Check geometry, dates and all screens on all recorded periods."""
    for j in range(-1, p.last+1):
        p.select(j)
        for f in (0, max(0, int(p.summary[0]["peak_t"])//300-1), 287):
            if p.render(f).size != (W, H):
                raise ValueError("daily size mismatch")
        for side in range(2):
            if p.arms[side]["frames"][-1]["t"] != 86400:
                raise ValueError("Missing spatial frame at 24:00")
        p.bus = True
        p.render(80)
        p.bus = False
        if j >= 0:
            p.trends(False)
            p.trends(False, demand=True)
            p.trends(True)
    p.comparison()
    if p.idx == 0 and p.passenger_control().size != (W, H):
        raise ValueError("river comparison size mismatch")
    print("display audit OK", p.key, "0..", p.last, p.meta["status"])


class Viewer(atlas.Viewer):
    """Keyboard and mouse control of the same surfaces used for recording."""
    def __init__(self, p, check=False, *, page="map", sample=None):
        import tkinter as tk
        from tkinter import ttk
        from PIL import ImageTk

        self.tk, self.ImageTk = tk, ImageTk
        try:
            self.win = r = tk.Tk()
        except tk.TclError as exc:
            raise OSError("Tk display unavailable. For a headless render use --png FILE.") from exc
        r.title("MetroFlow  |  경로 선택과 수요 적응")
        r.geometry(f"{min(1600,r.winfo_screenwidth()-50)}x{min(1000,r.winfo_screenheight()-72)}")
        r.minsize(945, 635)
        self.p, self.i = p, 0
        self.active, self.job, self.summary = False, None, False
        self.page = "map"
        self.speed = tk.StringVar(value="6")
        self.info = tk.StringVar()
        self.repeat = tk.BooleanVar(value=False)
        top = ttk.Frame(r, padding=(9, 5, 9, 2))
        top.pack(fill="x")
        self.city = ttk.Combobox(top, values=[v[2]+" · "+v[3] for v in CITIES],
                                 width=14, state="readonly")
        self.city.current(p.idx)
        self.city.bind("<<ComboboxSelected>>", self.switch)
        self.city.pack(side="left", padx=(0, 6))

        def button(bar, text, fn, width=6):
            item = ttk.Button(bar, text=text, command=fn, width=width)
            item.pack(side="left", padx=2)
            return item

        self.weekmenu = ttk.Combobox(top, state="readonly", width=15)
        self.weeks()
        self.weekmenu.pack(side="left", padx=(0, 6))
        self.weekmenu.bind("<<ComboboxSelected>>", lambda e: self.select(self.weekmenu.current()-1))
        button(top, "지도", lambda: self.view("map"), 5)
        button(top, "수요 반응", lambda: self.view("demand"), 9)
        button(top, "교통량", lambda: self.view("traffic"), 7)
        button(top, "대기시간", lambda: self.view("travel"), 8)
        button(top, "세 조건 비교", lambda: self.view("compare"), 12)
        button(top, "버스망", self.bus, 7)
        button(top, "하천형 원인", lambda: self.view("river"), 11)
        button(top, "PNG", self.imageout, 5)
        row = ttk.Frame(r, padding=(9, 2, 9, 5))
        row.pack(fill="x")
        button(row, "처음", lambda: self.goto(0))
        button(row, "−5분", lambda: self.goto(self.i-1))
        self.play = button(row, "재생", self.toggle)
        button(row, "+5분", lambda: self.goto(self.i+1))
        ttk.Combobox(row, values=("1","3","6","12"), width=3,
                     state="readonly", textvariable=self.speed).pack(side="left")
        ttk.Label(row, text=" 칸/초   ").pack(side="left")
        ttk.Checkbutton(row, text="주 자동 이동", variable=self.repeat).pack(side="left")
        button(row, "통과량", lambda: self.layer("flow"), 7)
        button(row, "차량 수", lambda: self.layer("mass"), 7)
        button(row, "전체 지도", self.reset, 9)
        button(row, "A 최대 시각", self.peak, 13)
        ttk.Label(r, textvariable=self.info, padding=(10, 6),
                  anchor="w").pack(side="bottom", fill="x")
        self.slider = ttk.Scale(r, from_=0, to=287, command=self.slide)
        self.slider.pack(side="bottom", fill="x", padx=18)
        self.cv = c = tk.Canvas(r, bg=INK, highlightthickness=0)
        c.pack(fill="both", expand=True)
        self.canvasimg = c.create_image(0, 0, anchor="nw")
        self.resizing = None
        self.scale = 1.
        self.offset = (0, 0)
        c.bind("<Configure>", self.resize)
        c.bind("<ButtonPress-1>", self.start)
        c.bind("<ButtonRelease-1>", self.end)
        for name in ("<MouseWheel>", "<Button-4>", "<Button-5>"):
            c.bind(name, self.wheel)
        r.bind("<space>", lambda e: self.toggle())
        r.bind("<Left>", lambda e: self.goto(self.i-1))
        r.bind("<Right>", lambda e: self.goto(self.i+1))
        r.bind("<Prior>", lambda e: self.select(max(-1, self.p.week-1)))
        r.bind("<Next>", lambda e: self.select(min(self.p.last, self.p.week+1)))
        r.bind("<Escape>", lambda e: self.reset())
        if sample is None:
            self.peak()
        else:
            self.goto(sample-1)
        if page != "map":
            self.view(page)
        if check:
            self.failed = None
            def on_error(etype, error, tb):
                self.failed = error
                self.win.destroy()
            r.report_callback_exception = on_error
            r.after(350, self.test)
        r.mainloop()
        if check and self.failed:
            raise self.failed

    def weeks(self):
        self.weekmenu["values"] = [self.p.epoch(i) for i in range(-1, self.p.last+1)]
        self.weekmenu.current(self.p.week+1)

    def peak(self):
        self.goto(self.p.summary[0]["peak_t"]//300-1)

    def select(self, week):
        self.stop()
        self.p.select(week)
        self.weekmenu.current(week+1)
        if week < 0 or self.page in ("compare", "river"):
            self.page = "map"
        self.show()

    def switch(self, event=None):
        self.stop()
        week = self.p.week
        self.p = Study(self.city.current(), root=self.p.root)
        self.weeks()
        self.select(min(week, self.p.last))

    def view(self, page):
        self.stop()
        if page in ("traffic", "travel", "demand") and self.p.week < 0:
            self.p.select(0)
            self.weekmenu.current(1)
        self.page = page
        self.show()

    def image(self):
        if self.page == "river":
            return self.p.passenger_control()
        if self.page == "compare":
            return self.p.comparison()
        if self.page in ("traffic", "travel", "demand"):
            return self.p.trends(self.page == "travel", demand=self.page == "demand")
        return self.p.render(self.i)

    def show(self):
        if self.page == "map":
            super().show()
            if self.p.selected is None:
                self.info.set("휠 확대 · 드래그 이동 · 도로 선택 · 차트로 시각 이동 · Page Up/Down으로 주 전환 · 위쪽 눈금으로 주 선택")
            return
        im = self.image()
        w, h = self.cv.winfo_width(), self.cv.winfo_height()
        self.scale = k = min(w/W, h/H)
        a, b = max(1, int(k*W)), max(1, int(k*H))
        self.offset = ((w-a)//2, (h-b)//2)
        self.pic = self.ImageTk.PhotoImage(im.resize((a,b), Image.Resampling.BILINEAR))
        self.cv.coords(self.canvasimg,*self.offset)
        self.cv.itemconfig(self.canvasimg,image=self.pic)
        if self.page == "river":
            self.info.set("하천형 평일 · 개통 직후의 승객과 진입 속력 대조 실험")
            return
        self.info.set("꺾은선이나 상단의 주 눈금으로 주 선택 · 지도를 누르면 해당 주의 같은 시각으로 이동" if self.page != "compare" else "고정 경로 실험 · 개통 직후 · 마지막 주   |   24시간 대표일 기준")

    def goto(self, i, pause=True):
        self.page = "map"
        super().goto(i, pause)

    def toggle(self):
        if self.active:
            return self.stop()
        if self.i >= 287:
            self.goto(0)
            self.active = True
            self.play.configure(text="정지")
            self.job = self.win.after(max(1, int(1000/float(self.speed.get()))), self.advance)
        else:
            super().toggle()

    def advance(self):
        t = time.monotonic()
        self.job = None
        if self.i >= 287:
            if not self.repeat.get() or self.p.week >= self.p.last or self.p.week < 0:
                return self.stop()
            self.p.select(self.p.week+1)
            self.weekmenu.current(self.p.week+1)
            self.goto(0, False)
        else:
            self.goto(self.i+1, False)
        delay = max(1, int(1000/float(self.speed.get())-1000*(time.monotonic()-t)))
        self.job = self.win.after(delay, self.advance)

    def wheel(self, e):
        if self.page == "map":
            super().wheel(e)

    def end(self, e):
        x, y = self.first
        n = self.p.last
        if self.page not in ("compare", "river") and self.p.week >= 0 and 1050 <= x <= 1548 and 13 <= y <= 84:
            return self.select(min(n, max(0, round((x-1074)*n/450))))
        if self.page in ("traffic", "travel", "demand") and 169 <= x <= 1080 and 205 <= y <= 978:
            return self.select(min(n, max(0, round((x-195)*n/857))))
        if self.page == "map":
            return super().end(e)

    def imageout(self):
        from tkinter.filedialog import asksaveasfilename
        self.stop()
        dst = asksaveasfilename(defaultextension=".png", filetypes=[("PNG", "*.png")])
        if dst:
            self.image().save(dst)

    def test(self):
        from types import SimpleNamespace
        def ev(x, y):
            return SimpleNamespace(x=x*self.scale+self.offset[0], y=y*self.scale+self.offset[1], num=4, delta=120)
        self.goto(287)
        self.view("compare")
        self.view("river")
        self.select(-1)
        self.view("traffic")
        self.start(ev(1052, 350))
        self.end(ev(1052, 350))
        assert self.p.week == self.p.last
        self.view("travel")
        self.layer("mass")
        self.bus()
        self.wheel(ev(330, 430))
        assert self.p.zoom > 1
        x, y = self.p.panes[1].lines[self.p.b][1]
        self.start(ev(x+644,y+185))
        self.end(ev(x+644,y+185))
        assert self.p.selected is not None
        self.city.current(1)
        self.switch()
        self.city.current(2)
        self.switch()
        self.goto(12)
        self.toggle()
        assert self.i == 13
        self.stop()
        self.win.update_idletasks()
        print("weekly GUI controls OK", flush=True)
        self.win.destroy()


def main(argv=None):
    a = argparse.ArgumentParser(description=__doc__)
    a.add_argument("--root", type=Path, default=ROOT, help="directory with maps and all three city folders")
    a.add_argument("--city", type=int, choices=range(3), default=0)
    a.add_argument("--week", type=int, help="-1 for prior fixed routing; defaults to last week")
    a.add_argument("--bus", action="store_true")
    a.add_argument("--page", choices=["map","traffic","travel","demand","compare","river"], default="map")
    a.add_argument("--sample", type=int, choices=range(1, 289), metavar="1…288", help="1 is 00:05, 288 is 24:00")
    actions = a.add_mutually_exclusive_group()
    actions.add_argument("--record", type=Path)
    actions.add_argument("--png", type=Path)
    actions.add_argument("--audit", action="store_true")
    actions.add_argument("--check", action="store_true")
    cmd = a.parse_args(argv)
    p = Study(cmd.city, root=cmd.root)
    if cmd.week is not None and not -1 <= cmd.week <= p.last:
        a.error(f"choose --week between -1 and {p.last} for this city")
    if cmd.week == -1 and cmd.page in ("traffic", "travel", "demand"):
        a.error("Choose a nonnegative week for the trend page")
    p.select(p.last if cmd.week is None else cmd.week)
    p.bus = cmd.bus
    if cmd.record:
        record(p, cmd.record)
    elif cmd.png:
        if cmd.page == "map":
            im = p.render((cmd.sample or max(1, int(p.summary[0]["peak_t"])//300))-1)
        elif cmd.page == "river":
            im = p.passenger_control()
        elif cmd.page == "compare":
            im = p.comparison()
        else:
            im = p.trends(cmd.page == "travel", demand=cmd.page == "demand")
        cmd.png.parent.mkdir(parents=True, exist_ok=True)
        im.save(cmd.png)
    elif cmd.audit:
        audit(p)
    else:
        Viewer(p, cmd.check, page=cmd.page, sample=cmd.sample)


if __name__ == "__main__":
    main()
