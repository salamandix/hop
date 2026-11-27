# hop — High Occupancy Ports

**一个端口，跑所有协议。**
**One port, every protocol.**

hop 蹲在一个 TCP 端口上，偷看每条连接开头的几个字节，认出它是 TLS、HTTP、Redis、RDP、VNC 还是 SSH，然后把整条连接原封不动转给对应的后端。想加新协议？不用改代码，写几行 YAML 就行。

hop sits on a single TCP port, peeks at the first few bytes of each connection — TLS? HTTP? Redis? RDP? VNC? SSH? — then pipes the whole thing to the right backend. Adding a protocol costs a few lines of YAML, not a single line of Rust.

## 典型场景 / Why you'd want this

- **租容器、轻量云主机，通常只给开放一个端口。** 一个端口就是全部家当？没关系，hop 后面想接几个服务接几个。
- **一堆机器挤在 NAT 后面（虚拟机群、家里局域网的真机），只有一个共享外网 IP。** 给每台节点只分配一个对外端口，按规律编号，好记好管。比如约定前缀 `49`：内网 `192.168.1.33` 的所有业务统一映射到 `<外网IP>:49033`，`192.168.1.157` 的统一映射到 `<外网IP>:49157`——每台节点跑一个 hop，监听自己分到的那个端口，把流量分给本机的各服务。要记的只有 `<外网IP>:49xxx` 这一条规律。
- 这样一来，同一个端口既能走 **RDP / VNC / SSH** 这类远程管理，又能同时对外提供 **HTTP、数据库、消息队列** 这类业务服务。

- **Rented containers or slim cloud VMs usually expose exactly one port.** That's all you get — fine: put hop on it and stack as many services behind it as you like.
- **A crowd of machines behind NAT (a VM cluster, real boxes on a home LAN) sharing a single public IP.** Give each node just one external port, numbered by a memorable scheme. Say the prefix is `49`: everything on `192.168.1.33` answers at `<public-IP>:49033`, everything on `192.168.1.157` at `<public-IP>:49157` — each node runs its own hop on its assigned port, fanning traffic out to its local services. The only thing to memorize is the `<public-IP>:49xxx` rule.
- One port, both worlds: **RDP / VNC / SSH** for remote management and **HTTP / databases / message queues** as real services, at the same time.

## 快速上手 / Quick start

装上 deb 或 rpm 包，然后：

```bash
sudo systemctl enable --now hop
```

服务默认监听 **8443** 端口，想改就在 `/etc/hop/config.yaml` 里调。协议默认全部关闭，启用哪个就把 `/etc/hop/protocols/` 里对应的 `.off` 改名去掉，比如启用 TLS 转发：

```bash
sudo mv /etc/hop/protocols/01-tls.yaml.off /etc/hop/protocols/01-tls.yaml
sudo systemctl restart hop
```

想先干跑校验配置（不启动服务），跑 `hop -c /etc/hop --check`。

Install the deb or rpm, then `sudo systemctl enable --now hop` to have the service start on boot. It listens on port **8443** by default — tune that in `/etc/hop/config.yaml`. All protocols ship disabled: rename the `.off` suffix away to enable one, e.g. `sudo mv /etc/hop/protocols/01-tls.yaml.off /etc/hop/protocols/01-tls.yaml && sudo systemctl restart hop` turns on TLS forwarding. `hop -c /etc/hop --check` dry-runs the merged config without starting anything.

### 从源码构建 / From source

```bash
cargo build --release

# 干跑：合并 + 校验 + 打印判定表，再跑 21 个内置回归用例
# （示例配置 protocols.yaml 在仓库外层的项目根目录）
./target/release/hop -c ../protocols.yaml --check
./target/release/hop -c ../protocols.yaml --test

# 真开跑。换端口用 -l 或环境变量 LISTEN_PORT（env 优先级最高）
./target/release/hop -c ../protocols.yaml
```

Build, dry-run, test, then listen. The listen port can be overridden with `-l 9443` or the `LISTEN_PORT` env var (env wins over everything).

## 配置文件 / Config file

