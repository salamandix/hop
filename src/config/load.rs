//! 配置加载：递归收集 yaml 文件 → 字典序 → 合并 → version 校验。

use super::*;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

/// 递归收集路径下所有 *.yaml / *.yml。
/// - 单文件：直接返回 [path]。
/// - 目录：DFS，跟随符号链接，用 canonicalize 后的路径字符串防环。
/// 返回按路径字典序排序的列表（确定性）。
pub fn collect_files(root: &Path) -> Result<Vec<PathBuf>, ConfigError> {
    let mut out = Vec::new();
    let mut visited_dirs: HashSet<String> = HashSet::new();
    collect_inner(root, &mut out, &mut visited_dirs)?;
    out.sort();
    out.dedup();
    Ok(out)
}

fn collect_inner(
    p: &Path,
    out: &mut Vec<PathBuf>,
    visited: &mut HashSet<String>,
) -> Result<(), ConfigError> {
    let meta = fs::symlink_metadata(p)?;
    let ft = meta.file_type();
    let is_dir = ft.is_dir()
        || (ft.is_symlink() && fs::metadata(p).map(|m| m.is_dir()).unwrap_or(false));

    if is_dir {
        // 防环：用 canonicalize 后的路径字符串作为键
        if let Ok(canon) = p.canonicalize() {
            let key = canon.to_string_lossy().into_owned();
            if !visited.insert(key) {
                tracing::warn!("skip loop: {}", p.display());
                return Ok(());
            }
        }
        let rd = fs::read_dir(p)?;
        for e in rd {
            let e = e?;
            let path = e.path();
            let eft = e.file_type()?;
            let is_link = eft.is_symlink();
            let is_real_dir = eft.is_dir()
                || (is_link && fs::metadata(&path).map(|m| m.is_dir()).unwrap_or(false));
            let is_real_file = eft.is_file()
                || (is_link && fs::metadata(&path).map(|m| m.is_file()).unwrap_or(false));
            if is_real_file {
                if is_yaml_ext(&path) {
                    out.push(path);
                }
            } else if is_real_dir {
                collect_inner(&path, out, visited)?;
            }
        }
    } else if is_yaml_ext(p) {
        out.push(p.to_path_buf());
    }
    Ok(())
}

fn is_yaml_ext(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("yaml") || e.eq_ignore_ascii_case("yml"))
        .unwrap_or(false)
}

