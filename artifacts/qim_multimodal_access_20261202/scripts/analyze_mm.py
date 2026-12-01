#!/usr/bin/env python3
"""Summaries of QIM multimodal runs (reads run receipts; analysis only, no simulation).
usage: analyze_mm.py OUT.json DIR LABEL [LABEL...]"""
import json, sys, re, os

def rtime(path):
    w = rss = None
    for line in open(path):
        if 'Elapsed (wall clock)' in line:
            v = line.split(':', 4)[-1].strip()
            parts = [float(x) for x in v.split(':')]
            w = parts[0] * 60 + parts[1] if len(parts) == 2 else parts[0] * 3600 + parts[1] * 60 + parts[2]
        if 'Maximum resident set size' in line:
            rss = int(line.split(':')[1]) * 1024
    return w, rss

def summarize(d, label):
    r = json.load(open(f'{d}/{label}.json'))
    w, rss = rtime(f'{d}/{label}.time')
    p = r['persons']
    out = {'label': label, 'wall_s': w, 'rss_bytes': rss, 'model_identity': r['model_identity'],
           'digests': {str(x['time_s']): x['sha256'] for x in r['state_digests']},
           'car_outward_mean_s': r['car_travel_time_s']['outward_release_to_completion'].get('mean'),
           'car_road_mean_s': r['car_travel_time_s']['road_offer_to_exit'].get('mean'),
           'car_road_p95_s': r['car_travel_time_s']['road_offer_to_exit'].get('p95'),
           'legacy_persons': p}
    req = {'car': p['requested'][0], 'intrazonal': p['requested'][1], 'legacy_bus': p['requested'][2]}
    done = {'car': p['completed'][0], 'intrazonal': p['completed'][1], 'legacy_bus': p['completed'][2]}
    sup = {'car': p['requested'][0], 'intrazonal': p['requested'][1], 'legacy_bus': p['requested'][2]}
    mm = r.get('multimodal')
    if mm:
        for m in ['walk', 'bike', 'transit']:
            x = mm['by_mode'][m]
            req[m], done[m], sup[m] = x['requested'], x['completed'], x['supported'] + x.get('returns_not_created_outward_unfinished', 0)
        req['model_unsupported'] = mm['by_mode']['model_unsupported']['requested']
        done['model_unsupported'] = 0
        sup['model_unsupported'] = 0
        out['by_mode'] = mm['by_mode']
        t = mm['by_mode']['transit']
        out['transit'] = {k: t.get(k) for k in ['wait_s', 'door_to_door_s', 'rides_per_completed_trip', 'persons_denied_at_least_once',
                                                 'persons_replanned', 'realized_minus_planned_arrival_s', 'unfinished_by_state', 'unreachable_reasons']}
        lines = mm['lines']
        out['service'] = {'service': mm['service'], 'runs': mm['runs'], 'peak_active_runs': mm['peak_active_runs'],
                          'bus_road_legs': mm['bus_road_legs_completed'], 'counters': mm['counters'],
                          'bus_km_completed': sum(l['runs_completed'] * l['length_m'] for l in lines) / 1000,
                          'passenger_km': sum(l['passenger_km'] for l in lines),
                          'boardings': sum(l['boardings'] for l in lines),
                          'lines': [{k: l[k] for k in ['line', 'stops', 'length_m', 'runs', 'runs_completed', 'boardings', 'max_load', 'capacity',
                                                        'load_factor_completed', 'passenger_km']} | {'actual_run_mean_s': l['actual_run_s'].get('mean'),
                                                        'scheduled_run_s': l['scheduled_run_s'], 'late_last_stop_mean_s': l['late_at_last_stop_s'].get('mean')} for l in lines]}
        out['realized'] = r.get('multimodal_realized')
        out['access_city'] = r.get('multimodal_access_city')
    else:
        req['unsupported'] = p['requested'][3]
        done['unsupported'] = 0
        sup['unsupported'] = 0
    tot = sum(req.values())
    out['contract'] = {'requested': req, 'supported': sup, 'completed': done, 'total_requested': tot,
                       'supported_share': sum(sup.values()) / tot, 'completed_share': sum(done.values()) / tot}
    return out

if __name__ == '__main__':
    outp, d, labels = sys.argv[1], sys.argv[2], sys.argv[3:]
    res = [summarize(d, l) for l in labels if os.path.exists(f'{d}/{l}.json')]
    json.dump(res, open(outp, 'w'), indent=1)
    for x in res:
        c = x['contract']
        line = f"{x['label']:28s} wall {x['wall_s']:6.1f}s rss {x['rss_bytes']/2**30:5.2f}GiB req {c['total_requested']} supp {c['supported_share']:.3f} done {c['completed_share']:.3f} car_out {x['car_outward_mean_s']:.1f}"
        if 'transit' in x:
            t = x['by_mode']['transit']
            line += f" | transit done {t['completed']}/{t['requested']} unreach {t['unreachable']} wait_mean {x['transit']['wait_s'].get('mean', 0):.0f} d2d {x['transit']['door_to_door_s'].get('mean', 0):.0f} denied {x['transit']['persons_denied_at_least_once']} | walk {x['by_mode']['walk']['completed']}/{x['by_mode']['walk']['requested']} bike {x['by_mode']['bike']['completed']}/{x['by_mode']['bike']['requested']}"
        print(line)
