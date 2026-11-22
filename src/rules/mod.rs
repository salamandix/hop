pub mod compile;
pub mod expr;

use crate::config::MergedConfig;
use compile::compile as do_compile;
pub use compile::{CompiledRule, Predicate, RuleError, Ruleset};

pub fn compile(cfg: &MergedConfig) -> Result<Ruleset, RuleError> {
    do_compile(cfg)
}

pub fn print_table(cfg: &MergedConfig) -> anyhow::Result<()> {
    crate::config::validate::validate(cfg)?;
    let rs = do_compile(cfg)?;
    println!("hop - protocol table (version {})", cfg.version);
    println!(
        "  sniff: timeout={}s bytes={} default={}",
        cfg.sniff.timeout, cfg.sniff.bytes, cfg.sniff.default
    );
    println!(
        "  listen: {}:{}",
        cfg.listen.addr, cfg.listen.port
    );
    println!();
    println!("  {:<14} {:<18} {:<8} {:<8} {:<14} -> backend",
             "protocol", "direction", "prio", "unique", "replay");
    for r in &rs.client {
        let replay = match r.replay {
            Some(crate::config::Replay::ClientFirst) => "client-first",
            Some(crate::config::Replay::ServerGreeting) => "server-greeting",
            Some(crate::config::Replay::None) => "none",
            None => "(default)",
        };
        println!("  {:<14} {:<18} {:<8} {:<8} {:<14} -> {}",
            r.name, "client", r.priority,
            if r.assumes_unique { "yes" } else { "-" },
            replay,
            backend_str(&cfg.backends, &r.name)
        );
    }
    for r in &rs.server_greeting {
        let replay = match r.replay {
            Some(crate::config::Replay::ClientFirst) => "client-first",
            Some(crate::config::Replay::ServerGreeting) => "server-greeting",
            Some(crate::config::Replay::None) => "none",
            None => "(default)",
        };
        println!("  {:<14} {:<18} {:<8} {:<8} {:<14} -> {}",
            r.name, "server-greeting", r.priority,
            if r.assumes_unique { "yes" } else { "-" },
            replay,
            backend_str(&cfg.backends, &r.name)
        );
    }
    Ok(())
}

fn backend_str(
    backends: &std::collections::BTreeMap<String, crate::config::Backend>,
    name: &str,
) -> String {
    backends
        .get(name)
        .map(|b| format!("{}:{}", b.host, b.port))
        .unwrap_or_else(|| "?".into())
}

pub fn run_tests(cfg: &MergedConfig) -> anyhow::Result<()> {
    crate::config::validate::validate(cfg)?;
    let rs = do_compile(cfg)?;
    let mut pass = 0;
    let mut fail = 0;
    for t in &cfg.tests {
        let buf = hex_to_bytes_test(&t.bytes)?;
        let dir = t.direction.unwrap_or(crate::config::Direction::Client);
        let rules = match dir {
            crate::config::Direction::Client => &rs.client,
            crate::config::Direction::ServerGreeting => &rs.server_greeting,
        };
        let hit: Option<&str> = rules.iter().find(|r| r.pred.eval(&buf)).map(|r| r.name.as_str());
        let ok = match (&t.proto, &t.not) {
            (Some(p), _) => hit.as_deref() == Some(p.as_str()),
            (None, Some(n)) => hit.as_deref() != Some(n.as_str()),
            (None, None) => false,
        };
        if ok {
            pass += 1;
            let tag = match (&t.proto, &t.not) {
                (Some(p), _) => format!("expect {p}"),
                (None, Some(n)) => format!("expect not {n}"),
                _ => "no assertion".into(),
            };
            println!("  PASS  {:04x}  {}  -> {:?}", buf.len(), tag, hit);
        } else {
            fail += 1;
            let tag = match (&t.proto, &t.not) {
                (Some(p), _) => format!("expect {p}"),
                (None, Some(n)) => format!("expect not {n}"),
                _ => "no assertion".into(),
            };
            eprintln!("  FAIL  {:04x}  {}  -> got {:?} (len {})",
                buf.len(), tag, hit, buf.len());
        }
    }
    println!();
    println!("tests: {pass} passed, {fail} failed");
    if fail > 0 {
        anyhow::bail!("{fail} test(s) failed");
    }
    Ok(())
}

fn hex_to_bytes_test(s: &str) -> anyhow::Result<Vec<u8>> {
    let clean: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    if clean.len() % 2 != 0 {
        anyhow::bail!("odd hex length: {s}");
    }
    let mut out = Vec::with_capacity(clean.len() / 2);
    for i in (0..clean.len()).step_by(2) {
        let byte = u8::from_str_radix(&clean[i..i + 2], 16)
            .map_err(|e| anyhow::anyhow!("bad hex {s}: {e}"))?;
        out.push(byte);
    }
    Ok(out)
}
