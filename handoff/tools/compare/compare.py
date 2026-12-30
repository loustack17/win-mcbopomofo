"""compare.py LABEL OLD NEW [MARKS]

Without MARKS the traces must be equal. With MARKS (written by the fixed copy) a
sequence may differ only if its first differing event is one where a fix made
the difference; the hidden effects (F4 removing an unshown reading, 11 = F5's
remembered cursor) may surface later."""
import collections, itertools, re, sys

HEADER = re.compile(r'^(\d+) (\d+) ')
HIDDEN = (1 << 4) | (1 << 11)


def read(path):
    seeds = collections.OrderedDict()
    record = None
    for line in open(path, encoding='utf-8', errors='replace'):
        line = line.rstrip('\n')
        m = HEADER.match(line)
        if m:
            record = [line]
            seeds.setdefault(int(m.group(1)), []).append(record)
        elif record is not None:
            record.append(line)
    return seeds


label = sys.argv[1]
old, new = read(sys.argv[2]), read(sys.argv[3])
marks = {}
if len(sys.argv) > 4:
    for line in open(sys.argv[4]):
        seed, event, bits = map(int, line.split())
        marks.setdefault(seed, {})[event] = bits
total = 0
unexplained = []
explained = collections.Counter()
for seed in sorted(old.keys() | new.keys()):
    a, b = old.get(seed, []), new.get(seed, [])
    total += len(a)
    for i, (x, y) in enumerate(itertools.zip_longest(a, b)):
        if x == y:
            continue
        here = marks.get(seed, {}).get(i, 0)
        earlier = 0
        for event, bits in marks.get(seed, {}).items():
            if event < i:
                earlier |= bits & HIDDEN
        if here or earlier:
            bits = here or earlier
            for f in range(1, 12):
                if bits & (1 << f):
                    explained[('F%d' % f if f < 11 else 'F5-cancel') + ('' if here else '-later')] += 1
        else:
            unexplained.append((seed, i, a, b))
        break
print(f'{label}: events={total} sequences={len(old)} unexplained={len(unexplained)}')
for name, n in sorted(explained.items()):
    print(f'explained {name} {n}')
for seed, i, a, b in sorted(unexplained, key=lambda d: d[1])[:12]:
    print(f'  first difference in sequence {seed} at event {i}; events before it:')
    for record in a[max(0, i - 8):i]:
        print('      ', record[0])
    if i:
        for line in a[i - 1][1:]:
            print('        ', line[:300])
    for name, records in (('old', a), ('new', b)):
        for line in (records[i] if i < len(records) else ['<end>']):
            print('   ', name, line[:600])
sys.exit(1 if unexplained or total == 0 else 0)
