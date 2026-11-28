//! 规则编译：YAML match 树 → 有序谓词列表（按 direction + priority）。

use super::expr::{self, Program};
use crate::config::validate::hex_to_bytes;
use crate::config::*;
use regex::bytes::Regex;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum RuleError {
    #[error("rule: {0}")]
    Compile(String),
    #[error(transparent)]
    Expr(#[from] expr::ExprError),
    #[error(transparent)]
    Config(#[from] ConfigError),
    #[error("regex: {0}")]
    Regex(String),
}

/// 单个谓词：对 buf 求值 → bool。
#[derive(Debug)]
pub enum Predicate {
    Prefix(Vec<u8>),
    PrefixAt { off: usize, bytes: Vec<u8> },
    MinLen(usize),
    MaxLen(usize),
    LenBetween(usize, usize),
    Range { off: usize, len: usize, lo: u64, hi: u64 },
    Regex(Regex),
    Charset { offsets: Vec<usize>, set: CharSet },
    Expr(Program),
    Not(Box<Predicate>),
    All(Vec<Predicate>),
    Any(Vec<Predicate>),
}

#[derive(Debug)]
pub struct CharSet(Vec<bool>);
impl CharSet {
    fn parse(spec: &str) -> Result<Self, RuleError> {
        let mut b = vec![false; 256];
        let chars: Vec<char> = spec.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            if i + 2 < chars.len() && chars[i + 1] == '-' {
                let (lo, hi) = (chars[i], chars[i + 2]);
                if !lo.is_ascii() || !hi.is_ascii() || lo > hi {
                    return Err(RuleError::Compile(format!("bad charset range {spec}")));
                }
                for c in lo as u8..=hi as u8 { b[c as usize] = true; }
                i += 3;
            } else {
                let c = chars[i];
                if !c.is_ascii() {
                    return Err(RuleError::Compile(format!("non-ascii in charset {spec}")));
                }
                b[c as usize] = true;
                i += 1;
            }
        }
        Ok(Self(b))
    }
    fn contains(&self, c: u8) -> bool { self.0[c as usize] }
}

impl Predicate {
    pub fn eval(&self, buf: &[u8]) -> bool {
        match self {
            Predicate::Prefix(p) => buf.starts_with(p),
            Predicate::PrefixAt { off, bytes } => {
                *off + bytes.len() <= buf.len() && buf[*off..].starts_with(bytes)
            },
            Predicate::MinLen(n) => buf.len() >= *n,
            Predicate::MaxLen(n) => buf.len() <= *n,
            Predicate::LenBetween(a, b) => buf.len() >= *a && buf.len() <= *b,
            Predicate::Range { off, len, lo, hi } => {
                if *off + *len > buf.len() { return false; }
                let mut v: u64 = 0;
                for i in 0..*len {
                    v = (v << 8) | (buf[*off + i] as u64);
                }
                v >= *lo && v <= *hi
            }
            Predicate::Regex(r) => {
                // 字节模式匹配（regex::bytes）：嗅探缓冲是原始二进制（可能非法 UTF-8），
                // 不得先转 str（旧实现对非 UTF-8 缓冲匹配空串，规则永不命中）
                r.is_match(buf)
            }
            Predicate::Charset { offsets, set } => {
                for &o in offsets {
                    if o >= buf.len() { return false; }
                    if !set.contains(buf[o]) { return false; }
                }
                true
            }
            Predicate::Expr(p) => p.eval(buf),
            Predicate::Not(p) => !p.eval(buf),
            Predicate::All(v) => v.iter().all(|p| p.eval(buf)),
            Predicate::Any(v) => v.iter().any(|p| p.eval(buf)),
        }
    }

    /// 判定该谓词所需的最少字节数；短于此则结果取决于“还没读到的字节”，不能当真。
    /// Not / All / Any 的子节点一律计入（保守）；MaxLen / LenBetween 依赖实际读到的
    /// 长度，无法给出需求，返回 0。
    fn need_bytes(&self) -> usize {
        match self {
            Predicate::Prefix(p) => p.len(),
            Predicate::PrefixAt { off, bytes } => off + bytes.len(),
            Predicate::MinLen(n) => *n,
            Predicate::Range { off, len, .. } => off + len,
            Predicate::Charset { offsets, .. } => offsets.iter().map(|o| o + 1).max().unwrap_or(0),
            Predicate::Expr(p) => p.max_load_end().unwrap_or(0),
            Predicate::Not(p) => p.need_bytes(),
            Predicate::All(v) | Predicate::Any(v) => v.iter().map(Predicate::need_bytes).max().unwrap_or(0),
            Predicate::MaxLen(_) | Predicate::LenBetween(..) | Predicate::Regex(_) => 0,
        }
    }
}

pub struct CompiledRule {
    pub name: String,
    pub probe: Option<String>,
    pub replay: Option<Replay>,
    pub priority: i64,
    pub assumes_unique: bool,
    pub pred: Predicate,
}

pub struct Ruleset {
    pub client: Vec<CompiledRule>,
    pub server_greeting: Vec<CompiledRule>,
    /// client 规则集中最远的读取需求（封顶 sniff.bytes）：嗅探至少凑够这么多字节才可判定。
    pub need_bytes: usize,
    /// 每个 server-greeting 规则的需求，与 `server_greeting` 同下标。
    pub greeting_need: Vec<usize>,
}

pub fn compile(cfg: &MergedConfig) -> Result<Ruleset, RuleError> {
    let mut client: Vec<CompiledRule> = Vec::new();
    let mut server_greeting: Vec<CompiledRule> = Vec::new();

    for p in &cfg.protocols {
        let node = p.match_.as_ref().ok_or_else(|| {
            RuleError::Compile(format!("protocol {} missing match", p.name))
        })?;
        let pred = compile_node(node)?;
        let rule = CompiledRule {
            name: p.name.clone(),
            probe: p.probe.clone(),
            replay: p.replay,
            priority: p.priority,
            assumes_unique: p.assumes_unique,
            pred,
        };
        match p.direction {
            Direction::Client => client.push(rule),
            Direction::ServerGreeting => server_greeting.push(rule),
        }
    }
    client.sort_by(|a, b| b.priority.cmp(&a.priority));
    server_greeting.sort_by(|a, b| b.priority.cmp(&a.priority));
    let cap = cfg.sniff.bytes;
    let need_bytes = client.iter().map(|r| r.pred.need_bytes()).max().unwrap_or(0).min(cap);
    let greeting_need = server_greeting.iter().map(|r| r.pred.need_bytes().min(cap)).collect();
    Ok(Ruleset { client, server_greeting, need_bytes, greeting_need })
}

fn compile_node(node: &MatchNode) -> Result<Predicate, RuleError> {
    match node {
        MatchNode::Group(g) => {
            if g.is_empty() {
                return Err(RuleError::Compile("empty group node".into()));
            }
            let mut conjuncts: Vec<Predicate> = Vec::new();
            if let Some(items) = &g.all {
                for it in items {
                    conjuncts.push(compile_node(it)?);
                }
            }
            if let Some(items) = &g.any {
                let ps: Vec<Predicate> = items.iter().map(|b| compile_node(b)).collect::<Result<_, _>>()?;
                conjuncts.push(Predicate::Any(ps));
            }
            if let Some(n) = &g.not {
                conjuncts.push(Predicate::Not(Box::new(compile_node(n)?)));
            }
            if conjuncts.len() == 1 {
                Ok(conjuncts.pop().unwrap())
            } else {
                Ok(Predicate::All(conjuncts))
            }
        }
        // 原子条件（展平到 MatchNode）
        MatchNode::AsciiPrefix { ascii } => Ok(Predicate::Prefix(ascii.as_bytes().to_vec())),
        MatchNode::HexPrefix { hex } => Ok(Predicate::Prefix(hex_to_bytes(hex)?)),
        MatchNode::AsciiPrefixAt { offset, ascii } => Ok(Predicate::PrefixAt { off: *offset, bytes: ascii.as_bytes().to_vec() }),
        MatchNode::HexPrefixAt { offset, hex } => Ok(Predicate::PrefixAt { off: *offset, bytes: hex_to_bytes(hex)? }),
        MatchNode::MinLength { min_length } => Ok(Predicate::MinLen(*min_length)),
        MatchNode::MaxLength { max_length } => Ok(Predicate::MaxLen(*max_length)),
        MatchNode::LengthBetween { lo, hi } => Ok(Predicate::LenBetween(*lo, *hi)),
        MatchNode::Range { offset, length, lo, hi } => Ok(Predicate::Range {
            off: *offset, len: *length, lo: *lo, hi: *hi,
        }),
        MatchNode::Regex { regex } => {
            // 字节模式匹配（等价 Python re bytes 语义）：包一层 (?-u:...)，
            // 使 \xNN 转义匹配原始字节而非其 UTF-8 编码（regex crate 默认 unicode 模式下
            // \xff 匹配的是 U+00FF 的两字节编码）。用户可在模式内用 (?u:...) 局部重开。
            let wrapped = format!("(?-u:{regex})");
            let re = Regex::new(&wrapped)
                .map_err(|e| RuleError::Regex(format!("{regex}: {e}")))?;
            Ok(Predicate::Regex(re))
        }
        MatchNode::Charset { offsets, set } => Ok(Predicate::Charset {
            offsets: offsets.clone(),
            set: CharSet::parse(set)?,
        }),
        MatchNode::Expr { expr } => Ok(Predicate::Expr(expr::compile(expr)?)),
    }
}

// compile_atomic 已合并到 compile_node（Atomic 展平到 MatchNode）

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regex_matches_raw_bytes() {
        // 非 UTF-8 字节必须能被匹配（回归：旧实现转 str 失败后匹配空串）
        let pred = compile_node(&MatchNode::Regex { regex: "\\xff\\xfe".into() }).unwrap();
        assert!(pred.eval(&[0xff, 0xfe, 0x00]));
        assert!(!pred.eval(&[0xfe, 0xff]));
    }

    #[test]
    fn regex_anchored_search() {
        // 非锚定搜索语义（re.search 风格），^ 可锚定
        let pred = compile_node(&MatchNode::Regex { regex: "^GET".into() }).unwrap();
        assert!(pred.eval(b"GET / HTTP/1.1"));
        assert!(!pred.eval(b"XGET"));
        let mid = compile_node(&MatchNode::Regex { regex: "HTTP/1\\.[01]".into() }).unwrap();
        assert!(mid.eval(b"GET / HTTP/1.1\r\n"));
    }
}