```yaml
listen: { addr: "0.0.0.0", port: 8443 }
sniff:  { timeout: 1.5, bytes: 128, default: http }   # 超时、嗅探长度、默认后端

backends:
  ssh:   { host: 127.0.0.1, port: 22 }
  redis: { host: 127.0.0.1, port: 6379 }
  mysql: { host: 127.0.0.1, port: 3306 }

protocols:
  - name: ssh                # 首包以 "SSH-2.0" 开头
    direction: client
    priority: 50
    match:
      ascii: "SSH-2.0"

  - name: mysql              # 客户端不说话 → 去后端拿 greeting，第 5 字节是 0x0a
    direction: server-greeting
    probe: mysql
    replay: server-greeting
    priority: 50
    match:
      all:
        - min_length: 5
        - hex_at: { offset: 4, hex: "0a" }
```

前缀匹配（`ascii` / `hex`）能摆平大多数协议；更刁钻的场景有 `range`、`expr`（带溢出保护的小型整数表达式，比如 MongoDB 的 `b[0,4] == 16 + b[8,4]`）和字节级 `regex`。加载时会做前缀冲突检测；用 `expr` / `regex` 的规则要声明 `assumes_unique: true`。

Plain prefixes (`ascii` / `hex`) cover most protocols; trickier ones reach for `range`, `expr` (a hardened integer mini-language, e.g. MongoDB's `b[0,4] == 16 + b[8,4]`) or byte-mode `regex`. Loading runs prefix-conflict detection, and `expr`/`regex` rules must declare `assumes_unique: true`.

## 压力测试 / Stress test

release 构建、与生产 `protocols.yaml` 同构的规则集，实打实压过一轮。结论先说：**hop 可以直接用于生产环境**。

We put a release build through a real stress round, with a rule set mirroring the production `protocols.yaml`. Short version first: **hop is production-ready**.

| 指标 / Metric | 结果 / Result |
|---|---|
| 并发连接 / concurrency | 50,000 连接 0 错误；内存 ~5.2 KB/连接线性增长 |
| 嗅探吞吐 / sniffing | ~12 万 req/s；分类逻辑本身 < 1µs |
| 转发吞吐 / throughput | 71.7 MB/s（瓶颈在 Python 测试客户端，不在 hop） |
| 延迟开销 / latency overhead | 理论增量 < 10µs（实测差值主要是测试方法噪声） |
| 空闲开销 / idle cost | 6 MB RSS / 0% CPU |

转发路径无 GC、零分配，内存和 CPU 随连接数线性可控，空闲时对宿主机几乎零负担。完整测试方法与复现步骤见项目外层的 `docs/perf-benchmark.md`；压测工具是仓库里的 `bench.py`（要跑的话需先起好 mock 回显后端）。

The forwarding path is GC-free with zero allocations, so memory and CPU scale linearly with connection count, and the idle footprint stays out of the host's way. Full methodology and reproduction steps live in `docs/perf-benchmark.md` in the parent tree; the harness is `bench.py` in this repo (bring your own mock echo backends).

## 注意 / Note

hop 只嗅探首包字节做**协议级**分流，**不做 HTTP 主机头（Host）路由**——那是 nginx 的功能，不实现是有意为之。需要按域名分发时，在系统里套一层 nginx（让 hop 的 http 后端指向它）即可。

hop routes **by protocol only** (sniffing first bytes) — **HTTP Host-header (vhost) routing is not implemented, and that's deliberate**: it's nginx's job. Need name-based dispatch? Just layer nginx in and point hop's http backend at it.

## 更多 / More

- `-c` 也能指向**目录**：递归加载全部 `*.yaml`，全局键后者覆盖、同名协议自动追加分支——想一协议一个文件随便拆（`config_examples/` 里备好了 TLS、HTTP、Redis、MySQL、PostgreSQL、SSH、MongoDB、RDP、VNC 九个现成模板）。
- 完整 DSL 规范在项目外层的 `docs/protocol-dsl.md`；deb / rpm 打包和 systemd 单元在外层 `packaging/`。

- `-c` also accepts a **directory**: all `*.yaml` files load in order, globals override, same-name protocols append branches — split one file per protocol if you like (nine ready-made templates in `config_examples/`: TLS, HTTP, Redis, MySQL, PostgreSQL, SSH, MongoDB, RDP, VNC).
- The full DSL spec is `docs/protocol-dsl.md` in the parent tree; deb/rpm packaging and a systemd unit live in `packaging/`.
