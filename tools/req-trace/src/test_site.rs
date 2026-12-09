//! Whether a `utest` tag sits on a test that runs: a `#[test]` function (a proptest function included), or an action
//! branch of an MBT driver that a `#[quint_run]` test drives, in a file that a test target compiles.
//!
//! A source file is read with the Rust lexer of `proc-macro2`, so that comments, strings, and raw strings are told
//! apart from code, and a doc comment becomes a `#[doc]` attribute. A tag is a comment, which the lexer drops, so the
//! check looks at the first token on a line after the tag.

use std::{
  collections::BTreeMap,
  fs,
  path::{Component, Path, PathBuf},
  str::FromStr,
};

use fraktory_tool_decision::req_trace::{is_running_test, TestAttributesInput};
use proc_macro2::{Delimiter, Spacing, TokenStream, TokenTree};

#[derive(Debug)]
enum Kind {
  /// `#[...]`, or `#![...]` when `inner`, with the path of the attribute (`test`, `quint_run`, `tokio::test`).
  Attribute {
    inner: bool,
    path: String,
  },
  Ident(String),
  /// `=>`.
  Arrow,
  Open(Delimiter),
  Close,
  Other,
}

#[derive(Debug)]
struct Token {
  kind: Kind,
  /// The line of the token, from 1.
  line: usize,
  /// Whether the token is inside the group of a `switch!` macro.
  in_switch: bool,
  /// Whether the token is inside the braces of an item with `#[cfg]` or `#[cfg_attr]`, such as a module that may be
  /// compiled out.
  conditional: bool,
}

/// Where a token sits among its enclosing groups.
#[derive(Debug, Clone, Copy)]
struct Context {
  in_switch: bool,
  conditional: bool,
}

/// The tokens of a Rust source file, flattened out of their groups in source order.
pub struct SourceTokens {
  tokens: Vec<Token>,
}

/// An identifier that stands in for a line, to find out whether the line is code or inside a literal or a comment.
const PROBE: &str = "__req_trace_probe__";

impl SourceTokens {
  /// The tokens of `text`, or `None` when the lexer rejects it.
  pub fn lex(text: &str) -> Option<Self> {
    let stream = TokenStream::from_str(text).ok()?;
    let mut tokens = Vec::new();
    flatten(stream, Context { in_switch: false, conditional: false }, &mut tokens);
    Some(Self { tokens })
  }

  /// Whether the code that starts after the line `tag_line` (from 1) is a test that runs: a function with `#[test]` or
  /// `#[quint_run]` and without `#[ignore]`, or an action branch of `switch!` in a file whose `#[quint_run]` test runs.
  pub fn has_running_test_after(&self, tag_line: usize) -> bool {
    let tokens = &self.tokens;
    let Some(start) = tokens.iter().position(|token| token.line > tag_line) else {
      return false;
    };
    let conditional = tokens[start].conditional;
    let (attributes, next) = outer_attributes(tokens, start);
    if is_function_at(tokens, next) {
      return runs(conditional, &attributes, &["test", "quint_run"]);
    }
    !conditional && is_driver_branch_at(tokens, start) && self.runs_quint_test()
  }

  /// Whether a function with `#[quint_run]` and without `#[ignore]` is in the file, so that its driver runs. Each run
  /// of outer attributes is read whole, so that a later attribute of a run is not read as a run of its own.
  fn runs_quint_test(&self) -> bool {
    let tokens = &self.tokens;
    let mut index = 0;
    while index < tokens.len() {
      let conditional = tokens[index].conditional;
      if !matches!(tokens[index].kind, Kind::Attribute { inner: false, .. }) {
        index += 1;
        continue;
      }
      let (attributes, next) = outer_attributes(tokens, index);
      if is_function_at(tokens, next) && runs(conditional, &attributes, &["quint_run"]) {
        return true;
      }
      index = next;
    }
    false
  }
}

/// Delegates running-test attribute evaluation to `fraktory_tool_decision::req_trace::is_running_test`.
fn runs(conditional: bool, attributes: &[&str], tests: &[&str]) -> bool {
  is_running_test(TestAttributesInput::new(
    conditional,
    attributes.iter().any(|path| tests.contains(path)),
    attributes.contains(&"ignore"),
    attributes.contains(&"cfg"),
    attributes.contains(&"cfg_attr"),
  ))
}

