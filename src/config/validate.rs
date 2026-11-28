//! 加载后全量校验：地址可解析性 / backends 覆盖 / assumes_unique 审计 / 前缀冲突 / probe 校验。

use super::*;
use std::collections::BTreeMap;
use std::net::ToSocketAddrs;

pub fn validate(cfg: &MergedConfig) -> Result<(), ConfigError> {
    // 0. 地址可解析性：支持 IP 字面量、主机名（DNS）与裸 IPv6。
    //    提前在 --check / 启动期暴露，避免"检查通过、运行时每条连接被丢弃"。
    if (cfg.listen.addr.as_str(), cfg.listen.port).to_socket_addrs().is_err() {
        return Err(ConfigError::Validate(format!(
            "listen addr '{}:{}' does not resolve",
            cfg.listen.addr, cfg.listen.port
        )));
    }
    for (name, b) in &cfg.backends {
        if (b.host.as_str(), b.port).to_socket_addrs().is_err() {
            return Err(ConfigError::Validate(format!(
                "backend '{name}' address {}:{} does not resolve",
                b.host, b.port
            )));
        }
    }

    // 0b. tests[] 必须恰有 proto / not 其一，否则运行 --test 时只是恒 FAIL，不如加载期报错
    for (i, t) in cfg.tests.iter().enumerate() {
        if t.proto.is_none() == t.not.is_none() {
            return Err(ConfigError::Validate(format!(
                "tests[{i}] needs exactly one of proto / not"
            )));
        }
    }

    // 1. sniff.default 与所有 probe 必须存在于 backends
    if !cfg.backends.contains_key(&cfg.sniff.default) {
        return Err(ConfigError::Validate(format!(
            "sniff.default '{}' has no backend",
            cfg.sniff.default
        )));
    }
    for p in &cfg.protocols {
        if p.direction == Direction::ServerGreeting {
            let probe = p.probe.as_deref().ok_or_else(|| {
                ConfigError::Validate(format!(
                    "protocol '{}' direction=server-greeting requires probe",
                    p.name
                ))
            })?;
            if !cfg.backends.contains_key(probe) {
                return Err(ConfigError::Validate(format!(
                    "protocol '{}' probe '{}' has no backend",
                    p.name, probe
                )));
            }
        }
        // 2. 每个协议名必须有 backend
        if !cfg.backends.contains_key(&p.name) {
            return Err(ConfigError::Validate(format!(
                "protocol '{}' has no backend entry",
                p.name
            )));
        }
        // 3. match 必填
        if p.match_.is_none() {
            return Err(ConfigError::Validate(format!(
                "protocol '{}' missing match",
                p.name
            )));
        }
    }

    // 4. assumes_unique 双向审计
    for p in &cfg.protocols {
        let has_unanalyzable = contains_expr_or_regex(p.match_.as_ref().unwrap());
        if has_unanalyzable && !p.assumes_unique {
            return Err(ConfigError::Validate(format!(
                "protocol '{}' contains expr/regex but lacks assumes_unique: true",
                p.name
            )));
        }
        if !has_unanalyzable && p.assumes_unique {
            return Err(ConfigError::Validate(format!(
                "protocol '{}' is statically analyzable; assumes_unique not allowed",
                p.name
            )));
        }
    }

    // 5. 前缀冲突检测（offset=0 的 ascii/hex 两两求交，仅同 direction+同 priority）
    //    同名协议的多分支视为同一协议，不做内部冲突检查。
    let mut by_dir: BTreeMap<(Direction, i64), Vec<(String, Vec<Vec<u8>>)>> = BTreeMap::new();
    for p in &cfg.protocols {
        let pf = collect_offset0_prefixes(p.match_.as_ref().unwrap());
        by_dir
            .entry((p.direction, p.priority))
            .or_default()
            .push((p.name.clone(), pf));
    }
    for ((dir, pri), group) in &by_dir {
        for i in 0..group.len() {
            for j in (i + 1)..group.len() {
                let (n1, ps1) = &group[i];
                let (n2, ps2) = &group[j];
                if n1 == n2 {
                    continue; // 同名多分支
                }
                for a in ps1 {
                    for b in ps2 {
                        if a.starts_with(b) || b.starts_with(a) {
                            return Err(ConfigError::Validate(format!(
                                "prefix conflict: {} {:?} vs {} {:?} (direction={:?} priority={})",
                                n1, a, n2, b, dir, pri
                            )));
                        }
                    }
                }
            }
        }
    }

    // 6. 双 assumes_unique 同 direction+同 priority 禁止
    let mut aups: BTreeMap<(Direction, i64), Vec<String>> = BTreeMap::new();
    for p in &cfg.protocols {
        if p.assumes_unique {
            aups.entry((p.direction, p.priority)).or_default().push(p.name.clone());
        }
    }
    for ((dir, pri), names) in &aups {
        if names.len() > 1 {
            return Err(ConfigError::Validate(format!(
                "multiple assumes_unique at same direction+priority: {:?} (direction={:?} priority={})",
                names, dir, pri
            )));
        }
    }

    Ok(())
}

fn contains_expr_or_regex(node: &MatchNode) -> bool {
    match node {
        MatchNode::Regex { .. } | MatchNode::Expr { .. } => true,
        MatchNode::Group(g) => {
            let mut r = false;
            if let Some(v) = &g.all { for x in v { if contains_expr_or_regex(x) { r = true; } } }
            if let Some(v) = &g.any { for x in v { if contains_expr_or_regex(x) { r = true; } } }
            if let Some(v) = &g.not { if contains_expr_or_regex(v) { r = true; } }
            r
        }
        _ => false,
    }
}

fn collect_offset0_prefixes(node: &MatchNode) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    fn walk(node: &MatchNode, out: &mut Vec<Vec<u8>>) {
        match node {
            MatchNode::AsciiPrefix { ascii } => out.push(ascii.as_bytes().to_vec()),
            MatchNode::HexPrefix { hex } => {
                if let Ok(b) = hex_to_bytes(hex) { out.push(b); }
            }
            MatchNode::AsciiPrefixAt { offset: 0, ascii } => out.push(ascii.as_bytes().to_vec()),
            MatchNode::HexPrefixAt { offset: 0, hex } => {
                if let Ok(b) = hex_to_bytes(hex) { out.push(b); }
            }
            MatchNode::Group(g) => {
                if let Some(v) = &g.all { for x in v { walk(x, out); } }
                if let Some(v) = &g.any { for x in v { walk(x, out); } }
                if let Some(v) = &g.not { walk(v, out); }
            }
            _ => {}
        }
    }
    walk(node, &mut out);
    out
}

pub fn hex_to_bytes(s: &str) -> Result<Vec<u8>, ConfigError> {
    let clean: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    if clean.len() % 2 != 0 {
        return Err(ConfigError::Yaml(format!("odd hex length: {s}")));
    }
    let mut out = Vec::with_capacity(clean.len() / 2);
    for i in (0..clean.len()).step_by(2) {
        let byte = u8::from_str_radix(&clean[i..i + 2], 16)
            .map_err(|e| ConfigError::Yaml(format!("bad hex {s}: {e}")))?;
        out.push(byte);
    }
    Ok(out)
}
