# hop — High Occupancy Ports

**一个端口，跑所有协议。**
**One port, every protocol.**

hop 蹲在一个 TCP 端口上，偷看每条连接开头的几个字节，认出它是 TLS、HTTP、Redis 还是 SSH，然后把整条连接原封不动转给对应的后端。想加新协议？不用改代码，写几行 YAML 就行。

hop sits on a single TCP port, peeks at the first few bytes of each connection — TLS? HTTP? Redis? SSH? — then pipes the whole thing to the right backend. Adding a protocol costs a few lines of YAML, not a single line of Rust.

## 快速上手 / Quick start

```bash
cargo build --release

# 先干跑：合并 + 校验 + 打印判定表，再跑 21 个内置回归用例
# （示例配置 protocols.yaml 在仓库外层的项目根目录）
./target/release/hop -c ../protocols.yaml --check
./target/release/hop -c ../protocols.yaml --test

# 真开跑。示例配置监听 0.0.0.0:8443，换端口用 -l 或环境变量 LISTEN_PORT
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

## 更多 / More

- `-c` 也能指向**目录**：递归加载全部 `*.yaml`，全局键后者覆盖、同名协议自动追加分支——想一协议一个文件随便拆（参考 `config_examples/`）。
- 完整 DSL 规范在项目外层的 `docs/protocol-dsl.md`；deb / rpm 打包和 systemd 单元在外层 `packaging/`。

- `-c` also accepts a **directory**: all `*.yaml` files load in order, globals override, same-name protocols append branches — split one file per protocol if you like (see `config_examples/`).
- The full DSL spec is `docs/protocol-dsl.md` in the parent tree; deb/rpm packaging and a systemd unit live in `packaging/`.
