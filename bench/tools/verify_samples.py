"""Independent nearest-rank verification of TholosBench latency artifacts."""
import argparse
import csv
import json
from collections import defaultdict
from pathlib import Path


def verify(report, rows, require_samples=False):
    groups = defaultdict(list)
    for row in rows:
        metric = row['metric']
        iteration, ns = int(row['iteration']), int(row['ns'])
        if not metric or iteration != len(groups[metric]) or ns < 0:
            raise ValueError(f'invalid sample sequence: {metric}')
        groups[metric].append(ns)
    seen = set()
    count = 0
    for thesis in report['theses']:
        for metric in thesis['metrics']:
            name = metric['id']
            if name in seen:
                raise ValueError(f'duplicate metric: {name}')
            seen.add(name)
            quantiles = [metric.get(f'p{p}') for p in (50, 95, 99)]
            values = groups.pop(name, [])
            if all(q is None for q in quantiles):
                if values:
                    raise ValueError(f'unreported samples: {name}')
                continue
            if (not values or metric.get('skipped') or metric['unit'] != 'ns'
                    or metric['samples'] != len(values)):
                raise ValueError(f'invalid sample count or metadata: {name}')
            ordered = sorted(values)
            expected = [ordered[(p * len(ordered) + 99) // 100 - 1]
                        for p in (50, 95, 99)]
            if quantiles != expected:
                raise ValueError(f'quantile mismatch: {name}: {quantiles} != {expected}')
            count += 1
    if groups:
        raise ValueError(f'unknown sample metrics: {sorted(groups)}')
    if require_samples and not count:
        raise ValueError('no sampled metric verified')
    return count


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('report', type=Path)
    parser.add_argument('samples', type=Path)
    parser.add_argument('--require-samples', action='store_true')
    args = parser.parse_args()
    with args.report.open(encoding='utf-8') as file:
        report = json.load(file)
    with args.samples.open(encoding='utf-8', newline='') as file:
        rows = csv.DictReader(file)
        if rows.fieldnames != ['metric', 'iteration', 'ns']:
            raise ValueError('unexpected raw sample schema')
        count = verify(report, rows, args.require_samples)
    print(f'{count} sampled metric(s) verified; scalar metrics not covered')


if __name__ == '__main__':
    main()
