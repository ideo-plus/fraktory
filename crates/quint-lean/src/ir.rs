//! The part of the Quint IR (the JSON of `quint compile`) that the translation reads.
//!
//! Decoding keeps every construct it meets, supported or not, so that the translation can name an unsupported one
//! together with its place in the source.

use alloc::{
  boxed::Box,
  collections::BTreeMap,
  string::{String, ToString},
  vec::Vec,
};

use crate::json::Json;

/// A Quint type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Ty {
  Int,
  Bool,
  Str,
  Named(String),
  Set(Box<Ty>),
  List(Box<Ty>),
  Map(Box<Ty>, Box<Ty>),
  Tuple(Vec<Ty>),
  Record(Vec<(String, Ty)>),
  Sum(Vec<(String, Ty)>),
  Oper(Vec<Ty>, Box<Ty>),
  Var(String),
}

/// A Quint expression with the id that the type table and the source map are keyed by.
#[derive(Clone, Debug)]
pub(crate) struct Expr {
  pub(crate) id: u64,
  pub(crate) kind: ExprKind,
}

#[derive(Clone, Debug)]
pub(crate) enum ExprKind {
  Int(String),
  Bool(bool),
  Str(String),
  Name(String),
  App(String, Vec<Expr>),
  Lambda(Vec<Param>, Box<Expr>),
  Let(Box<Def>, Box<Expr>),
}

#[derive(Clone, Debug)]
pub(crate) struct Param {
  pub(crate) id: u64,
  pub(crate) name: String,
}

/// An operator definition: `pure val`, `pure def`, `val`, `def`, `action`, `nondet`, `temporal`, `run`.
#[derive(Clone, Debug)]
pub(crate) struct Def {
  pub(crate) id: u64,
  pub(crate) name: String,
  pub(crate) qualifier: String,
  pub(crate) expr: Expr,
}

#[derive(Clone, Debug)]
pub(crate) enum Decl {
  Def(Def),
  Var { id: u64, name: String, ty: Ty },
  Const { id: u64 },
  TypeDef { id: u64, name: String, ty: Option<Ty> },
  Other { id: u64, kind: String },
}

#[derive(Clone, Debug)]
pub(crate) struct Module {
  pub(crate) name: String,
  pub(crate) declarations: Vec<Decl>,
}

/// The decoded IR: the modules, the name of the main module, and the type of every expression.
#[derive(Clone, Debug)]
pub(crate) struct Ir {
  pub(crate) modules: Vec<Module>,
  pub(crate) main: String,
  pub(crate) types: BTreeMap<u64, Ty>,
}

/// Where decoding found JSON that is not the IR it expects.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DecodeError(pub(crate) String);

type Decoded<T> = Result<T, DecodeError>;

fn missing(what: &str) -> DecodeError {
  DecodeError(what.to_string())
}

fn field<'a>(json: &'a Json, key: &str, context: &str) -> Decoded<&'a Json> {
  json.get(key).ok_or_else(|| missing(&alloc::format!("{context} has no `{key}`")))
}

fn text<'a>(json: &'a Json, key: &str, context: &str) -> Decoded<&'a str> {
  field(json, key, context)?.as_str().ok_or_else(|| missing(&alloc::format!("`{key}` of {context} is not a string")))
}

fn id(json: &Json, context: &str) -> Decoded<u64> {
  match field(json, "id", context)? {
    | Json::Number(digits) => digits.parse().map_err(|_| missing(&alloc::format!("the id of {context} is not an id"))),
    | _ => Err(missing(&alloc::format!("the id of {context} is not a number"))),
  }
}

fn items<'a>(json: &'a Json, key: &str, context: &str) -> Decoded<&'a [Json]> {
  field(json, key, context)?.as_array().ok_or_else(|| missing(&alloc::format!("`{key}` of {context} is not an array")))
}

impl Ty {
  pub(crate) fn decode(json: &Json) -> Decoded<Ty> {
    let kind = text(json, "kind", "a type")?;
    Ok(match kind {
      | "int" => Ty::Int,
      | "bool" => Ty::Bool,
      | "str" => Ty::Str,
      | "const" => Ty::Named(text(json, "name", "a named type")?.to_string()),
      | "var" => Ty::Var(text(json, "name", "a type variable")?.to_string()),
      | "set" => Ty::Set(Box::new(Ty::decode(field(json, "elem", "a set type")?)?)),
      | "list" => Ty::List(Box::new(Ty::decode(field(json, "elem", "a list type")?)?)),
      | "fun" => Ty::Map(
        Box::new(Ty::decode(field(json, "arg", "a map type")?)?),
        Box::new(Ty::decode(field(json, "res", "a map type")?)?),
      ),
      | "oper" => Ty::Oper(
        items(json, "args", "an operator type")?.iter().map(Ty::decode).collect::<Decoded<_>>()?,
        Box::new(Ty::decode(field(json, "res", "an operator type")?)?),
      ),
      | "tup" => Ty::Tuple(row(field(json, "fields", "a tuple type")?)?.into_iter().map(|(_, ty)| ty).collect()),
      | "rec" => Ty::Record(row(field(json, "fields", "a record type")?)?),
      | "sum" => Ty::Sum(row(field(json, "fields", "a sum type")?)?),
      | other => return Err(missing(&alloc::format!("unknown type kind `{other}`"))),
    })
  }
}

