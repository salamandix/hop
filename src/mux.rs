//! 运行时：accept → sniff → classify → 可选 probe → 双向透传。

use crate::classify;
use crate::config::{Backend, MergedConfig, Replay};
use crate::rules::{compile, Ruleset};
use std::collections::BTreeMap;
use std::net::{SocketAddr, ToSocketAddrs};
use std::sync::Arc;

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::{timeout, timeout_at, Duration, Instant};

/// 首包跨 TCP 段到达时的合并窗口：首字节之后最多再等这么久把后续片段凑齐。
const SNIFF_COALESCE: Duration = Duration::from_millis(50);

/// 启动时创建一次、所有连接共享的上下文。
struct Ctx {
    rs: Ruleset,
    sniff_timeout: Duration,
    sniff_bytes: usize,
    connect_timeout: Duration,
    default_proto: String,
    /// 协议名 → 启动期解析好的地址（主机名的 DNS 变化需重启生效）。
    backends: BTreeMap<String, Vec<SocketAddr>>,
}

pub fn run(cfg: &MergedConfig, cli_port: Option<u16>) -> anyhow::Result<()> {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(run_async(cfg, cli_port))
}

/// 生效的监听端口：LISTEN_PORT env > -p CLI > listen.port。
pub fn effective_port(cfg: &MergedConfig, cli_port: Option<u16>) -> u16 {
    match std::env::var("LISTEN_PORT") {
        Ok(s) => match s.parse::<u16>() {
            Ok(p) => p,
            Err(_) => {
                tracing::warn!("LISTEN_PORT {s:?} is not a valid port; ignoring");
                cli_port.unwrap_or(cfg.listen.port)
            }
        },
        Err(_) => cli_port.unwrap_or(cfg.listen.port),
    }
}

fn build_ctx(cfg: &MergedConfig) -> anyhow::Result<Ctx> {
    let sniff_timeout = Duration::from_secs_f64(cfg.sniff.timeout);
    let mut backends = BTreeMap::new();
    for (name, b) in &cfg.backends {
        backends.insert(name.clone(), resolve(name, b)?);
    }
    Ok(Ctx {
        rs: compile(cfg)?,
        sniff_timeout,
        sniff_bytes: cfg.sniff.bytes,
        // 建连超时复用嗅探超时：后端 SYN 黑洞时不让客户端干等 OS 级重试（~2min）
        connect_timeout: sniff_timeout,
        default_proto: cfg.sniff.default.clone(),
        backends,
    })
}

fn resolve(name: &str, b: &Backend) -> anyhow::Result<Vec<SocketAddr>> {
    let addrs: Vec<SocketAddr> = (b.host.as_str(), b.port)
        .to_socket_addrs()
        .map_err(|e| anyhow::anyhow!("backend '{name}' address {}:{}: {e}", b.host, b.port))?
        .collect();
    if addrs.is_empty() {
        anyhow::bail!("backend '{name}' address {}:{} resolves to nothing", b.host, b.port);
    }
    Ok(addrs)
}

async fn run_async(cfg: &MergedConfig, cli_port: Option<u16>) -> anyhow::Result<()> {
    crate::config::validate::validate(cfg)?;
    let ctx = Arc::new(build_ctx(cfg)?);

    let port = effective_port(cfg, cli_port);

    // (host, port) 形式支持主机名（DNS）与裸 IPv6 地址；可解析性已在 validate 校验
    let listener = TcpListener::bind((cfg.listen.addr.as_str(), port)).await?;
    let local = listener.local_addr()?;
    tracing::info!("hop: L4 sniff multiplexer listening on {local}");

    loop {
        let (client, peer) = listener.accept().await?;
        let ctx = Arc::clone(&ctx);
        tokio::spawn(async move { handle(client, peer, ctx).await });
    }
}

