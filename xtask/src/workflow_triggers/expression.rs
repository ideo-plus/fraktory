//! The `if:` expressions, read as `scripts/test-workflow-triggers.mjs` read them.
//!
//! The tokens are strings in single quotes (`''` is a quote), the operators `&&`, `||`, `==`, `!=`, `!`, `(`, `)`, and
//! `.`, and names. `!` applies to a whole comparison (`!a == b` is `!(a == b)`), the right side of `==` is a primary,
//! a property chain takes any token after `.` as the key, and both sides of `&&` and `||` are always read. The reader
//! does not know numbers or the functions of GitHub.

use fraktory_tool_decision::workflow::trigger::{Node, Value};

use super::payload::{Js, Numbering, Read};

/// An `if:` expression.
#[derive(Debug, Clone)]
pub(crate) enum Expr {
  Text(String),
  Literal(Option<bool>),
  Path { root: String, keys: Vec<String> },
  Not(Box<Expr>),
  And(Box<Expr>, Box<Expr>),
  Or(Box<Expr>, Box<Expr>),
  Equal(Box<Expr>, Box<Expr>),
  NotEqual(Box<Expr>, Box<Expr>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Kind {
  Text,
  Operator,
  Name,
}

#[derive(Debug, Clone)]
struct Token {
  kind: Kind,
  text: String,
}

/// Drops `${{` and `}}` around the expression, as `unwrap` of the mjs did.
pub(crate) fn unwrap(expression: &str) -> &str {
  let text = expression.trim();
  match text.strip_prefix("${{").and_then(|rest| rest.strip_suffix("}}")) {
    | Some(inner) => inner.trim(),
    | None => text,
  }
}

fn tokenize(source: &str) -> Result<Vec<Token>, String> {
  let text: Vec<char> = unwrap(source).chars().collect();
  let mut tokens = Vec::new();
  let mut at = 0;
  while at < text.len() {
    let start = at;
    while at < text.len() && text[at].is_whitespace() {
      at += 1;
    }
    let token = if at < text.len() { token_at(&text, at) } else { None };
    let Some((kind, end)) = token else {
      let rest: String = text[start..text.len().min(start + 20)].iter().collect();
      return Err(format!("式を読めない: {rest:?}"));
    };
    tokens.push(Token { kind, text: text[at..end].iter().collect() });
    at = end;
  }
  Ok(tokens)
}

/// The token that starts at `at`, and its end.
fn token_at(text: &[char], at: usize) -> Option<(Kind, usize)> {
  if text[at] == '\'' {
    return quoted_end(text, at).map(|end| (Kind::Text, end));
  }
  let next = text.get(at + 1).copied();
  match (text[at], next) {
    | ('&', Some('&')) | ('|', Some('|')) | ('=', Some('=')) | ('!', Some('=')) => {
      return Some((Kind::Operator, at + 2))
    },
    | ('!' | '(' | ')' | '.', _) => return Some((Kind::Operator, at + 1)),
    | _ => {},
  }
  if text[at].is_ascii_alphabetic() || text[at] == '_' {
    let mut end = at + 1;
    while end < text.len() && (text[end].is_ascii_alphanumeric() || text[end] == '_' || text[end] == '-') {
      end += 1;
    }
    return Some((Kind::Name, end));
  }
  None
}

/// The end of the string `'(?:[^']|'')*'` that starts at `at`. The pattern takes `''` as a quote first and closes at
/// the first lone quote; without one, it backs off to close at the first quote of the last `''`.
fn quoted_end(text: &[char], at: usize) -> Option<usize> {
  let mut index = at + 1;
  let mut last_pair = None;
  while index < text.len() {
    if text[index] != '\'' {
      index += 1;
    } else if text.get(index + 1) == Some(&'\'') {
      last_pair = Some(index);
      index += 2;
    } else {
      return Some(index + 1);
    }
  }
  last_pair.map(|quote| quote + 1)
}

struct Parser {
  tokens: Vec<Token>,
  pos: usize,
}

impl Parser {
  fn peek(&self) -> Option<&str> {
    self.tokens.get(self.pos).map(|token| token.text.as_str())
  }

  fn take(&mut self) -> Result<Token, String> {
    let token = self.tokens.get(self.pos).cloned().ok_or_else(|| "式が途中で終わっている".to_owned())?;
    self.pos += 1;
    Ok(token)
  }

  fn primary(&mut self) -> Result<Expr, String> {
    let token = self.take()?;
    if token.text == "(" {
      let inner = self.disjunction()?;
      let close = self.tokens.get(self.pos).map(|token| token.text.clone());
      if close.as_deref() != Some(")") {
        return Err(format!(") のはずが {}", close.unwrap_or_else(|| "undefined".to_owned())));
      }
      self.pos += 1;
      return Ok(inner);
    }
    if token.kind == Kind::Text {
      return Ok(Expr::Text(token.text[1..token.text.len() - 1].replace("''", "'")));
    }
    match token.text.as_str() {
      | "true" => return Ok(Expr::Literal(Some(true))),
      | "false" => return Ok(Expr::Literal(Some(false))),
      | "null" => return Ok(Expr::Literal(None)),
      | _ => {},
    }
    let mut keys = Vec::new();
    while self.peek() == Some(".") {
      self.pos += 1;
      keys.push(self.take()?.text);
    }
    Ok(Expr::Path { root: token.text, keys })
  }

  fn unary(&mut self) -> Result<Expr, String> {
    if self.peek() == Some("!") {
      self.pos += 1;
      return Ok(Expr::Not(Box::new(self.unary()?)));
    }
    let left = self.primary()?;
    match self.peek() {
      | Some("==") => {
        self.pos += 1;
        Ok(Expr::Equal(Box::new(left), Box::new(self.primary()?)))
      },
      | Some("!=") => {
        self.pos += 1;
        Ok(Expr::NotEqual(Box::new(left), Box::new(self.primary()?)))
      },
      | _ => Ok(left),
    }
  }

  fn conjunction(&mut self) -> Result<Expr, String> {
    let mut result = self.unary()?;
    while self.peek() == Some("&&") {
      self.pos += 1;
      result = Expr::And(Box::new(result), Box::new(self.unary()?));
    }
    Ok(result)
  }

  fn disjunction(&mut self) -> Result<Expr, String> {
    let mut result = self.conjunction()?;
    while self.peek() == Some("||") {
      self.pos += 1;
      result = Expr::Or(Box::new(result), Box::new(self.conjunction()?));
    }
    Ok(result)
  }
}

/// Reads an `if:` expression.
pub(crate) fn parse(expression: &str) -> Result<Expr, String> {
  let mut parser = Parser { tokens: tokenize(expression)?, pos: 0 };
  let result = parser.disjunction()?;
  match parser.peek() {
    | None => Ok(result),
    | Some(rest) => Err(format!("余った字句 {rest}")),
  }
}

/// Adds the nodes of `expr` to the arena, the children first, with the properties read from `context`, and returns
/// the index of its root.
pub(crate) fn push(expr: &Expr, context: &Js, numbering: &mut Numbering, nodes: &mut Vec<Node>) -> usize {
  let node = match expr {
    | Expr::Text(text) => Node::Leaf(numbering.text(text)),
    | Expr::Literal(Some(value)) => Node::Leaf(Value::Boolean(*value)),
    | Expr::Literal(None) => Node::Leaf(Value::Null),
    | Expr::Path { root, keys } => {
      let mut read = context.get(root).map_or(Read::Undefined, Read::Found);
      for key in keys {
        read = read.key(key);
      }
      Node::Leaf(numbering.value(read))
    },
    | Expr::Not(child) => Node::Not(push(child, context, numbering, nodes)),
    | Expr::And(left, right) => {
      let left = push(left, context, numbering, nodes);
      Node::And(left, push(right, context, numbering, nodes))
    },
    | Expr::Or(left, right) => {
      let left = push(left, context, numbering, nodes);
      Node::Or(left, push(right, context, numbering, nodes))
    },
    | Expr::Equal(left, right) => {
      let left = push(left, context, numbering, nodes);
      Node::Equal(left, push(right, context, numbering, nodes))
    },
    | Expr::NotEqual(left, right) => {
      let left = push(left, context, numbering, nodes);
      Node::NotEqual(left, push(right, context, numbering, nodes))
    },
  };
  nodes.push(node);
  nodes.len() - 1
}