/// 加载并合并。
/// 合并语义（用户拍板）：
///   - sniff / backends / listen / version：后加载文件覆盖先加载（逐 key 覆盖）
///   - protocols[]：同名追加（扩展 any 分支）
///   - tests[]：追加
///   - version：取最大值；任一文件 version > MAX_SUPPORTED_VERSION → 拒绝
pub fn load(root: &Path) -> Result<MergedConfig, ConfigError> {
    let files = collect_files(root)?;
    if files.is_empty() {
        return Err(ConfigError::Validate(format!(
            "no .yaml/.yml files found under {}",
            root.display()
        )));
    }

    let mut sniff = RawSniff::default();
    let mut listen = RawListen::default();
    let mut backends: BTreeMap<String, Backend> = BTreeMap::new();
    let mut protocols: Vec<Protocol> = Vec::new();
    let mut tests: Vec<TestCase> = Vec::new();
    let mut version: u32 = 0;

    for f in &files {
        let text = fs::read_to_string(f)?;
        let raw: RawFile = serde_yaml::from_str(&text)
            .map_err(|e| ConfigError::Yaml(format!("{}: {}", f.display(), e)))?;

        if let Some(v) = raw.version {
            if v > MAX_SUPPORTED_VERSION {
                return Err(ConfigError::Validate(format!(
                    "{}: version {} not supported (max {})",
                    f.display(),
                    v,
                    MAX_SUPPORTED_VERSION
                )));
            }
            version = version.max(v);
        }
        if let Some(s) = raw.sniff {
            // 逐 key 覆盖：timeout/bytes/default 各独立，未写的 key 沿用先前文件
            if s.timeout.is_some() { sniff.timeout = s.timeout; }
            if s.bytes.is_some() { sniff.bytes = s.bytes; }
            if s.default.is_some() { sniff.default = s.default; }
        }
        if let Some(l) = raw.listen {
            if l.addr.is_some() { listen.addr = l.addr; }
            if l.port.is_some() { listen.port = l.port; }
        }
        if let Some(b) = raw.backends {
            for (k, v) in b {
                backends.insert(k, v);
            }
        }
        if let Some(ps) = raw.protocols {
            protocols.extend(ps);
        }
        if let Some(ts) = raw.tests {
            tests.extend(ts);
        }
        tracing::debug!("loaded {}", f.display());
    }

    if sniff.timeout.is_none() && sniff.bytes.is_none() && sniff.default.is_none() {
        return Err(ConfigError::Validate("missing sniff section".into()));
    }
    let port = listen
        .port
        .ok_or_else(|| ConfigError::Validate("missing listen section (listen.port)".into()))?;
    let sniff = Sniff {
        timeout: sniff.timeout.unwrap_or_else(default_timeout),
        bytes: sniff.bytes.unwrap_or_else(default_bytes),
        default: sniff
            .default
            .ok_or_else(|| ConfigError::Validate("sniff.default is required".into()))?,
    };
    let listen = Listen {
        addr: listen.addr.unwrap_or_else(default_addr),
        port,
    };

    Ok(MergedConfig {
        sniff,
        listen,
        backends,
        protocols,
        tests,
        version,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load_strs(files: &[(&str, &str)]) -> Result<MergedConfig, ConfigError> {
        static SEQ: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("hop-test-{}-{seq}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for (name, text) in files {
            std::fs::write(dir.join(name), text).unwrap();
        }
        let r = load(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        r
    }

    const BASE: &str = "listen:\n  port: 8443\nsniff:\n  timeout: 1.0\n  bytes: 256\n  default: http\nbackends:\n  http: { host: 127.0.0.1, port: 80 }\n";

    #[test]
    fn sniff_and_listen_merge_key_by_key() {
        // 回归：后一文件只写 timeout 时，bytes 曾被重置回默认 128
        let cfg = load_strs(&[
            ("a.yaml", BASE),
            ("b.yaml", "sniff:\n  timeout: 2.0\nlisten:\n  addr: 127.0.0.1\n"),
        ])
        .unwrap();
        assert_eq!(cfg.sniff.timeout, 2.0);
        assert_eq!(cfg.sniff.bytes, 256);
        assert_eq!(cfg.sniff.default, "http");
        assert_eq!(cfg.listen.addr, "127.0.0.1");
        assert_eq!(cfg.listen.port, 8443);
    }

    #[test]
    fn match_node_rejects_bad_key_combinations() {
        let parse = |yaml: &str| serde_yaml::from_str::<MatchNode>(yaml).map(|_| ());
        // group 节点里混入原子键（旧实现静默丢弃）
        assert!(parse("not: { min_length: 5 }\nascii: GET").is_err());
        assert!(parse("ascii: GET\nmin_length: 5").is_err());
        assert!(parse("min_length: 5\noffset: 2").is_err());
        assert!(parse("ascii_at: { offset: 0, value: GET }").is_err());
        assert!(parse("ascii_at: { offset: 0, ascii: GET }").is_ok());
        assert!(parse("ascii: GET\noffset: 2").is_ok());
    }

    #[test]
    fn unknown_keys_are_rejected() {
        // 拼错的 assumes_unique / offset / sniff 键都不能被静默吞掉
        assert!(load_strs(&[( "a.yaml", &BASE.replace("sniff:\n", "sniff:\n  byte: 16\n"))]).is_err());
        let typo = format!("{BASE}protocols:\n  - name: http\n    assumes_uniq: true\n    match:\n      ascii: GET\n");
        assert!(load_strs(&[("a.yaml", &typo)]).is_err());
        let typo = format!("{BASE}protocols:\n  - name: http\n    match:\n      ascii: GET\n      ofset: 2\n");
        assert!(load_strs(&[("a.yaml", &typo)]).is_err());
    }

    #[test]
    fn sniff_listen_reject_unknown_keys() {
        assert!(serde_yaml::from_str::<RawSniff>("timeout: 1.0\nbyte: 16").is_err());
        assert!(serde_yaml::from_str::<RawSniff>("timeout: 1.0").is_ok());
    }
}