async fn handle(client: TcpStream, peer: SocketAddr, ctx: Arc<Ctx>) {
    let mut client = client;
    let _ = client.set_nodelay(true);

    // 阶段 1：读客户端首包（带超时，一次最多读 sniff_bytes 字节；DSL §3.1）
    let mut buf = vec![0u8; ctx.sniff_bytes];
    let rs = &ctx.rs;
    let need = rs.need_bytes;
    let (proto, replay, backend, greeting) =
        match timeout(ctx.sniff_timeout, client.read(&mut buf[..])).await {
            // 客户端先发数据：client 方向规则判定（§3.1 步骤 2）
            Ok(Ok(n)) if n > 0 => {
                // 首包可能跨 TCP 段：规则还要看更多字节且尚无规则命中时，短窗口内继续凑
                let n = coalesce(&mut client, &mut buf, n, |b| {
                    b.len() >= need || classify::match_client(b, rs).is_some()
                })
                .await;
                let first = &buf[..n];
                let hit = classify::match_client(first, rs).map(|i| &rs.client[i]);
                let (proto, replay) = match hit {
                    Some(r) => (r.name.clone(), r.replay),
                    // 兜底协议不是规则、无 replay 字段：按 client-first 缺省处理
                    None => (ctx.default_proto.clone(), None),
                };
                let mut backend = match connect_backend(&ctx, &proto).await {
                    Some(b) => b,
                    None => {
                        tracing::warn!("{peer}: backend {proto} unreachable, dropping");
                        return;
                    }
                };
                // §3.3：replay != none 时把客户端首包转发给后端
                if replay != Some(Replay::None) {
                    let _ = backend.write_all(first).await;
                    let _ = backend.flush().await;
                }
                (proto, replay, Some(backend), Vec::new())
            }
            // EOF / 读错误：连接已死，不进入探测
            Ok(_) => {
                tracing::debug!("{peer}: no first byte (EOF or error), dropping");
                return;
            }
            // 超时仍未发数据：server-first 探测（§3.1 步骤 3/4）
            Err(_) => probe_server_first(&ctx).await,
        };

    tracing::debug!("{peer}: classified as {proto}");

    let backend = match backend {
        Some(b) => b,
        // 探测全部未命中 → 回落 sniff.default 并连接之（§3.1 步骤 4）
        None => match connect_backend(&ctx, &proto).await {
            Some(b) => {
                tracing::debug!("{peer}: no probe matched, falling back to {proto}");
                b
            }
            None => {
                tracing::warn!("{peer}: backend {proto} unreachable, dropping");
                return;
            }
        },
    };

    // §3.3：server-greeting 命中且 replay != none 时，greeting 先回发客户端再桥接
    if !greeting.is_empty() && replay != Some(Replay::None) {
        let _ = client.write_all(&greeting).await;
        let _ = client.flush().await;
    }

    pump_both(client, backend).await;
}

/// 首包分段到达时继续读（A4）：直到 `decided(&buf[..n])` 为真、读满 buf、对端 EOF / 出错，
/// 或 SNIFF_COALESCE 窗口到期。返回累计读到的字节数。调用方须已读到 n > 0。
async fn coalesce<R: AsyncRead + Unpin>(
    r: &mut R,
    buf: &mut [u8],
    mut n: usize,
    decided: impl Fn(&[u8]) -> bool,
) -> usize {
    let deadline = Instant::now() + SNIFF_COALESCE;
    while n < buf.len() && !decided(&buf[..n]) {
        match timeout_at(deadline, r.read(&mut buf[n..])).await {
            Ok(Ok(k)) if k > 0 => n += k,
            _ => break,
        }
    }
    n
}

async fn connect_backend(ctx: &Ctx, proto: &str) -> Option<TcpStream> {
    let addrs = ctx.backends.get(proto)?;
    let stream = timeout(ctx.connect_timeout, TcpStream::connect(addrs.as_slice()))
        .await
        .ok()?
        .ok()?;
    let _ = stream.set_nodelay(true);
    Some(stream)
}

/// server-first 探测（§3.1 步骤 3/4）：按 priority 逐条连接 probe 后端、读 greeting、
/// 跑规则 match；命中的探测连接直接复用为透传连接。全部未命中 → 回落 sniff.default。
/// 每个 probe 后端只连一次：共享该后端的所有规则按 priority 依次对同一份 greeting 求值。
async fn probe_server_first(ctx: &Ctx) -> (String, Option<Replay>, Option<TcpStream>, Vec<u8>) {
    let rs = &ctx.rs;
    let mut tried: Vec<&str> = Vec::new();
    for r in rs.server_greeting.iter() {
        let probe = r.probe.as_deref().unwrap_or("");
        if probe.is_empty() || tried.contains(&probe) {
            continue;
        }
        tried.push(probe);
        let mut s = match connect_backend(ctx, probe).await {
            Some(s) => s,
            None => continue,
        };
        // 该后端上所有规则的读取需求之和的上界：凑不齐就无法判定任何一条
        let need = rs
            .server_greeting
            .iter()
            .zip(&rs.greeting_need)
            .filter(|(x, _)| x.probe.as_deref() == Some(probe))
            .map(|(_, need)| *need)
            .max()
            .unwrap_or(0);
        let mut gbuf = vec![0u8; ctx.sniff_bytes];
        let n = match timeout(ctx.sniff_timeout, s.read(&mut gbuf[..])).await {
            Ok(Ok(n)) if n > 0 => n,
            _ => continue,
        };
        let n = coalesce(&mut s, &mut gbuf, n, |g| {
            g.len() >= need
                || rs.server_greeting.iter().zip(&rs.greeting_need).any(|(x, _)| {
                    x.probe.as_deref() == Some(probe) && x.pred.eval(g)
                })
        })
        .await;
        let greeting = &gbuf[..n];
        let hit = rs
            .server_greeting
            .iter()
            .find(|x| x.probe.as_deref() == Some(probe) && x.pred.eval(greeting));
        if let Some(r) = hit {
            return (r.name.clone(), r.replay, Some(s), greeting.to_vec());
        }
    }
    (ctx.default_proto.clone(), None, None, Vec::new())
}