/// Whether the line `line` (from 1) of `text` is a line comment of its own: it starts with `//` and is not a doc
/// comment (`///` but not `////`, or `//!`), and it is not inside a literal or a block comment. The lexer decides the
/// last part: with the line replaced by an identifier, the identifier is a token only when the line was code level.
pub fn is_line_comment(text: &str, line: usize) -> bool {
  let Some(line_text) = text.lines().nth(line - 1).map(str::trim_start) else {
    return false;
  };
  let doc = (line_text.starts_with("///") && !line_text.starts_with("////")) || line_text.starts_with("//!");
  if !line_text.starts_with("//") || doc {
    return false;
  }
  let probed: String = text
    .lines()
    .enumerate()
    .map(|(index, original)| if index + 1 == line { PROBE } else { original })
    .collect::<Vec<_>>()
    .join("\n");
  TokenStream::from_str(&probed).is_ok_and(|stream| has_probe(stream, line))
}

fn has_probe(stream: TokenStream, line: usize) -> bool {
  stream.into_iter().any(|tree| match tree {
    | TokenTree::Ident(ident) => ident == PROBE && ident.span().start().line == line,
    | TokenTree::Group(group) => has_probe(group.stream(), line),
    | TokenTree::Punct(_) | TokenTree::Literal(_) => false,
  })
}

/// Flattens `stream` into `tokens`. An item or a match arm whose outer attributes include `#[cfg]` or `#[cfg_attr]`
/// marks the tokens in its braces as conditional; a `;` ends an item and a `,` ends an arm without braces.
fn flatten(stream: TokenStream, context: Context, tokens: &mut Vec<Token>) {
  let trees: Vec<TokenTree> = stream.into_iter().collect();
  let mut conditional_item = false;
  let mut index = 0;
  while index < trees.len() {
    let line = trees[index].span().start().line;
    let Context { in_switch, conditional } = context;
    let token = |kind| Token { kind, line, in_switch, conditional };
    match &trees[index] {
      | TokenTree::Punct(punct) if punct.as_char() == '#' => {
        let inner = matches!(trees.get(index + 1), Some(TokenTree::Punct(bang)) if bang.as_char() == '!');
        let group = index + 1 + usize::from(inner);
        match trees.get(group) {
          | Some(TokenTree::Group(attribute)) if attribute.delimiter() == Delimiter::Bracket => {
            let path = attribute_path(attribute.stream());
            conditional_item |= !inner && matches!(path.as_str(), "cfg" | "cfg_attr");
            tokens.push(token(Kind::Attribute { inner, path }));
            index = group;
          },
          | _ => tokens.push(token(Kind::Other)),
        }
      },
      | TokenTree::Punct(punct)
        if punct.as_char() == '='
          && punct.spacing() == Spacing::Joint
          && matches!(trees.get(index + 1), Some(TokenTree::Punct(next)) if next.as_char() == '>') =>
      {
        tokens.push(token(Kind::Arrow));
        index += 1;
      },
      | TokenTree::Ident(ident) => tokens.push(token(Kind::Ident(ident.to_string()))),
      | TokenTree::Group(group) => {
        let opens_switch = index >= 2
          && matches!(&trees[index - 1], TokenTree::Punct(bang) if bang.as_char() == '!')
          && matches!(&trees[index - 2], TokenTree::Ident(name) if name == "switch");
        let inner = Context {
          in_switch: in_switch || opens_switch,
          conditional: conditional || (conditional_item && group.delimiter() == Delimiter::Brace),
        };
        if group.delimiter() == Delimiter::Brace {
          conditional_item = false;
        }
        tokens.push(token(Kind::Open(group.delimiter())));
        flatten(group.stream(), inner, tokens);
        tokens.push(Token { kind: Kind::Close, line: group.span_close().start().line, in_switch, conditional });
      },
      | TokenTree::Punct(punct) => {
        if matches!(punct.as_char(), ';' | ',') {
          conditional_item = false;
        }
        tokens.push(token(Kind::Other));
      },
      | TokenTree::Literal(_) => tokens.push(token(Kind::Other)),
    }
    index += 1;
  }
}

