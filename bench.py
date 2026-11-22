#!/usr/bin/env python3
"""hop 性能压测：吞吐 / 延迟 / 并发连接数 / 嗅探开销。

mux 监听 127.0.0.1:18443，回显后端 10080(http) / 16379(redis)。
后端行为：收到数据原样回发，收到 FIN 后关闭。
"""
import argparse, asyncio, time, statistics, resource

MUX = ("127.0.0.1", 18443)
BACKEND_HTTP = ("127.0.0.1", 10080)
CHUNK = 64 * 1024

def rss_mb():
    return resource.getrusage(resource.RUSAGE_SELF).ru_maxrss / 1024

# ---------- 吞吐：单连接循环转发，固定时长 ----------
async def throughput_test(size_kb: int, duration: int):
    # 前缀保证命中 http 规则
    prefix = b"GET /bench HTTP/1.1\r\nHost: x\r\n\r\n"
    body = b"A" * (size_kb * 1024)
    payload = prefix + body
    total_rx = 0
    total_conn = 0
    start = time.monotonic()
    while time.monotonic() - start < duration:
        try:
            reader, writer = await asyncio.wait_for(
                asyncio.open_connection(*MUX), timeout=2)
            writer.write(payload)
            await writer.drain()
            # 等后端回显同样大小（前缀 + body 原样回发）
            expect = len(payload)
            got = 0
            while got < expect:
                data = await asyncio.wait_for(reader.read(min(CHUNK, expect - got)), timeout=2)
                if not data:
                    break
                got += len(data)
                total_rx += len(data)
            writer.close()
            try:
                await writer.wait_closed()
            except:
                pass
            total_conn += 1
        except (asyncio.TimeoutError, ConnectionError, OSError):
            break
    elapsed = time.monotonic() - start
    mb = total_rx / (1024 * 1024)
    print(f"[throughput] size={size_kb}KB duration={duration}s")
    print(f"  connections: {total_conn}")
    print(f"  total RX:    {mb:.1f} MB")
    print(f"  throughput:  {mb/elapsed:.2f} MB/s")
    print(f"  RSS:         {rss_mb():.1f} MB")

# ---------- 延迟：直连 vs 经 mux ----------
async def latency_test(samples: int):
    payload = b"GET /latency HTTP/1.1\r\nHost: x\r\n\r\n"
    async def one_rtt(addr):
        reader, writer = await asyncio.open_connection(*addr)
        t0 = time.monotonic()
        writer.write(payload)
        await writer.drain()
        await asyncio.wait_for(reader.read(1), timeout=2)
        dt = (time.monotonic() - t0) * 1e6
        writer.close()
        try: await writer.wait_closed()
        except: pass
        return dt

    for _ in range(20):
        await one_rtt(MUX)
        await one_rtt(BACKEND_HTTP)

    mux_lats, direct_lats = [], []
    for _ in range(samples):
        mux_lats.append(await one_rtt(MUX))
        direct_lats.append(await one_rtt(BACKEND_HTTP))

    def pctl(d, p):
        s = sorted(d)
        return s[min(int(len(s) * p / 100), len(s) - 1)]

    def stats(name, d):
        print(f"  {name:8s} mean={statistics.mean(d):8.1f}µs  "
              f"p50={pctl(d,50):8.1f}µs  p99={pctl(d,99):8.1f}µs  max={max(d):8.1f}µs")

    print(f"[latency] samples={samples}")
    stats("direct", direct_lats)
    stats("via-mux", mux_lats)
    print(f"  overhead:  +{statistics.mean(mux_lats)-statistics.mean(direct_lats):.1f}µs mean")
    print(f"  RSS:       {rss_mb():.1f} MB")

# ---------- 并发连接数 ----------
async def concurrency_test(max_conns: int):
    print(f"[concurrency] ramping to {max_conns}")
    conns, errors = [], 0
    for i in range(max_conns):
        try:
            r, w = await asyncio.wait_for(asyncio.open_connection(*MUX), timeout=5)
            conns.append((r, w))
        except Exception:
            errors += 1
        if i % 10000 == 0 and i > 0:
            print(f"  +{i} conns, RSS={rss_mb():.1f} MB")
        if i % 2000 == 0:
            await asyncio.sleep(0)
    print(f"  total: {len(conns)} open, {errors} errors")
    print(f"  RSS:   {rss_mb():.1f} MB")
    await asyncio.sleep(2)
    print(f"  RSS after 2s: {rss_mb():.1f} MB")
    for r, w in conns:
        w.close()
        try: await w.wait_closed()
        except: pass
    print(f"  closed, RSS: {rss_mb():.1f} MB")

# ---------- 嗅探开销：高并发短连接 ----------
async def sniff_test(concurrency: int, duration: int):
    payload = b"PING"
    total = 0
    lock = asyncio.Lock()
    start = time.monotonic()
    async def one():
        nonlocal total
        try:
            r, w = await asyncio.wait_for(asyncio.open_connection(*MUX), timeout=2)
            w.write(payload)
            await w.drain()
            await asyncio.wait_for(r.read(1), timeout=2)
            w.close()
            try: await w.wait_closed()
            except: pass
            async with lock:
                total += 1
        except (asyncio.TimeoutError, ConnectionError, OSError):
            pass
    stop_at = start + duration
    tasks = set()
    while time.monotonic() < stop_at:
        cur = len(tasks)
        for _ in range(min(concurrency - cur, 100)):
            t = asyncio.create_task(one())
            tasks.add(t)
            t.add_done_callback(tasks.discard)
        await asyncio.sleep(0.005)
    await asyncio.gather(*tasks, return_exceptions=True)
    elapsed = time.monotonic() - start
    print(f"[sniff] concurrency={concurrency} duration={duration}s")
    print(f"  completed: {total} short conns")
    print(f"  rate:      {total/elapsed:.0f} conn/s")
    print(f"  RSS:       {rss_mb():.1f} MB")

async def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--mode", choices=["throughput","latency","concurrency","sniff"], required=True)
    ap.add_argument("--size", type=int, default=64)
    ap.add_argument("--duration", type=int, default=10)
    ap.add_argument("--samples", type=int, default=500)
    ap.add_argument("--max-conns", type=int, default=10000)
    ap.add_argument("--concurrency", type=int, default=200)
    args = ap.parse_args()
    {"throughput": lambda: throughput_test(args.size, args.duration),
     "latency": lambda: latency_test(args.samples),
     "concurrency": lambda: concurrency_test(args.max_conns),
     "sniff": lambda: sniff_test(args.concurrency, args.duration)}[args.mode] if False else None
    if args.mode == "throughput": await throughput_test(args.size, args.duration)
    elif args.mode == "latency": await latency_test(args.samples)
    elif args.mode == "concurrency": await concurrency_test(args.max_conns)
    elif args.mode == "sniff": await sniff_test(args.concurrency, args.duration)

if __name__ == "__main__":
    asyncio.run(main())