// 行の型（タプル、レコード、和型の欄）。欄が開いた行（型変数で続く行）は、決まった型として扱えないので拒む。
fn row(json: &Json) -> Decoded<Vec<(String, Ty)>> {
  if text(json, "kind", "a row")? == "empty" {
    return Ok(Vec::new());
  }
  let other = text(field(json, "other", "a row")?, "kind", "the rest of a row")?;
  if other != "empty" {
    return Err(missing("a row type that is left open"));
  }
  items(json, "fields", "a row")?
    .iter()
    .map(|member| {
      Ok((
        text(member, "fieldName", "a row field")?.to_string(),
        Ty::decode(field(member, "fieldType", "a row field")?)?,
      ))
    })
    .collect()
}

impl Expr {
  pub(crate) fn decode(json: &Json) -> Decoded<Expr> {
    let expr_id = id(json, "an expression")?;
    let kind = match text(json, "kind", "an expression")? {
      | "int" => match field(json, "value", "an integer")? {
        | Json::Number(digits) => ExprKind::Int(digits.clone()),
        | Json::String(digits) => ExprKind::Int(digits.clone()),
        | _ => return Err(missing("an integer literal that is not a number")),
      },
      | "bool" => match field(json, "value", "a Boolean")? {
        | Json::Bool(value) => ExprKind::Bool(*value),
        | _ => return Err(missing("a Boolean literal that is not a Boolean")),
      },
      | "str" => ExprKind::Str(text(json, "value", "a string literal")?.to_string()),
      | "name" => ExprKind::Name(text(json, "name", "a name")?.to_string()),
      | "app" => ExprKind::App(
        text(json, "opcode", "an application")?.to_string(),
        items(json, "args", "an application")?.iter().map(Expr::decode).collect::<Decoded<_>>()?,
      ),
      | "lambda" => ExprKind::Lambda(
        items(json, "params", "a lambda")?
          .iter()
          .map(|param| {
            Ok(Param { id: id(param, "a parameter")?, name: text(param, "name", "a parameter")?.to_string() })
          })
          .collect::<Decoded<_>>()?,
        Box::new(Expr::decode(field(json, "expr", "a lambda")?)?),
      ),
      | "let" => ExprKind::Let(
        Box::new(Def::decode(field(json, "opdef", "a let")?)?),
        Box::new(Expr::decode(field(json, "expr", "a let")?)?),
      ),
      | other => return Err(missing(&alloc::format!("unknown expression kind `{other}`"))),
    };
    Ok(Expr { id: expr_id, kind })
  }
}

impl Def {
  pub(crate) fn decode(json: &Json) -> Decoded<Def> {
    Ok(Def {
      id: id(json, "a definition")?,
      name: text(json, "name", "a definition")?.to_string(),
      qualifier: text(json, "qualifier", "a definition")?.to_string(),
      expr: Expr::decode(field(json, "expr", "a definition")?)?,
    })
  }

  /// The parameters and the body: `pure def f(x) = e` is a lambda in the IR.
  pub(crate) fn params_and_body(&self) -> (&[Param], &Expr) {
    match &self.expr.kind {
      | ExprKind::Lambda(params, body) if !matches!(self.qualifier.as_str(), "nondet") => (params, body),
      | _ => (&[], &self.expr),
    }
  }
}

impl Decl {
  fn decode(json: &Json) -> Decoded<Decl> {
    let context = "a declaration";
    Ok(match text(json, "kind", context)? {
      | "def" => Decl::Def(Def::decode(json)?),
      | "var" => Decl::Var {
        id: id(json, context)?,
        name: text(json, "name", context)?.to_string(),
        ty: Ty::decode(field(json, "typeAnnotation", "a state variable")?)?,
      },
      | "const" => Decl::Const { id: id(json, context)? },
      | "typedef" => Decl::TypeDef {
        id: id(json, context)?,
        name: text(json, "name", context)?.to_string(),
        ty: json.get("type").map(Ty::decode).transpose()?,
      },
      | other => Decl::Other { id: id(json, context)?, kind: other.to_string() },
    })
  }
}

impl Ir {
  pub(crate) fn decode(json: &Json) -> Decoded<Ir> {
    let modules = items(json, "modules", "the IR")?
      .iter()
      .map(|module| {
        Ok(Module {
          name: text(module, "name", "a module")?.to_string(),
          declarations: items(module, "declarations", "a module")?.iter().map(Decl::decode).collect::<Decoded<_>>()?,
        })
      })
      .collect::<Decoded<Vec<_>>>()?;
    let mut types = BTreeMap::new();
    for (key, entry) in
      field(json, "types", "the IR")?.as_object().ok_or_else(|| missing("`types` is not an object"))?
    {
      let key = key.parse().map_err(|_| missing("a key of `types` is not an id"))?;
      types.insert(key, Ty::decode(field(entry, "type", "a type entry")?)?);
    }
    Ok(Ir { modules, main: text(json, "main", "the IR")?.to_string(), types })
  }
}
