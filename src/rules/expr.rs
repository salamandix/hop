//! expr 受限字节表达式（DSL v2 §4.3 最小集）。
//!
//! 词法：b[off,len] / 十进制 / 0x十六进制 / 运算符 / and / or / not / 括号
//! 求值对象：&[u8] buf；求值值为 i128（b[off,len] 按大端无符号解释，8 字节满量程可表示）
//! 语义：越界 / 除零 / 算术溢出 → false；token 上限 1024，指令数上限 4096。
//! and/or 不短路：任意一次越界 Load 都使整条 expr 返回 false（与 §4.3 越界规则一致）。
//! 编译为指令序列，运行期零解析。

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ExprError {
    #[error("expr: {0}")]
    Parse(String),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Op {
    Add, Sub, Mul, Div, Mod,
    BitAnd, BitOr, BitXor, Shl, Shr,
    Eq, Ne, Lt, Le, Gt, Ge,
    And, Or, Not,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
enum Instr {
    Cst(i128),
    Load { off: usize, len: usize },
    Bin(Op),
    Un(Op),
    JmpIf { target: usize },
    Hlt,
}

#[derive(Debug)]
pub struct Program {
    instrs: Vec<Instr>,
}

impl Program {
    /// 所有 `b[off,len]` 读取的最远末端（off+len）；无读取或读取在未执行分支时仍计入。
    pub fn max_load_end(&self) -> Option<usize> {
        self.instrs.iter().filter_map(|i| match i {
            Instr::Load { off, len } => Some(off + len),
            _ => None,
        }).max()
    }

    /// 对 buf 求值；越界/除零/算术溢出 → false。
    pub fn eval(&self, buf: &[u8]) -> bool {
        let mut stack: Vec<i128> = Vec::with_capacity(16);
        let mut pc = 0;
        let n = self.instrs.len();
        // 防御：指令数上限
        if n > 4096 { return false; }
        while pc < n {
            match &self.instrs[pc] {
                Instr::Cst(v) => { stack.push(*v); pc += 1; }
                Instr::Load { off, len } => {
                    if *off + *len > buf.len() { return false; }
                    let mut v: i128 = 0;
                    for i in 0..*len {
                        v = (v << 8) | (buf[*off + i] as i128);
                    }
                    stack.push(v);
                    pc += 1;
                }
                Instr::Bin(op) => {
                    if stack.len() < 2 { return false; }
                    let b = stack.pop().unwrap();
                    let a = stack.pop().unwrap();
                    // 溢出（含除零、i128::MIN / -1）统一按 false 处理，不 panic 不回绕
                    let r = match op {
                        Op::Add => a.checked_add(b),
                        Op::Sub => a.checked_sub(b),
                        Op::Mul => a.checked_mul(b),
                        Op::Div => a.checked_div(b),
                        Op::Mod => a.checked_rem(b),
                        Op::BitAnd => Some(a & b),
                        Op::BitOr => Some(a | b),
                        Op::BitXor => Some(a ^ b),
                        // 移位用乘 2^b 等价实现，保证值溢出也能被 checked 捕获
                        Op::Shl => {
                            if !(0..=126).contains(&b) { return false; }
                            a.checked_mul(1i128 << b)
                        }
                        Op::Shr => {
                            if !(0..=127).contains(&b) { return false; }
                            Some(a >> b)
                        }
                        Op::Eq => Some((a == b) as i128),
                        Op::Ne => Some((a != b) as i128),
                        Op::Lt => Some((a < b) as i128),
                        Op::Le => Some((a <= b) as i128),
                        Op::Gt => Some((a > b) as i128),
                        Op::Ge => Some((a >= b) as i128),
                        Op::And => Some((a != 0 && b != 0) as i128),
                        Op::Or => Some((a != 0 || b != 0) as i128),
                        Op::Not => unreachable!(),
                    };
                    match r {
                        Some(v) => { stack.push(v); pc += 1; }
                        None => return false,
                    }
                }
                Instr::Un(op) => {
                    if stack.is_empty() { return false; }
                    let a = stack.pop().unwrap();
                    let r = match op {
                        Op::Not => (a == 0) as i128,
                        _ => unreachable!(),
                    };
                    stack.push(r);
                    pc += 1;
                }
                Instr::JmpIf { target } => {
                    if let Some(&v) = stack.last() {
                        if v != 0 { pc = *target; continue; }
                    }
                    pc += 1;
                }
                Instr::Hlt => break,
            }
        }
        stack.last().map(|v| *v != 0).unwrap_or(false)
    }
}

pub fn compile(src: &str) -> Result<Program, ExprError> {
    let tokens = lex(src)?;
    if tokens.len() > 1024 {
        return Err(ExprError::Parse("too many tokens".into()));
    }
    let mut p = Parser { tokens, pos: 0 };
    let mut instrs = p.parse_expr()?;
    if p.pos != p.tokens.len() {
        return Err(ExprError::Parse(format!(
            "trailing tokens at pos {}", p.pos
        )));
    }
    // 追加 Hlt
    instrs.push(Instr::Hlt);
    Ok(Program { instrs })
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Load(usize, usize),
    Int(i128),
    Op(Op),
    LParen,
    RParen,
}

fn lex(src: &str) -> Result<Vec<Tok>, ExprError> {
    let mut out = Vec::new();
    let b: Vec<char> = src.chars().collect();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c.is_whitespace() { i += 1; continue; }
        // b[off,len]
        if c == 'b' && i + 1 < b.len() && b[i+1] == '[' {
            let close = b[i..].iter().position(|&x| x == ']').ok_or_else(|| {
                ExprError::Parse(format!("unterminated b[ at {i}"))
            })?;
            let inner: String = b[i+2..i+close].iter().collect();
            let mut parts = inner.split(',');
            let off_s = parts.next().ok_or_else(|| ExprError::Parse("b[ missing off".into()))?;
            let len_s = parts.next().ok_or_else(|| ExprError::Parse("b[ missing len".into()))?;
            if parts.next().is_some() {
                return Err(ExprError::Parse("b[ too many args".into()));
            }
            let off: usize = off_s.trim().parse().map_err(|e| ExprError::Parse(format!("b[ off: {e}")))?;
            let len: usize = len_s.trim().parse().map_err(|e| ExprError::Parse(format!("b[ len: {e}")))?;
            if !(1..=8).contains(&len) {
                return Err(ExprError::Parse(format!("b[ len {len} out of range 1..8")));
            }
            out.push(Tok::Load(off, len));
            i += close + 1;
            continue;
        }
        // 数字
        if c.is_ascii_digit() {
            let start = i;
            if c == '0' && i + 1 < b.len() && (b[i+1] == 'x' || b[i+1] == 'X') {
                i += 2;
                let hstart = i;
                while i < b.len() && b[i].is_ascii_hexdigit() { i += 1; }
                let h: String = b[hstart..i].iter().collect();
                let v = i128::from_str_radix(&h, 16).map_err(|e| ExprError::Parse(format!("hex: {e}")))?;
                out.push(Tok::Int(v));
            } else {
                while i < b.len() && b[i].is_ascii_digit() { i += 1; }
                let s: String = b[start..i].iter().collect();
                let v: i128 = s.parse().map_err(|e| ExprError::Parse(format!("int: {e}")))?;
                out.push(Tok::Int(v));
            }
            continue;
        }
        // 单词运算符 and / or / not（§4.3；其余标识符一律拒绝）
        if c.is_ascii_alphabetic() {
            let start = i;
            while i < b.len() && b[i].is_ascii_alphabetic() { i += 1; }
            let word: String = b[start..i].iter().collect();
            let op = match word.as_str() {
                "and" => Op::And,
                "or" => Op::Or,
                "not" => Op::Not,
                _ => return Err(ExprError::Parse(format!(
                    "unknown identifier '{word}' (only and/or/not allowed)"
                ))),
            };
            out.push(Tok::Op(op));
            continue;
        }
        // 两字符运算符
        if i + 1 < b.len() {
            let two: String = b[i..i+2].iter().collect();
            if let Some(op) = two_to_op(&two) {
                out.push(Tok::Op(op));
                i += 2;
                continue;
            }
        }
        // 单字符运算符
        let tok = match c {
            '+' => Tok::Op(Op::Add), '-' => Tok::Op(Op::Sub),
            '*' => Tok::Op(Op::Mul), '/' => Tok::Op(Op::Div),
            '%' => Tok::Op(Op::Mod), '&' => Tok::Op(Op::BitAnd),
            '|' => Tok::Op(Op::BitOr), '^' => Tok::Op(Op::BitXor),
            '<' => Tok::Op(Op::Lt), '>' => Tok::Op(Op::Gt),
            '(' => Tok::LParen, ')' => Tok::RParen,
            _ => return Err(ExprError::Parse(format!("unexpected char '{c}' at {i}"))),
        };
        out.push(tok);
        i += 1;
        continue;
    }
    Ok(out)
}

fn two_to_op(s: &str) -> Option<Op> {
    Some(match s {
        "==" => Op::Eq,
        "!=" => Op::Ne,
        "<=" => Op::Le,
        ">=" => Op::Ge,
        "<<" => Op::Shl,
        ">>" => Op::Shr,
        _ => return None,
    })
}

struct Parser {
    tokens: Vec<Tok>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> { self.tokens.get(self.pos) }
    fn next(&mut self) -> Option<Tok> {
        let t = self.tokens.get(self.pos).cloned();
        if t.is_some() { self.pos += 1; }
        t
    }

    /// expr := or_expr
    fn parse_expr(&mut self) -> Result<Vec<Instr>, ExprError> {
        self.parse_or()
    }

    fn parse_or(&mut self) -> Result<Vec<Instr>, ExprError> {
        let mut l = self.parse_and()?;
        while let Some(Tok::Op(Op::Or)) = self.peek().cloned() {
            self.next();
            let r = self.parse_and()?;
            l = join(l, r, Op::Or);
        }
        Ok(l)
    }

    fn parse_and(&mut self) -> Result<Vec<Instr>, ExprError> {
        let mut l = self.parse_cmp()?;
        while let Some(Tok::Op(Op::And)) = self.peek().cloned() {
            self.next();
            let r = self.parse_cmp()?;
            l = join(l, r, Op::And);
        }
        Ok(l)
    }

    fn parse_cmp(&mut self) -> Result<Vec<Instr>, ExprError> {
        let l = self.parse_bitor()?;
        let Some(Tok::Op(op)) = self.peek().cloned() else { return Ok(l); };
        if !matches!(op, Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge) {
            return Ok(l);
        }
        self.next();
        let r = self.parse_bitor()?;
        // 比较不可链式结合：`a < b < c` 会被解析成 `(a < b) < c`（bool 参与比较），静默出错
        if let Some(Tok::Op(next)) = self.peek() {
            if matches!(next, Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge) {
                return Err(ExprError::Parse(format!(
                    "comparison chain not allowed (use `and`): {op:?} followed by {next:?}"
                )));
            }
        }
        Ok(join(l, r, op))
    }

    fn parse_bitor(&mut self) -> Result<Vec<Instr>, ExprError> {
        let mut l = self.parse_bitxor()?;
        while let Some(Tok::Op(Op::BitOr)) = self.peek().cloned() {
            self.next();
            let r = self.parse_bitxor()?;
            l = join(l, r, Op::BitOr);
        }
        Ok(l)
    }

    fn parse_bitxor(&mut self) -> Result<Vec<Instr>, ExprError> {
        let mut l = self.parse_bitand()?;
        while let Some(Tok::Op(Op::BitXor)) = self.peek().cloned() {
            self.next();
            let r = self.parse_bitand()?;
            l = join(l, r, Op::BitXor);
        }
        Ok(l)
    }

    fn parse_bitand(&mut self) -> Result<Vec<Instr>, ExprError> {
        let mut l = self.parse_shift()?;
        while let Some(Tok::Op(Op::BitAnd)) = self.peek().cloned() {
            self.next();
            let r = self.parse_shift()?;
            l = join(l, r, Op::BitAnd);
        }
        Ok(l)
    }

    fn parse_shift(&mut self) -> Result<Vec<Instr>, ExprError> {
        let mut l = self.parse_add()?;
        while let Some(t) = self.peek().cloned() {
            if let Tok::Op(op) = t {
                if matches!(op, Op::Shl | Op::Shr) {
                    self.next();
                    let r = self.parse_add()?;
                    l = join(l, r, op);
                    continue;
                }
            }
            break;
        }
        Ok(l)
    }

    fn parse_add(&mut self) -> Result<Vec<Instr>, ExprError> {
        let mut l = self.parse_mul()?;
        while let Some(t) = self.peek().cloned() {
            if let Tok::Op(op) = t {
                if matches!(op, Op::Add | Op::Sub) {
                    self.next();
                    let r = self.parse_mul()?;
                    l = join(l, r, op);
                    continue;
                }
            }
            break;
        }
        Ok(l)
    }

    fn parse_mul(&mut self) -> Result<Vec<Instr>, ExprError> {
        let mut l = self.parse_unary()?;
        while let Some(t) = self.peek().cloned() {
            if let Tok::Op(op) = t {
                if matches!(op, Op::Mul | Op::Div | Op::Mod) {
                    self.next();
                    let r = self.parse_unary()?;
                    l = join(l, r, op);
                    continue;
                }
            }
            break;
        }
        Ok(l)
    }

    fn parse_unary(&mut self) -> Result<Vec<Instr>, ExprError> {
        if let Some(Tok::Op(Op::Not)) = self.peek().cloned() {
            self.next();
            let e = self.parse_unary()?;
            let mut v = e;
            v.push(Instr::Un(Op::Not));
            return Ok(v);
        }
        self.parse_primary()
    }

    fn parse_primary(&mut self) -> Result<Vec<Instr>, ExprError> {
        match self.next() {
            Some(Tok::Int(v)) => Ok(vec![Instr::Cst(v)]),
            Some(Tok::Load(off, len)) => Ok(vec![Instr::Load { off, len }]),
            Some(Tok::LParen) => {
                let e = self.parse_expr()?;
                match self.next() {
                    Some(Tok::RParen) => Ok(e),
                    _ => Err(ExprError::Parse("missing )".into())),
                }
            }
            _ => Err(ExprError::Parse(format!(
                "unexpected token at pos {}", self.pos
            ))),
        }
    }
}

fn join(mut l: Vec<Instr>, mut r: Vec<Instr>, op: Op) -> Vec<Instr> {
    // and/or 不短路：任意子表达式的越界/溢出都会让整条 expr 返回 false（§4.3 求值语义）
    l.append(&mut r);
    l.push(Instr::Bin(op));
    l
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eval(src: &str, buf: &[u8]) -> bool {
        compile(src).expect("compile").eval(buf)
    }

    #[test]
    fn arithmetic_and_precedence() {
        assert!(eval("1 + 2 * 3 == 7", b""));
        assert!(!eval("1 + 2 * 3 == 8", b""));
        assert!(eval("(1 + 2) * 3 == 9", b""));
    }

    #[test]
    fn comparisons_all_ops() {
        // 文法 §4.3：六个比较运算符全部可用（旧词法器缺 < 与 >）
        assert!(eval("5 < 6 and 6 <= 6 and 7 > 5 and 6 >= 6 and 5 != 6 and 5 == 5", b""));
        assert!(!eval("5 > 6 or 6 < 5", b""));
    }

    #[test]
    fn logical_and_or_not() {
        assert!(eval("not 0", b""));
        assert!(!eval("not 1", b""));
        // or 比 and 松：2 or (3 and 0) == 真
        assert!(eval("2 or 3 and 0", b""));
        assert!(!eval("0 or 0 and 1", b""));
    }

    #[test]
    fn bitwise_binds_tighter_than_comparison() {
        // 文法 §4.3：位逻辑比比较紧 → 解析为 (b[0,1] & 3) == 3
        assert!(eval("b[0,1] & 3 == 3", &[0b0000_0011]));
        assert!(!eval("b[0,1] & 3 == 3", &[0b0000_0010]));
    }

    #[test]
    fn loads_big_endian_unsigned_full_8_bytes() {
        assert!(eval("b[0,4] == 0x01020304", &[1, 2, 3, 4]));
        // 0xFF00000000000000 超出 i64：必须按无符号精确表示（回归：旧实现回绕为负）
        assert!(eval("b[0,8] == 0xff00000000000000", &[0xff, 0, 0, 0, 0, 0, 0, 0]));
        assert!(eval("b[0,8] > 0x7fffffffffffffff", &[0xff, 0, 0, 0, 0, 0, 0, 0]));
    }

    #[test]
    fn out_of_range_load_is_false_even_behind_or() {
        // and/or 不短路：任意越界 Load → 整条 false（左操作数为真也救不回来）
        assert!(!eval("1 == 1 or b[99,4] == 0", &[0, 1, 2]));
        assert!(!eval("b[99,4] == 0", &[0, 1, 2]));
        assert!(eval("b[0,1] == 0 and 1 == 1", &[0]));
    }

    #[test]
    fn div_mod_zero_are_false() {
        assert!(!eval("1 / 0 == 1", b""));
        assert!(!eval("1 % 0 == 1", b""));
        assert!(eval("7 / 2 == 3 and 7 % 2 == 1", b""));
    }

    #[test]
    fn arithmetic_overflow_is_false_not_panic() {
        // i64 量级乘法溢出：不 panic（debug 构建带 overflow-checks 会抓），溢出 → false
        assert!(!eval("b[0,4] * b[4,4] == 0", &[0xff; 8]));
        // i128 有余量：超出 i64 的运算仍然精确
        assert!(eval("0x7fffffffffffffff + 1 == 0x8000000000000000", b""));
        // 乘 2^b 等价实现移位；2^127 不可表示 → false
        assert!(eval("1 << 100 > 0", b""));
        assert!(eval("1 << 126 > 0", b""));
        assert!(!eval("1 << 127 == 0", b""));
        // 算术右移（无负数字面量，用 0-4 表达 -4）
        assert!(eval("(0 - 16) >> 2 == 0 - 4", b""));
    }

    #[test]
    fn shift_amount_guard() {
        assert!(!eval("1 << 200 == 1", b""));
        assert!(!eval("1 >> (0 - 1) == 1", b""));
    }

    #[test]
    fn mongodb_style_cross_field() {
        assert!(eval("b[0,4] == 16 + b[8,4]", &[0, 0, 0, 32, 0, 0, 0, 1, 0, 0, 0, 16]));
        assert!(!eval("b[0,4] == 16 + b[8,4]", &[0, 0, 0, 32, 0, 0, 0, 1, 0, 0, 0, 8]));
    }

    #[test]
    fn parse_errors() {
        assert!(compile("").is_err());            // 空表达式
        assert!(compile("b[0,1] == ").is_err());  // 缺右操作数
        assert!(compile("foo").is_err());         // 非法标识符（仅允许 and/or/not）
        assert!(compile("b == 1").is_err());      // b 必须以 b[off,len] 形式出现
        assert!(compile("b[0,1] = 1").is_err());  // 非法字符 =
        assert!(compile("b[0,9] == 1").is_err()); // len 超出 1..8
        assert!(compile("1 == 1 2").is_err());    // 尾随 token
    }

    #[test]
    fn comparison_chain_rejected() {
        // 回归：旧实现把 a<b<c 解析成 (a<b)<c
        assert!(compile("1 < 2 < 3").is_err());
        assert!(compile("b[0,1] == 1 == 1").is_err());
        assert!(compile("1 <= b[0,1] <= 9").is_err());
        assert!(compile("1 < 2 and 2 < 3").is_ok());
        assert!(compile("(1 < 2) == 1").is_ok());
    }

    #[test]
    fn max_load_end_reports_farthest_read() {
        assert_eq!(compile("b[0,4] == 16 + b[8,4]").unwrap().max_load_end(), Some(12));
        assert_eq!(compile("1 == 1").unwrap().max_load_end(), None);
    }

    #[test]
    fn hex_and_decimal_constants() {
        assert!(eval("0x10 == 16", b""));
        assert!(eval("0X10 == 16", b""));
    }
}
