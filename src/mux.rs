//! 运行时：accept → sniff → classify → 可选 probe → 双向透传。

use crate::classify;
use crate::config::{MergedConfig, Replay};
use crate::rules::{compile, Ruleset};
use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::{timeout, Duration};

pub fn run(cfg: &MergedConfig, cli_port: Option<u16>) -> anyhow::Result<()> {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(run_async(cfg, cli_port))
}

async fn run_async(cfg: &MergedConfig, cli_port: Option<u16>) -> anyhow::Result<()> {
    crate::config::validate::validate(cfg)?;
    let rs = Arc::new(compile(cfg)?);

    let port = std::env::var("LISTEN_PORT")
        .ok()
        .and_then(|s| s.parse::<u16>().ok())
        .or(cli_port)
        .unwrap_or(cfg.listen.port);

    // (host, port) 形式支持主机名（DNS）与裸 IPv6 地址；可解析性已在 validate 校验
    let listener = TcpListener::bind((cfg.listen.addr.as_str(), port)).await?;
    let local = listener.local_addr()?;
    tracing::info!("hop: L4 sniff multiplexer listening on {local}");

    loop {
        let (client, peer) = listener.accept().await?;
        let rs = Arc::clone(&rs);
        let sniff_timeout = cfg.sniff.timeout;
        let sniff_bytes = cfg.sniff.bytes;
        let default_proto = cfg.sniff.default.clone();
        let backends = cfg.backends.clone();

        tokio::spawn(async move {
            handle(
                client, peer, rs, sniff_timeout, sniff_bytes,
                &default_proto, &backends,
            )
            .await;
        });
    }
}

async fn handle(
    mut client: TcpStream,
    peer: SocketAddr,
    rs: Arc<Ruleset>,
    sniff_timeout: f64,
    sniff_bytes: usize,
    default_proto: &str,
    backends: &BTreeMap<String, crate::config::Backend>,
) {
    // 阶段 1：读客户端首包（带超时，一次最多读 sniff_bytes 字节；DSL §3.1）
    let timeout_dur = Duration::from_secs_f64(sniff_timeout);
    let mut buf = vec![0u8; sniff_bytes];
    let (proto, replay, backend, greeting) =
        match timeout(timeout_dur, client.read(&mut buf[..])).await {
            // 客户端先发数据：client 方向规则判定（§3.1 步骤 2）
            Ok(Ok(n)) if n > 0 => {
                let first = &buf[..n];
                let hit = classify::match_client(first, &rs).map(|i| &rs.client[i]);
                let (proto, replay) = match hit {
                    Some(r) => (r.name.clone(), r.replay),
                    // 兜底协议不是规则、无 replay 字段：按 client-first 缺省处理
                    None => (default_proto.to_string(), None),
                };
                let mut backend = connect_backend(backends, &proto).await;
                // §3.3：replay != none 时把客户端首包转发给后端
                if replay != Some(Replay::None) {
                    if let Some(ref mut b) = backend {
                        let _ = b.write_all(first).await;
                        let _ = b.flush().await;
                    }
                }
                (proto, replay, backend, Vec::new())
            }
            // EOF / 读错误：连接已死，不进入探测
            Ok(_) => {
                tracing::debug!("{peer}: no first byte (EOF or error), dropping");
                return;
            }
            // 超时仍未发数据：server-first 探测（§3.1 步骤 3/4）
            Err(_) => {
                probe_server_first(&rs, backends, sniff_timeout, sniff_bytes, default_proto).await
            }
        };

    tracing::debug!("{peer}: classified as {proto}");

    let backend = match backend {
        Some(b) => b,
        // 探测全部未命中 → 回落 sniff.default 并连接之（§3.1 步骤 4）
        None => match connect_backend(backends, &proto).await {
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

async fn connect_backend(
    backends: &BTreeMap<String, crate::config::Backend>,
    proto: &str,
) -> Option<TcpStream> {
    let b = backends.get(proto)?;
    // (host, port) 形式支持主机名与裸 IPv6
    TcpStream::connect((b.host.as_str(), b.port)).await.ok()
}

/// server-first 探测（§3.1 步骤 3/4）：按 priority 逐条连接 probe 后端、读 greeting、
/// 跑规则 match；命中的探测连接直接复用为透传连接。全部未命中 → 回落 sniff.default。
async fn probe_server_first(
    rs: &Ruleset,
    backends: &BTreeMap<String, crate::config::Backend>,
    sniff_timeout: f64,
    sniff_bytes: usize,
    default_proto: &str,
) -> (String, Option<Replay>, Option<TcpStream>, Vec<u8>) {
    let timeout_dur = Duration::from_secs_f64(sniff_timeout);
    for r in &rs.server_greeting {
        let probe = match &r.probe {
            Some(p) => p.clone(),
            None => continue,
        };
        let b = match backends.get(&probe) {
            Some(b) => b,
            None => continue,
        };
        let stream = match timeout(timeout_dur, TcpStream::connect((b.host.as_str(), b.port))).await
        {
            Ok(Ok(s)) => s,
            _ => continue,
        };
        let mut s = stream;
        let mut gbuf = vec![0u8; sniff_bytes];
        let n = match timeout(timeout_dur, s.read(&mut gbuf[..sniff_bytes])).await {
            Ok(Ok(n)) if n > 0 => n,
            _ => continue,
        };
        let greeting = &gbuf[..n];
        if r.pred.eval(greeting) {
            return (r.name.clone(), r.replay, Some(s), greeting.to_vec());
        }
    }
    (default_proto.to_string(), None, None, Vec::new())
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