/// The path at the start of an attribute: the identifiers joined with `::` before anything else.
fn attribute_path(stream: TokenStream) -> String {
  let mut path = String::new();
  for tree in stream {
    match tree {
      | TokenTree::Ident(ident) => path.push_str(&ident.to_string()),
      | TokenTree::Punct(punct) if punct.as_char() == ':' => path.push(':'),
      | _ => break,
    }
  }
  path
}

/// The paths of the outer attributes from `start` on, and the index of the token after them.
fn outer_attributes(tokens: &[Token], start: usize) -> (Vec<&str>, usize) {
  let mut paths = Vec::new();
  let mut index = start;
  while let Some(Kind::Attribute { inner: false, path }) = tokens.get(index).map(|token| &token.kind) {
    paths.push(path.as_str());
    index += 1;
  }
  (paths, index)
}

/// Whether a function item starts at `index`, after `pub`, `pub(...)`, `const`, `async`, or `unsafe`.
fn is_function_at(tokens: &[Token], index: usize) -> bool {
  let mut index = index;
  loop {
    match tokens.get(index).map(|token| &token.kind) {
      | Some(Kind::Ident(word)) if word == "pub" => {
        index += 1;
        if matches!(tokens.get(index).map(|token| &token.kind), Some(Kind::Open(Delimiter::Parenthesis))) {
          index = after_group(tokens, index);
        }
      },
      | Some(Kind::Ident(word)) if matches!(word.as_str(), "const" | "async" | "unsafe") => index += 1,
      | Some(Kind::Ident(word)) => return word == "fn",
      | _ => return false,
    }
  }
}

/// Whether a branch of `switch!` starts at `index`: `<action> =>` or `<action>(<parameters>) =>`.
fn is_driver_branch_at(tokens: &[Token], index: usize) -> bool {
  let Some(Token { kind: Kind::Ident(_), in_switch: true, .. }) = tokens.get(index) else {
    return false;
  };
  let mut next = index + 1;
  if matches!(tokens.get(next).map(|token| &token.kind), Some(Kind::Open(Delimiter::Parenthesis))) {
    next = after_group(tokens, next);
  }
  matches!(tokens.get(next).map(|token| &token.kind), Some(Kind::Arrow))
}

/// The index after the `Close` that matches the `Open` at `open`.
fn after_group(tokens: &[Token], open: usize) -> usize {
  let mut depth = 0_usize;
  for (index, token) in tokens.iter().enumerate().skip(open) {
    match token.kind {
      | Kind::Open(_) => depth += 1,
      | Kind::Close => {
        depth -= 1;
        if depth == 0 {
          return index + 1;
        }
      },
      | _ => {},
    }
  }
  tokens.len()
}

/// Whether a test target compiles the file: a file right under a `tests` directory, the `main.rs` of a directory
/// under it, or a file that such a `main.rs` declares with `mod`. The `main.rs` is taken from `sources`, the source
/// files that were read, or from the disk when `--src` did not select it.
pub fn is_compiled_by_test_target(path: &Path, sources: &BTreeMap<PathBuf, String>) -> bool {
  let components: Vec<Component<'_>> = path.components().collect();
  let Some(tests) = components.iter().rposition(|component| component.as_os_str() == "tests") else {
    return false;
  };
  match &components[tests + 1..] {
    | [_] => true,
    | [_, file] if file.as_os_str() == "main.rs" => true,
    | [directory, file] => {
      let main: PathBuf = components[..=tests].iter().collect::<PathBuf>().join(directory).join("main.rs");
      let Some(module) = Path::new(file.as_os_str()).file_stem().and_then(|stem| stem.to_str()) else {
        return false;
      };
      let text = sources.get(&main).cloned().or_else(|| fs::read_to_string(&main).ok());
      text.is_some_and(|text| text.lines().any(|line| declares_module(line.trim(), module)))
    },
    | _ => false,
  }
}

fn declares_module(line: &str, module: &str) -> bool {
  let mut rest = line;
  for visibility in ["pub(crate) ", "pub "] {
    rest = rest.strip_prefix(visibility).unwrap_or(rest);
  }
  rest == format!("mod {module};")
}
