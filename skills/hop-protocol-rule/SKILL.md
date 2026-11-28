---
name: hop-protocol-rule
description: Create a new protocol rule file for hop (the single-port L4 protocol-sniffing multiplexer), including backends and regression tests, and verify it with `hop --test`. Use whenever the user asks to add, support, detect, recognize or route a new protocol or service through hop (e.g. "add Kafka", "support OpenVPN", "let Memcached go through the shared port"), or wants to tweak an existing rule under config_examples/protocols. Also use when asked what a protocol's first packet looks like for sniffing purposes.
---

# Add a protocol to hop

hop routes a TCP connection by inspecting the first bytes of the first packet. A new
protocol = one YAML file under `hop/config_examples/protocols/` plus a backend line in
`hop/config_examples/config.yaml`. No Rust changes.

The spec is `docs/protocol-dsl.md`; the rules below are the parts that bite.

## 1. Decide who speaks first

- **Client speaks first** (HTTP, TLS, SSH, SOCKS5, OpenVPN, WireGuard, MongoDB):
  `direction: client`, match on the client's first packet.
- **Server speaks first** (MySQL, VNC, RDP): `direction: server-greeting` plus
  `probe: <backend-name>` and `replay: server-greeting`. hop connects to the backend,
  reads the greeting, matches on that, and reuses the same connection for forwarding.

When unsure, look at the protocol's RFC or a real capture. Do not guess a signature;
say what you based it on in the file's header comment.

## 2. Find the signature

It must live within the first `sniff.bytes` bytes (148 in the example config) and be
checkable without sending anything.

Prefer, in order:

1. **Static atoms** — `hex`, `ascii`, `hex_at`, `ascii_at`, `range`, `min_length`,
   `max_length`, `length_between`, combined with `all` / `any` / `not`. These take part in
   load-time conflict detection and need no `assumes_unique`.
2. **`expr`** — only when you need arithmetic across fields, e.g. a length field that must
   equal a constant plus another field (`b[0,4] == 16 + b[8,4]`). Reads are big-endian
   unsigned; `b[off,len]` with constant `off`/`len` (len 1–8). No comparison chains
   (`a < b < c` is an error — write `a < b and b < c`). Requires `assumes_unique: true`.
3. **`regex`** — last resort, byte-mode, unanchored (anchor with `^`). Requires
   `assumes_unique: true`.

Tighten loose prefixes with a second condition so look-alike traffic is not misrouted:
SOCKS5 is not just `05` but `05` + a method count of 1–255.

Mind the byte order. Little-endian protocols still read naturally as bytes: WireGuard's
Handshake Initiation is `01 00 00 00` (type, LE) + three zero reserved bytes, so the
sender index sits at **offset 7**, not 4. Count the header fields before writing an offset.

## 3. Pick the priority

- Default `priority: 50`, like the other examples.
- Two rules whose offset-0 `ascii`/`hex` prefixes overlap (one is a prefix of the other)
  at the same direction **and** priority are a hard load error. Fix it by giving the more
  specific rule a higher priority — e.g. a `CONNECT` proxy rule must outrank the http
  rule, whose list contains `CONN`. Do not remove the shorter prefix from the other rule
  unless the user asks.
- Two `assumes_unique: true` rules cannot share a direction + priority. Give the new one
  a distinct value (e.g. 51, 52, …) and say why in a comment.

## 4. Write the file

Name it `hop/config_examples/protocols/NN-<protocol>.yaml` with the next free two-digit
number. Shape:

```yaml
# <Protocol> — <one line on what the first packet is and where this came from>
protocols:
  - name: <protocol>          # must match the backend key in config.yaml
    description: "<human-readable signature>"
    direction: client         # or server-greeting (+ probe / replay)
    priority: 50
    match:
      all:
        - hex: "..."          # hex string, no 0x, spaces optional
        - range: { offset: 7, length: 4, between: [1, 4294967295] }

tests:
  - proto: <protocol>
    bytes: "<hex>"           # plain hex string only — see pitfalls
  - not: <protocol>
    bytes: "<hex>"
```

Then add the backend to `hop/config_examples/config.yaml` under `backends:` (default
port, `host: 127.0.0.1`, aligned with the neighbours). Without it `--check` refuses to load.

If the rule needs `min_length: N`, `N` must be ≤ `sniff.bytes`. If the user wants a
longer check, raise `sniff.bytes` in `config.yaml` and comment why (the current value
is 148 because a WireGuard handshake is 148 bytes).

## 5. Write tests that can actually fail

Aim for one positive and two or three negatives per protocol:

- a realistic positive packet (real header fields, padded to the real length);
- a **near-miss negative**: right prefix, wrong second field (e.g. method count 0);
- a **too-short negative**: correct bytes but fewer than the rule needs — this is what
  catches a wrong offset or length;
- if it is one of a family, a sibling message type that must not match.

`not: <protocol>` passes when that protocol is *not* the match; the actual match may be
another protocol or none — that is fine.

## 6. Verify before reporting

```bash
cd hop && cargo build
./target/debug/hop -c config_examples --check   # must print the table, new protocol listed
./target/debug/hop -c config_examples --test    # must end with "tests: N passed, 0 failed"
```

Fix the rule (not the test) when a positive fails; fix the test when a negative was not
actually a near-miss. Report the final `tests:` line to the user.

## Pitfalls (all learned the hard way)

- YAML has no string concatenation: `bytes: "01" + "0000"` is a parse error. Write one
  plain hex string. Build it with a throwaway script and paste the result; never hand-count
  long zero padding — compute it (`'00' * n`) and assert the byte length.
- `sniff.bytes` caps every read. `min_length: 148` with `sniff.bytes: 128` can never match
  and fails silently as "no rule hit".
- The sniff window is the *first* packet, coalesced for up to 50 ms across TCP segments.
  Signatures at small offsets are safe; anything near the end of a large first packet is
  not — keep the needed bytes as close to offset 0 as possible.
- Unknown keys are hard errors (`ofset`, `value` in `ascii_at`, `assumes_uniq`).
  `ascii_at` takes `ascii`, not `value`.
- In directory mode `protocols[]` entries append; a second file defining the same `name`
  adds a branch to that protocol. Do not define one protocol in two files by accident.
- The root `protocols.yaml` is a separate, self-contained config with its own tests.
  Adding a protocol there too is optional and must not collide with an existing
  assumes_unique rule at the same priority (mongodb already sits at client/50).

## Report back

Tell the user, briefly: the file(s) created, the signature used and its source, the
backend port you assumed, the priority (and why, if not 50), and the `--test` result.
Flag anything you inferred rather than verified against a capture.
