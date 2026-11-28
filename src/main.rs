//! hop - Single-port L4 protocol-sniffing multiplexer.
//!
//! CLI:
//!   hop -c <PATH>            # PATH 为文件或目录（目录则递归加载 *.yaml/*.yml）
//!   hop -c <PATH> --check    # 合并 + 校验 + 打印判定表
//!   hop -c <PATH> --test     # --check 基础上跑 tests[] 回归
//!   hop -c <PATH> -l 8443    # 覆盖监听端口（env LISTEN_PORT 优先级最高）

mod config;
mod rules;
mod mux;
mod classify;

use clap::Parser;
use std::path::PathBuf;
use tracing_subscriber::EnvFilter;

#[derive(Parser, Debug)]
#[command(name = "hop", version, about)]
struct Cli {
    /// 配置文件路径（文件或目录；目录则递归加载 *.yaml/*.yml）
    #[arg(short, long, required = true)]
    config: PathBuf,

    /// 覆盖监听端口（env LISTEN_PORT 优先级最高）
    #[arg(short, long)]
    listen_port: Option<u16>,

    /// 合并 + 校验 + 打印判定表（不启动 mux）
    #[arg(long)]
    check: bool,

    /// --check 基础上跑 tests[] 回归
    #[arg(long)]
    test: bool,
}

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let cli = Cli::parse();
    let cfg = config::load(&cli.config)?;

    if cli.check || cli.test {
        rules::print_table(&cfg, mux::effective_port(&cfg, cli.listen_port))?;
    }
    if cli.test {
        rules::run_tests(&cfg)?;
    }
    if !cli.check && !cli.test {
        mux::run(&cfg, cli.listen_port)?;
    }
    Ok(())
}
