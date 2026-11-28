[English](README.md) | [简体中文](README.zh-CN.md)

# hop — High Occupancy Ports

**One port, every protocol.**

hop sits on a single TCP port, peeks at the first few bytes of each connection — TLS? HTTP? Redis? RDP? VNC? SSH? — then pipes the whole thing to the right backend. Adding a protocol costs a few lines of YAML, not a single line of Rust.

## Why you'd want this

- **Rented containers or slim cloud VMs usually expose exactly one port.** That's all you get — fine: put hop on it and stack as many services behind it as you like.
- **A crowd of machines behind NAT (a VM cluster, real boxes on a home LAN) sharing a single public IP.** Give each node just one external port, numbered by a memorable scheme. Say the prefix is `49`: everything on `192.168.1.33` answers at `<public-IP>:49033`, everything on `192.168.1.157` at `<public-IP>:49157` — each node runs its own hop on its assigned port, fanning traffic out to its local services. The only thing to memorize is the `<public-IP>:49xxx` rule.
- One port, both worlds: **RDP / VNC / SSH** for remote management and **HTTP / databases / message queues** as real services, at the same time.
- **Server-first protocols work: MySQL, VNC, RDP and the like.** These servers speak first and wait for the client, so there is no client packet to sniff. When a client stays silent, hop connects to the backend, reads the server greeting and matches on that instead — then forwards that same connection, so the client sees exactly one greeting. Prefix-only multiplexers (sslh included) can only route by the client's first packet, so these protocols fall through to the default backend there.

## Quick start

Install the deb or rpm, then:

```bash
sudo systemctl enable --now hop
```

The service listens on port **8443** by default — tune that in `/etc/hop/config.yaml`. All protocols ship disabled: rename the `.off` suffix away to enable one, e.g.:

```bash
sudo mv /etc/hop/protocols/01-tls.yaml.off /etc/hop/protocols/01-tls.yaml
sudo systemctl restart hop
```

...and TLS forwarding is live. `hop -c /etc/hop --check` dry-runs the merged config without starting anything.

### From source

```bash
cargo build --release

# Dry-run: merge + validate + print the decision table, then run the 21
# built-in regression cases (protocols.yaml lives in the project root,
# one level above this repo directory)
./target/release/hop -c ../protocols.yaml --check
./target/release/hop -c ../protocols.yaml --test

# Actually listen. Override the port with -l or the LISTEN_PORT env var
./target/release/hop -c ../protocols.yaml
```

Build, dry-run, test, then listen. The listen port can be overridden with `-l 9443` or the `LISTEN_PORT` env var (env wins over everything).

## Let an AI agent write the rule for you

A ready-made agent skill lives at [`skills/hop-protocol-rule/SKILL.md`](skills/hop-protocol-rule/SKILL.md). It walks an agent through the whole job: deciding whether the client or the server speaks first, pinning down the signature from the spec rather than guessing, choosing static conditions over `expr`/`regex`, avoiding prefix conflicts, writing tests that can actually fail, and verifying with `hop --check` / `--test`. Open the repository in your agent and ask:

> Add Memcached to hop. Backend on 127.0.0.1, port 11211.

You get a new file under `config_examples/protocols/`, a backend line in `config.yaml`, and regression cases — already validated. Review the signature against a real capture before trusting it in production; the agent reports what it inferred.

## Config file

```yaml
listen: { addr: "0.0.0.0", port: 8443 }
sniff:  { timeout: 1.5, bytes: 128, default: http }   # timeout, sniff length, fallback backend

backends:
  ssh:   { host: 127.0.0.1, port: 22 }
  redis: { host: 127.0.0.1, port: 6379 }
  mysql: { host: 127.0.0.1, port: 3306 }

protocols:
  - name: ssh                # first packet starts with "SSH-2.0"
    direction: client
    priority: 50
    match:
      ascii: "SSH-2.0"

  - name: mysql              # client stays quiet → fetch the server greeting, byte 5 is 0x0a
    direction: server-greeting
    probe: mysql
    replay: server-greeting
    priority: 50
    match:
      all:
        - min_length: 5
        - hex_at: { offset: 4, hex: "0a" }
```

Plain prefixes (`ascii` / `hex`) cover most protocols; trickier ones reach for `range`, `expr` (a hardened integer mini-language, e.g. MongoDB's `b[0,4] == 16 + b[8,4]`) or byte-mode `regex`. Loading runs prefix-conflict detection, and `expr`/`regex` rules must declare `assumes_unique: true`.

## Stress test

We put a release build through a real stress round, with a rule set mirroring the production `protocols.yaml`. Short version first: **hop is fit for personal and small-team production use**. Treat the numbers below as a load sanity check, not a certification — hop is a single process with no HA story (no health checks, no hot reload) and no client-IP passthrough (no PROXY protocol / transparent mode).

| Metric | Result |
|---|---|
| Concurrency | 50,000 connections, 0 errors. Memory per connection depends on its phase: ~5 KB while sniffing; ~34 KB once forwarding (two 16 KB copy buffers) — measured on 0.1.3 with 3,000 idle forwarded connections |
| Sniffing throughput | ~120K req/s; the classification logic itself takes < 1µs |
| Forwarding throughput | 71.7 MB/s (bottleneck is the Python test client, not hop) |
| Latency overhead | < 10µs in theory (the measured delta is mostly test-harness noise) |
| Idle cost | 6 MB RSS / 0% CPU |

The forwarding path is GC-free with zero allocations, so memory and CPU scale linearly with connection count, and the idle footprint stays out of the host's way. Full methodology and reproduction steps live in `docs/perf-benchmark.md` in the parent tree; the harness is `bench.py` in this repo (bring your own mock echo backends).

**Since 0.1.3** the forwarding path is hardened without getting heavier: backend connects time out (reusing `sniff.timeout`) instead of hanging for the OS retry period; a first packet split across TCP segments is coalesced for up to 50 ms, so length-checking rules (`expr`, `range`) no longer miss intermittently; each probe backend is connected at most once per silent client; and a panic in one connection is contained to that connection instead of aborting the process. Re-measured on 0.1.3, idle RSS (~5 MB), latency overhead and short-connection rate are unchanged versus 0.1.2 within run-to-run noise; the x86_64 binary grew from 3.01 MB to 3.23 MB, the cost of unwinding panics instead of aborting.

## Note

hop routes **by protocol only** (sniffing first bytes) — **HTTP Host-header (vhost) routing is not implemented, and that's deliberate**: it's nginx's job. Need name-based dispatch? Just layer nginx in and point hop's http backend at it.

## More

- `-c` also accepts a **directory**: all `*.yaml` files load in order, globals override, same-name protocols append branches — split one file per protocol if you like (nine ready-made templates in `config_examples/`: TLS, HTTP, Redis, MySQL, PostgreSQL, SSH, MongoDB, RDP, VNC).
