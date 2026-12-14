//! Expressions numériques de BulletML : nombres, paramètres `$1`, `$2`…,
//! `$rand` (aléatoire dans [0, 1)), `$rank` (difficulté dans [0, 1]),
//! opérateurs `+ - * / %`, parenthèses et moins unaire.

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Num(f32),
    /// Paramètre `$n`, stocké à l'index `n - 1`.
    Param(usize),
    Rand,
    Rank,
    Neg(Box<Expr>),
    Bin(Op, Box<Expr>, Box<Expr>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
}

/// Ce dont une expression a besoin pour être évaluée.
pub struct Env<'a> {
    pub params: &'a [f32],
    pub rank: f32,
    pub rand: &'a mut dyn FnMut() -> f32,
}

impl Expr {
    pub fn eval(&self, env: &mut Env<'_>) -> f32 {
        match self {
            Expr::Num(v) => *v,
            // Un paramètre absent vaut 0, comme dans l'implémentation de référence.
            Expr::Param(i) => env.params.get(*i).copied().unwrap_or(0.0),
            Expr::Rand => (env.rand)(),
            Expr::Rank => env.rank,
            Expr::Neg(e) => -e.eval(env),
            Expr::Bin(op, a, b) => {
                let (a, b) = (a.eval(env), b.eval(env));
                match op {
                    Op::Add => a + b,
                    Op::Sub => a - b,
                    Op::Mul => a * b,
                    Op::Div if b == 0.0 => 0.0,
                    Op::Div => a / b,
                    Op::Rem if b == 0.0 => 0.0,
                    Op::Rem => a % b,
                }
            }
        }
    }

    pub fn parse(text: &str) -> Result<Expr, String> {
        let tokens = tokenize(text)?;
        let mut parser = Parser {
            tokens: &tokens,
            pos: 0,
        };
        let expr = parser.sum()?;
        if parser.pos != tokens.len() {
            return Err(format!("expression mal formée : « {text} »"));
        }
        Ok(expr)
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Num(f32),
    Param(usize),
    Rand,
    Rank,
    Op(char),
    Open,
    Close,
}

fn tokenize(text: &str) -> Result<Vec<Token>, String> {
    let chars: Vec<char> = text.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            c if c.is_whitespace() => i += 1,
            '0'..='9' | '.' => {
                let start = i;
                while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                    i += 1;
                }
                let s: String = chars[start..i].iter().collect();
                let v = s
                    .parse()
                    .map_err(|_| format!("nombre invalide : « {s} »"))?;
                tokens.push(Token::Num(v));
            }
            '$' => {
                let start = i + 1;
                i += 1;
                while i < chars.len() && chars[i].is_ascii_alphanumeric() {
                    i += 1;
                }
                let name: String = chars[start..i].iter().collect();
                tokens.push(match name.as_str() {
                    "rand" => Token::Rand,
                    "rank" => Token::Rank,
                    n => match n.parse::<usize>() {
                        Ok(k) if k >= 1 => Token::Param(k - 1),
                        _ => return Err(format!("variable inconnue : « ${n} »")),
                    },
                });
            }
            '+' | '-' | '*' | '/' | '%' => {
                tokens.push(Token::Op(c));
                i += 1;
            }
            '(' => {
                tokens.push(Token::Open);
                i += 1;
            }
            ')' => {
                tokens.push(Token::Close);
                i += 1;
            }
            other => return Err(format!("caractère inattendu « {other} » dans « {text} »")),
        }
    }
    Ok(tokens)
}

/// Descente récursive : somme → produit → unaire → primaire.
struct Parser<'a> {
    tokens: &'a [Token],
    pos: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn sum(&mut self) -> Result<Expr, String> {
        let mut left = self.product()?;
        while let Some(Token::Op(c @ ('+' | '-'))) = self.peek().cloned() {
            self.pos += 1;
            let right = self.product()?;
            let op = if c == '+' { Op::Add } else { Op::Sub };
            left = Expr::Bin(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn product(&mut self) -> Result<Expr, String> {
        let mut left = self.unary()?;
        while let Some(Token::Op(c @ ('*' | '/' | '%'))) = self.peek().cloned() {
            self.pos += 1;
            let right = self.unary()?;
            let op = match c {
                '*' => Op::Mul,
                '/' => Op::Div,
                _ => Op::Rem,
            };
            left = Expr::Bin(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn unary(&mut self) -> Result<Expr, String> {
        if let Some(Token::Op('-')) = self.peek() {
            self.pos += 1;
            return Ok(Expr::Neg(Box::new(self.unary()?)));
        }
        if let Some(Token::Op('+')) = self.peek() {
            self.pos += 1;
            return self.unary();
        }
        self.primary()
    }

    fn primary(&mut self) -> Result<Expr, String> {
        let token = self.peek().cloned().ok_or("expression incomplète")?;
        self.pos += 1;
        match token {
            Token::Num(v) => Ok(Expr::Num(v)),
            Token::Param(i) => Ok(Expr::Param(i)),
            Token::Rand => Ok(Expr::Rand),
            Token::Rank => Ok(Expr::Rank),
            Token::Open => {
                let e = self.sum()?;
                match self.peek() {
                    Some(Token::Close) => {
                        self.pos += 1;
                        Ok(e)
                    }
                    _ => Err("parenthèse non fermée".into()),
                }
            }
            Token::Op(c) => Err(format!("opérateur « {c} » mal placé")),
            Token::Close => Err("parenthèse fermante en trop".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eval(text: &str, params: &[f32], rank: f32) -> f32 {
        let mut rand = || 0.5;
        let mut env = Env {
            params,
            rank,
            rand: &mut rand,
        };
        Expr::parse(text).unwrap().eval(&mut env)
    }

    #[test]
    fn precedence_and_parentheses() {
        assert_eq!(eval("1+2*3", &[], 0.0), 7.0);
        assert_eq!(eval("(1+2)*3", &[], 0.0), 9.0);
        assert_eq!(eval("10-4-3", &[], 0.0), 3.0);
        assert_eq!(eval("7%4", &[], 0.0), 3.0);
        assert_eq!(eval("-2*-3", &[], 0.0), 6.0);
    }

    #[test]
    fn variables() {
        assert_eq!(eval("$1+$2", &[3.0, 4.0], 0.0), 7.0);
        assert_eq!(eval("$3", &[1.0], 0.0), 0.0, "paramètre absent : 0");
        assert_eq!(eval("10+$rank*20", &[], 0.5), 20.0);
        assert_eq!(eval("360*$rand", &[], 0.0), 180.0);
    }

    #[test]
    fn division_by_zero_is_harmless() {
        assert_eq!(eval("5/0", &[], 0.0), 0.0);
        assert_eq!(eval("5%0", &[], 0.0), 0.0);
    }

    #[test]
    fn malformed_expressions_are_rejected() {
        for bad in ["", "1+", "(1", "1)", "$x", "2 # 3", "$0"] {
            assert!(Expr::parse(bad).is_err(), "« {bad} » devrait être refusé");
        }
    }
}
