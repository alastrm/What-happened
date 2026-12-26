"""External Windows sampler. Requires psutil. Prints aggregates only, never endpoint details."""
import argparse
import ipaddress
import json
import statistics
import time
from pathlib import Path
import psutil

parser = argparse.ArgumentParser()
parser.add_argument("pid", type=int)
parser.add_argument("--seconds", type=int, default=300)
parser.add_argument("--directory", type=Path)
args = parser.parse_args()
if args.seconds < 5 or args.seconds % 5:
    parser.error("--seconds must be a positive multiple of five")
root = psutil.Process(args.pid)
mib = 1024**2


def disk():
    if not args.directory:
        return {}
    files = list(args.directory.rglob("*"))
    sizes = {}
    for path in files:
        try:
            if path.is_file():
                sizes[path] = path.stat().st_size
        except FileNotFoundError:
            continue
    return {
        "directory": sum(sizes.values()),
        **{name: sizes.get(args.directory / name, 0) for name in
           ("history.sqlite3", "history.sqlite3-wal", "history.sqlite3-shm")}
    }


def snapshot(processes):
    totals = dict(cpu=0, rss=0, unique=0, private=0, handles=0, writes=0, reads=0,
                  loopback=0, external_tcp=0, established=0, established_443=0,
                  browser_tcp=0, child_tcp=0, udp=0, errors=0, processes=0)
    for proc in processes:
        try:
            with proc.oneshot():
                cpu = proc.cpu_times()
                memory = proc.memory_full_info()
                io = proc.io_counters()
                totals["cpu"] += cpu.user + cpu.system
                totals["rss"] += memory.rss
                totals["unique"] += memory.uss
                totals["private"] += memory.private
                totals["handles"] += proc.num_handles()
                totals["writes"] += io.write_bytes
                totals["reads"] += io.read_bytes
                totals["processes"] += 1
            for conn in proc.net_connections(kind="inet"):
                if conn.type.name == "SOCK_DGRAM":
                    totals["udp"] += 1
                elif conn.raddr:
                    ip = ipaddress.ip_address(conn.raddr.ip)
                    if (getattr(ip, "ipv4_mapped", None) or ip).is_loopback:
                        totals["loopback"] += 1
                        continue
                    totals["external_tcp"] += 1
                    if proc != root:
                        kind = "browser_tcp" if proc.ppid() == root.pid else "child_tcp"
                        totals[kind] += 1
                    if conn.status == psutil.CONN_ESTABLISHED:
                        totals["established"] += 1
                        if conn.raddr.port == 443:
                            totals["established_443"] += 1
        except (psutil.NoSuchProcess, psutil.AccessDenied):
            totals["errors"] += 1
    return totals


def summarize(rows):
    def series(key):
        return [row[key] for row in rows]
    def delta(key):
        return rows[-1][key] - rows[0][key]
    stats = {"one_core_pct": round(100 * delta("cpu") / elapsed, 4),
             "machine_pct": round(100 * delta("cpu") / elapsed / psutil.cpu_count(), 4),
             "read_bytes_delta": delta("reads"), "write_bytes_delta": delta("writes")}
    for key in ("rss", "unique", "private", "handles", "processes"):
        ys = series(key)
        scale = mib if key in ("rss", "unique", "private") else 1
        stats[key] = [round(y / scale, 3) for y in (ys[0], statistics.mean(ys), max(ys), ys[-1])]
    for key in ("loopback", "external_tcp", "established", "established_443",
                "browser_tcp", "child_tcp", "udp", "errors"):
        stats[key + "_samples"] = sum(n > 0 for n in series(key))
        stats[key + "_peak"] = max(series(key))
    return stats


host, web = [], []
initial = disk()
start = time.monotonic()
seen = set()
for i in range(args.seconds // 5 + 1):
    time.sleep(max(0, start + 5 * i - time.monotonic()))
    children = []
    missing = 0
    for child in root.children(recursive=True):
        try:
            if child.name().lower() == "msedgewebview2.exe":
                children.append(child)
        except (psutil.NoSuchProcess, psutil.AccessDenied):
            # Include the incomplete observation in the error count.
            missing += 1
    seen.update(children)
    host.append(snapshot([root]))
    web.append(snapshot(children))
    web[-1]["errors"] += missing
    if i % 12 == 0:
        print(i * 5, "seconds, host/WebView2 RSS MiB", host[-1]["rss"]/mib, web[-1]["rss"]/mib, flush=True)
elapsed = time.monotonic() - start
combined = [{k: h[k]+w[k] for k in h} for h, w in zip(host, web)]
print(json.dumps(dict(seconds=elapsed, samples=len(host), webview_processes_seen=len(seen), combined=summarize(combined),
                      host=summarize(host), web=summarize(web), before=initial, after=disk()), indent=2))
