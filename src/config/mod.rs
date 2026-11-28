pub mod load;
pub mod validate;

use std::collections::BTreeMap;
use thiserror::Error;

pub const MAX_SUPPORTED_VERSION: u32 = 2;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("yaml: {0}")]
    Yaml(String),
    #[error("config: {0}")]
    Validate(String),
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct Sniff {
    #[serde(default = "default_timeout")]
    pub timeout: f64,
    #[serde(default = "default_bytes")]
    pub bytes: usize,
    pub default: String,
}
fn default_timeout() -> f64 { 1.5 }
fn default_bytes() -> usize { 128 }

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Backend {
    pub host: String,
    pub port: u16,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Listen {
    #[serde(default = "default_addr")]
    pub addr: String,
    pub port: u16,
}
fn default_addr() -> String { "0.0.0.0".into() }

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Protocol {
    pub name: String,
    #[serde(default)]
    pub direction: Direction,
    #[serde(default)]
    pub probe: Option<String>,
    #[serde(default)]
    pub replay: Option<Replay>,
    #[serde(default)]
    pub priority: i64,
    #[serde(default)]
    pub assumes_unique: bool,
    /// 注释性文字，运行时忽略。
    #[serde(default)]
    #[allow(dead_code)]
    pub description: Option<String>,
    #[serde(rename = "match")]
    pub match_: Option<MatchNode>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Direction {
    #[default]
    Client,
    ServerGreeting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Replay {
    ClientFirst,
    ServerGreeting,
    None,
}

/// 匹配条件树。用自定义 Deserialize（serde untagged 对递归 + Option<Vec> 不可靠）。
/// 策略：先看是否有 all/any/not 键 → Group；否则按单键匹配原子条件。
#[derive(Debug, Clone)]
pub enum MatchNode {
    AsciiPrefixAt { offset: usize, ascii: String },
    HexPrefixAt { offset: usize, hex: String },
    AsciiPrefix { ascii: String },
    HexPrefix { hex: String },
    MinLength { min_length: usize },
    MaxLength { max_length: usize },
    LengthBetween { lo: usize, hi: usize },
    Range { offset: usize, length: usize, lo: u64, hi: u64 },
    Regex { regex: String },
    Charset { offsets: Vec<usize>, set: String },
    Expr { expr: String },
    Group(GroupNode),
}

#[derive(Debug, Clone)]
pub struct GroupNode {
    pub all: Option<Vec<Box<MatchNode>>>,
    pub any: Option<Vec<Box<MatchNode>>>,
    pub not: Option<Box<MatchNode>>,
}

impl GroupNode {
    pub fn is_empty(&self) -> bool {
        self.all.is_none() && self.any.is_none() && self.not.is_none()
    }
}

const ATOMIC_KEYS: &[&str] = &[
    "hex_at", "ascii_at", "ascii", "hex", "offset", "min_length", "max_length",
    "length_between", "range", "regex", "charset", "expr",
];

impl<'de> serde::Deserialize<'de> for MatchNode {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        let v = serde_yaml::Value::deserialize(d)?;
        let mapping = v
            .as_mapping()
            .ok_or_else(|| D::Error::custom("match must be a mapping"))?;

        // 严格键集：拼写错的键（`ofset`、`value`）直接报错，而不是静默退化成别的条件
        let mut keys: Vec<&str> = Vec::new();
        for k in mapping.keys() {
            keys.push(k.as_str().ok_or_else(|| D::Error::custom("match keys must be strings"))?);
        }
        let is_group_key = |k: &str| matches!(k, "all" | "any" | "not");
        if keys.iter().any(|k| is_group_key(k)) {
            if let Some(bad) = keys.iter().find(|k| !is_group_key(k)) {
                return Err(D::Error::custom(format!(
                    "group node may only contain all/any/not, found extra key '{bad}'"
                )));
            }
        } else {
            if let Some(bad) = keys.iter().find(|k| !ATOMIC_KEYS.contains(k)) {
                return Err(D::Error::custom(format!("unknown match condition key '{bad}'")));
            }
            let conds: Vec<&&str> = keys.iter().filter(|k| **k != "offset").collect();
            let [cond] = conds.as_slice() else {
                return Err(D::Error::custom(format!(
                    "match node needs exactly one condition key, got {keys:?}"
                )));
            };
            if keys.contains(&"offset") && !matches!(**cond, "ascii" | "hex") {
                return Err(D::Error::custom(format!(
                    "'offset' is only valid next to ascii/hex, found next to '{cond}'"
                )));
            }
        }

        // 组合节点：含 all/any/not 任一键
        let has_group_key = mapping.contains_key(&serde_yaml::Value::String("all".into()))
            || mapping.contains_key(&serde_yaml::Value::String("any".into()))
            || mapping.contains_key(&serde_yaml::Value::String("not".into()));
        if has_group_key {
            let parse_list = |val: &serde_yaml::Value| -> Result<Vec<Box<MatchNode>>, String> {
                let seq = val
                    .as_sequence()
                    .ok_or_else(|| "must be a list".to_string())?;
                seq.iter()
                    .map(|item| Ok(Box::new(MatchNode::from_value(item)?)))
                    .collect()
            };
            let all = mapping
                .get(&serde_yaml::Value::String("all".into()))
                .map(parse_list)
                .transpose()
                .map_err(|e| D::Error::custom(format!("all: {e}")))?;
            let any = mapping
                .get(&serde_yaml::Value::String("any".into()))
                .map(parse_list)
                .transpose()
                .map_err(|e| D::Error::custom(format!("any: {e}")))?;
            let not = mapping
                .get(&serde_yaml::Value::String("not".into()))
                .map(|v| MatchNode::from_value(v).map(Box::new))
                .transpose()
                .map_err(|e| D::Error::custom(format!("not: {e}")))?;
            let g = GroupNode { all, any, not };
            if g.is_empty() {
                return Err(D::Error::custom("group node must have at least one of all/any/not"));
            }
            return Ok(MatchNode::Group(g));
        }

        // 原子条件：按单键匹配
        // 支持 "hex_at: { offset, hex }" 和 "ascii_at: { offset, ascii }" 写法
        if let Some(v) = mapping.get(&serde_yaml::Value::String("hex_at".into())) {
            let m = v.as_mapping().ok_or_else(|| D::Error::custom("hex_at must be mapping"))?;
            let offset = m.get(&serde_yaml::Value::String("offset".into())).and_then(|x| x.as_u64()).ok_or_else(|| D::Error::custom("hex_at.offset required"))? as usize;
            let hex = m.get(&serde_yaml::Value::String("hex".into())).and_then(|x| x.as_str()).ok_or_else(|| D::Error::custom("hex_at.hex required"))?.to_string();
            return Ok(MatchNode::HexPrefixAt { offset, hex });
        }
        if let Some(v) = mapping.get(&serde_yaml::Value::String("ascii_at".into())) {
            let m = v.as_mapping().ok_or_else(|| D::Error::custom("ascii_at must be mapping"))?;
            let offset = m.get(&serde_yaml::Value::String("offset".into())).and_then(|x| x.as_u64()).ok_or_else(|| D::Error::custom("ascii_at.offset required"))? as usize;
            let ascii = m.get(&serde_yaml::Value::String("ascii".into())).and_then(|x| x.as_str()).ok_or_else(|| D::Error::custom("ascii_at.ascii required"))?.to_string();
            return Ok(MatchNode::AsciiPrefixAt { offset, ascii });
        }
        if let Some(v) = mapping.get(&serde_yaml::Value::String("ascii".into())) {
            let ascii = v.as_str().ok_or_else(|| D::Error::custom("ascii must be string"))?.to_string();
            if let Some(off_v) = mapping.get(&serde_yaml::Value::String("offset".into())) {
                let offset = off_v.as_u64().ok_or_else(|| D::Error::custom("offset must be uint"))? as usize;
                return Ok(MatchNode::AsciiPrefixAt { offset, ascii });
            }
            return Ok(MatchNode::AsciiPrefix { ascii });
        }
        if let Some(v) = mapping.get(&serde_yaml::Value::String("hex".into())) {
            let hex = v.as_str().ok_or_else(|| D::Error::custom("hex must be string"))?.to_string();
            if let Some(off_v) = mapping.get(&serde_yaml::Value::String("offset".into())) {
                let offset = off_v.as_u64().ok_or_else(|| D::Error::custom("offset must be uint"))? as usize;
                return Ok(MatchNode::HexPrefixAt { offset, hex });
            }
            return Ok(MatchNode::HexPrefix { hex });
        }
        if let Some(v) = mapping.get(&serde_yaml::Value::String("min_length".into())) {
            return Ok(MatchNode::MinLength {
                min_length: v.as_u64().ok_or_else(|| D::Error::custom("min_length must be uint"))? as usize,
            });
        }
        if let Some(v) = mapping.get(&serde_yaml::Value::String("max_length".into())) {
            return Ok(MatchNode::MaxLength {
                max_length: v.as_u64().ok_or_else(|| D::Error::custom("max_length must be uint"))? as usize,
            });
        }
        if let Some(v) = mapping.get(&serde_yaml::Value::String("length_between".into())) {
            let seq = v.as_sequence().ok_or_else(|| D::Error::custom("length_between must be [lo,hi]"))?;
            if seq.len() != 2 {
                return Err(D::Error::custom("length_between must have exactly 2 elements"));
            }
            let lo = seq[0].as_u64().ok_or_else(|| D::Error::custom("lo must be uint"))? as usize;
            let hi = seq[1].as_u64().ok_or_else(|| D::Error::custom("hi must be uint"))? as usize;
            return Ok(MatchNode::LengthBetween { lo, hi });
        }
        if let Some(v) = mapping.get(&serde_yaml::Value::String("range".into())) {
            let m = v.as_mapping().ok_or_else(|| D::Error::custom("range must be mapping"))?;
            let offset = m.get(&serde_yaml::Value::String("offset".into())).and_then(|x| x.as_u64()).ok_or_else(|| D::Error::custom("range.offset required"))? as usize;
            let length = m.get(&serde_yaml::Value::String("length".into())).and_then(|x| x.as_u64()).ok_or_else(|| D::Error::custom("range.length required"))? as usize;
            let between = m.get(&serde_yaml::Value::String("between".into())).and_then(|x| x.as_sequence()).ok_or_else(|| D::Error::custom("range.between required"))?;
            if between.len() != 2 {
                return Err(D::Error::custom("range.between must have 2 elements"));
            }
            let lo = between[0].as_u64().ok_or_else(|| D::Error::custom("between[0] must be uint"))?;
            let hi = between[1].as_u64().ok_or_else(|| D::Error::custom("between[1] must be uint"))?;
            return Ok(MatchNode::Range { offset, length, lo, hi });
        }
        if let Some(v) = mapping.get(&serde_yaml::Value::String("regex".into())) {
            return Ok(MatchNode::Regex {
                regex: v.as_str().ok_or_else(|| D::Error::custom("regex must be string"))?.to_string(),
            });
        }
        if let Some(v) = mapping.get(&serde_yaml::Value::String("charset".into())) {
            let m = v.as_mapping().ok_or_else(|| D::Error::custom("charset must be mapping"))?;
            let offsets_seq = m.get(&serde_yaml::Value::String("offsets".into())).and_then(|x| x.as_sequence()).ok_or_else(|| D::Error::custom("charset.offsets required"))?;
            let set = m.get(&serde_yaml::Value::String("set".into())).and_then(|x| x.as_str()).ok_or_else(|| D::Error::custom("charset.set required"))?.to_string();
            let mut offsets = Vec::with_capacity(offsets_seq.len());
            for x in offsets_seq {
                offsets.push(
                    x.as_u64()
                        .ok_or_else(|| D::Error::custom("charset offset must be uint"))? as usize,
                );
            }
            return Ok(MatchNode::Charset { offsets, set });
        }
        if let Some(v) = mapping.get(&serde_yaml::Value::String("expr".into())) {
            return Ok(MatchNode::Expr {
                expr: v.as_str().ok_or_else(|| D::Error::custom("expr must be string"))?.to_string(),
            });
        }
        Err(D::Error::custom(format!(
            "unknown match condition: {v:?}"
        )))
    }
}

/// 从 serde_yaml::Value 直接构造 MatchNode（用于递归解析 list 元素）。
impl MatchNode {
    pub fn from_value(v: &serde_yaml::Value) -> Result<Self, String> {
        // 用一个内部 Deserializer 适配器
        #[derive(serde::Deserialize)]
        #[serde(transparent)]
        struct Wrap(MatchNode);
        let w: Wrap = serde_yaml::from_value(v.clone()).map_err(|e| e.to_string())?;
        Ok(w.0)
    }
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TestCase {
    #[serde(default)]
    pub proto: Option<String>,
    #[serde(default)]
    pub not: Option<String>,
    pub bytes: String,
    #[serde(default)]
    pub direction: Option<Direction>,
}

/// 合并后的完整配置。
#[derive(Debug)]
pub struct MergedConfig {
    pub sniff: Sniff,
    pub listen: Listen,
    pub backends: BTreeMap<String, Backend>,
    pub protocols: Vec<Protocol>,
    pub tests: Vec<TestCase>,
    pub version: u32,
}

/// 原始 yaml 顶层结构（单文件视角）。sniff / listen 逐 key 合并，故字段全为 Option。
#[derive(Debug, Default, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFile {
    #[serde(default)]
    version: Option<u32>,
    #[serde(default)]
    sniff: Option<RawSniff>,
    #[serde(default)]
    listen: Option<RawListen>,
    #[serde(default)]
    backends: Option<std::collections::BTreeMap<String, Backend>>,
    #[serde(default)]
    protocols: Option<Vec<Protocol>>,
    #[serde(default)]
    tests: Option<Vec<TestCase>>,
}

#[derive(Debug, Default, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawSniff {
    pub timeout: Option<f64>,
    pub bytes: Option<usize>,
    pub default: Option<String>,
}

#[derive(Debug, Default, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawListen {
    pub addr: Option<String>,
    pub port: Option<u16>,
}

pub use load::load;
