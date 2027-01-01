"""Usage: trim.py <frames dir> <seconds>: writes trim.txt for ffmpeg, starting at the first frame
that has the full window size (1280 wide) and lasting <seconds>."""
import subprocess, sys, os
d, secs = sys.argv[1], float(sys.argv[2])
L = open(os.path.join(d, 'times.txt')).read().split('\n')
names, durs = [], []
for i in range(0, len(L) - 1, 2):
    names.append(L[i].split("'")[1]); durs.append(float(L[i + 1].split()[1]))
def width(f):
    return subprocess.run(['ffprobe', '-v', 'error', '-show_entries', 'stream=width', '-of', 'csv=p=0', os.path.join(d, f)], capture_output=True, text=True).stdout.strip()
first = next(i for i in range(300) if width(names[i]) == '1280')
out, acc = [], 0
for n, t in zip(names[first:], durs[first:]):
    if acc >= secs: break
    out.append(f"file '{n}'\nduration {t:.4f}"); acc += t
open(os.path.join(d, 'trim.txt'), 'w').write('\n'.join(out) + '\n')
print('first', first, 'length', round(acc, 1))