/// 双向透传：两个独立任务，各自 16KB 栈缓冲。
async fn pump_both(client: TcpStream, backend: TcpStream) {
    let (mut c_rd, mut c_wr) = client.into_split();
    let (mut b_rd, mut b_wr) = backend.into_split();
    let _ = tokio::join!(
        pipe(&mut c_rd, &mut b_wr),
        pipe(&mut b_rd, &mut c_wr),
    );
}

async fn pipe<R, W>(src: &mut R, dst: &mut W)
where
    R: tokio::io::AsyncRead + Unpin,
    W: tokio::io::AsyncWrite + Unpin,
{
    let mut buf = [0u8; 16 * 1024];
    loop {
        match src.read(&mut buf).await {
            Ok(0) => break,
            Ok(n) => {
                if dst.write_all(&buf[..n]).await.is_err() {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    let _ = dst.shutdown().await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::duplex;

    fn rt() -> tokio::runtime::Runtime {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
    }

    #[test]
    fn coalesce_joins_a_split_first_packet() {
        rt().block_on(async {
            let (mut rd, mut wr) = duplex(64);
            let writer = tokio::spawn(async move {
                // mongodb 帧的前 8 字节与后 4 字节分两段到达
                wr.write_all(&[0, 0, 0, 32, 0, 0, 0, 1]).await.unwrap();
                tokio::time::sleep(Duration::from_millis(10)).await;
                wr.write_all(&[0, 0, 0, 16]).await.unwrap();
                tokio::time::sleep(Duration::from_millis(200)).await;
            });
            let mut buf = [0u8; 128];
            let n = rd.read(&mut buf).await.unwrap();
            let n = coalesce(&mut rd, &mut buf, n, |b| b.len() >= 12).await;
            assert_eq!(n, 12);
            assert_eq!(&buf[..12], &[0, 0, 0, 32, 0, 0, 0, 1, 0, 0, 0, 16]);
            writer.await.unwrap();
        });
    }

    #[test]
    fn coalesce_stops_as_soon_as_decided() {
        rt().block_on(async {
            let (mut rd, mut wr) = duplex(64);
            let writer = tokio::spawn(async move {
                wr.write_all(b"PING\r\n").await.unwrap();
                tokio::time::sleep(Duration::from_millis(300)).await;
                wr.write_all(b"more").await.unwrap();
            });
            let mut buf = [0u8; 128];
            let n = rd.read(&mut buf).await.unwrap();
            let t0 = Instant::now();
            let n = coalesce(&mut rd, &mut buf, n, |b| b.starts_with(b"PING")).await;
            assert_eq!(&buf[..n], b"PING\r\n");
            assert!(t0.elapsed() < SNIFF_COALESCE, "must not wait out the window");
            writer.await.unwrap();
        });
    }

    #[test]
    fn coalesce_gives_up_after_the_window() {
        rt().block_on(async {
            let (mut rd, mut wr) = duplex(64);
            let writer = tokio::spawn(async move {
                wr.write_all(b"abc").await.unwrap();
                tokio::time::sleep(Duration::from_secs(5)).await;
            });
            let mut buf = [0u8; 128];
            let n = rd.read(&mut buf).await.unwrap();
            let t0 = Instant::now();
            let n = coalesce(&mut rd, &mut buf, n, |_| false).await;
            assert_eq!(n, 3);
            assert!(t0.elapsed() < SNIFF_COALESCE * 4);
            writer.abort();
        });
    }
}
