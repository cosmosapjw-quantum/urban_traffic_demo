#!/usr/bin/env python3
"""Wall time and peak RSS of every LUTI campaign (init, days, steps) from /usr/bin/time -v files.
usage: cost_report.py LUTI_DIR OUT.json"""
import glob, json, os, re, sys

D, OUT = sys.argv[1], sys.argv[2]


def timef(p):
    if not os.path.exists(p):
        return None
    t = open(p).read()
    w = re.search(r'Elapsed \(wall clock\) time \(h:mm:ss or m:ss\): (\S+)', t).group(1).split(':')
    sec = sum(float(x) * 60 ** i for i, x in enumerate(reversed(w)))
    rss = int(re.search(r'Maximum resident set size \(kbytes\): (\d+)', t).group(1)) / 1048576
    usr = float(re.search(r'User time \(seconds\): (\S+)', t).group(1)) + float(re.search(r'System time \(seconds\): (\S+)', t).group(1))
    return sec, rss, usr


out = {}
for d in sorted(glob.glob(f'{D}/*/')):
    name = os.path.basename(d.rstrip('/'))
    if not os.path.exists(f'{d}/done'):
        continue
    days = [timef(p) for p in sorted(glob.glob(f'{d}/day_*.time'), key=lambda p: int(re.search(r'day_(\d+)', p).group(1)))]
    steps = [timef(p) for p in sorted(glob.glob(f'{d}/step_*.time'), key=lambda p: int(re.search(r'step_(\d+)', p).group(1)))]
    init = timef(f'{d}/init.time')
    allr = [x for x in days + steps + [init] if x]
    out[name] = {'days': len(days), 'day_wall_s': [round(x[0], 2) for x in days], 'day_cpu_s': [round(x[2], 2) for x in days],
                 'step_wall_s': [round(x[0], 2) for x in steps], 'init_wall_s': round(init[0], 2) if init else None,
                 'total_wall_s': round(sum(x[0] for x in allr), 1), 'total_cpu_s': round(sum(x[2] for x in allr), 1),
                 'peak_rss_gib': round(max(x[1] for x in allr), 3)}
json.dump(out, open(OUT, 'w'), indent=1)
dw = [w for c in out.values() for w in c['day_wall_s']]
dc = [w for c in out.values() for w in c['day_cpu_s']]
sw = [w for c in out.values() for w in c['step_wall_s']]
tw = [c['total_wall_s'] for c in out.values()]
print('campaigns', len(out), 'days', len(dw), 'steps', len(sw))
print('day wall s min/median/max', min(dw), sorted(dw)[len(dw) // 2], max(dw), 'day cpu s median/max', sorted(dc)[len(dc) // 2], max(dc))
print('step wall s min/median/max', min(sw), sorted(sw)[len(sw) // 2], max(sw))
print('campaign total wall s min/median/max', min(tw), sorted(tw)[len(tw) // 2], max(tw), 'sum', round(sum(tw)))
print('peak rss GiB max', max(c['peak_rss_gib'] for c in out.values()))
