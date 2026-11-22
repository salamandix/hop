//! 纯函数分类：buf + Ruleset -> 命中规则索引。可单测。
//!
//! 调用方（mux）按索引查表取协议名，避免返回引用所有权的复杂度。

use crate::rules::Ruleset;

/// 在 client 方向规则中找第一个命中（按 priority 降序）；返回索引。
pub fn match_client(buf: &[u8], rs: &Ruleset) -> Option<usize> {
    rs.client.iter().position(|r| r.pred.eval(buf))
}

/// 在 server-greeting 方向规则中找第一个命中；返回索引。
pub fn match_greeting(buf: &[u8], rs: &Ruleset) -> Option<usize> {
    rs.server_greeting.iter().position(|r| r.pred.eval(buf))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Direction, Replay};
    use crate::rules::{CompiledRule, Predicate};

    fn rs_with(preds: Vec<(&str, Predicate, i64)>) -> Ruleset {
        let client = preds
            .into_iter()
            .map(|(name, pred, priority)| CompiledRule {
                name: name.into(),
                direction: Direction::Client,
                probe: None,
                replay: Some(Replay::ClientFirst),
                priority,
                assumes_unique: false,
                pred,
            })
            .collect();
        Ruleset { client, server_greeting: Vec::new() }
    }

    #[test]
    fn prefix_match() {
        let rs = rs_with(vec![
            ("http", Predicate::Prefix(b"GET ".to_vec()), 50),
        ]);
        assert_eq!(match_client(b"GET / HTTP/1.1", &rs), Some(0));
        assert_eq!(match_client(b"POST /", &rs), None);
    }

    #[test]
    fn priority_order() {
        // rs_with 不排序；手动构造已按 priority 降序的 Ruleset
        let rs = Ruleset {
            client: vec![
                CompiledRule {
                    name: "high".into(),
                    direction: Direction::Client,
                    probe: None,
                    replay: Some(Replay::ClientFirst),
                    priority: 100,
                    assumes_unique: false,
                    pred: Predicate::Prefix(b"XY".to_vec()),
                },
                CompiledRule {
                    name: "low".into(),
                    direction: Direction::Client,
                    probe: None,
                    replay: Some(Replay::ClientFirst),
                    priority: 1,
                    assumes_unique: false,
                    pred: Predicate::Prefix(b"X".to_vec()),
                },
            ],
            server_greeting: Vec::new(),
        };
        // "XYZ" 同时命中 high 和 low；按 priority 降序 high 先
        let idx = match_client(b"XYZ", &rs).unwrap();
        assert_eq!(rs.client[idx].name, "high");
    }
}
