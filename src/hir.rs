use std::collections::HashMap;

use crate::{
    Category, Error, Span,
    syntax::{self, Expression, Name, Op, Statement, Type},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Operator(pub Op, pub Type);

impl Operator {
    pub fn signature(self) -> Option<(usize, Type)> {
        use Op::*;
        use Type::*;
        Some(match self {
            Self(Neg, Int) | Self(Not, Bool) => (1, self.1),
            Self(Add | Sub | Mul | Div, Int) => (2, Int),
            Self(Add, String) => (2, String),
            Self(Eq | Ne, Int | Bool | String)
            | Self(Lt | Le | Gt | Ge, Int)
            | Self(And | Or, Bool) => (2, Bool),
            _ => return None,
        })
    }
}

pub(crate) struct Hir {
    pub functions: Vec<Function>,
    pub entry: usize,
}

#[derive(Debug)]
pub(crate) struct Signature {
    pub name: String,
    pub span: Span,
    pub params: Vec<Type>,
    pub result: Type,
}

pub(crate) struct Function {
    pub signature: Signature,
    pub locals: Vec<Type>,
    pub body: Block,
    pub end: Span,
}

pub(crate) struct Block {
    pub statements: Vec<(Stmt, Span)>,
    pub returns: bool,
}

pub(crate) enum Stmt {
    Store(usize, Expr),
    Return(Option<Expr>),
    Drop(Expr),
    If(Expr, Block, Block),
    While(Expr, Block),
    Block(Block),
}

#[derive(Clone, Debug)]
pub(crate) enum Constant {
    Int(i64),
    Bool(bool),
    String(String),
    Unit,
}

impl Constant {
    pub fn ty(&self) -> Type {
        match self {
            Self::Int(_) => Type::Int,
            Self::Bool(_) => Type::Bool,
            Self::String(_) => Type::String,
            Self::Unit => Type::Unit,
        }
    }
}

pub(crate) struct Expr {
    pub kind: ExprKind,
    pub ty: Type,
    pub span: Span,
}

pub(crate) enum ExprKind {
    Constant(Constant),
    Load(usize),
    Call(usize, Vec<Expr>),
    Print(Box<Expr>),
    Unary(Operator, Box<Expr>),
    Binary(Operator, Box<Expr>, Box<Expr>),
}

fn semantic(span: Span, message: impl Into<String>) -> Error {
    Error::new(Category::Semantic, span, message)
}

fn duplicate(name: Name<'_>, previous: Span) -> Error {
    let mut error = semantic(name.1, format!("duplicate declaration of '{}'", name.0));
    error.related = Some(previous);
    error
}

fn unreserved(name: Name<'_>) -> Result<(), Error> {
    if matches!(name.0, "Int" | "Bool" | "String" | "Unit" | "print") {
        return Err(semantic(name.1, format!("'{}' is reserved", name.0)));
    }
    Ok(())
}

fn require(actual: Type, expected: Type, span: Span) -> Result<(), Error> {
    if actual != expected {
        return Err(semantic(
            span,
            format!("expected {expected:?}, found {actual:?}"),
        ));
    }
    Ok(())
}

pub(crate) fn check(ast: &[syntax::Function<'_>]) -> Result<Hir, Error> {
    let mut names = HashMap::new();
    let mut signatures: Vec<Signature> = Vec::new();
    for function in ast {
        let name = function.name;
        unreserved(name)?;
        if let Some(previous) = names.insert(name.0, signatures.len()) {
            return Err(duplicate(name, signatures[previous].span));
        }
        signatures.push(Signature {
            name: name.0.into(),
            span: name.1,
            params: function.params.iter().map(|(_, ty)| *ty).collect(),
            result: function.result,
        });
    }
    let entry = *names
        .get("main")
        .ok_or_else(|| semantic(Span::default(), "missing main()"))?;
    let main = &signatures[entry];
    if !main.params.is_empty() || main.result != Type::Unit {
        return Err(semantic(
            main.span,
            "main must take no parameters and return Unit",
        ));
    }
    let mut bodies = Vec::new();
    for function in ast {
        let mut checker = Checker {
            names: &names,
            signatures: &signatures,
            result: function.result,
            locals: Vec::new(),
            scopes: vec![HashMap::new()],
        };
        for &(name, ty) in &function.params {
            checker.bind(name, ty, false)?;
        }
        let body = checker.block(&function.body)?;
        if function.result != Type::Unit && !body.returns {
            return Err(semantic(
                function.end,
                "function can finish without returning a value",
            ));
        }
        bodies.push((checker.locals, body, function.end));
    }
    let functions = signatures
        .into_iter()
        .zip(bodies)
        .map(|(signature, (locals, body, end))| Function {
            signature,
            locals,
            body,
            end,
        })
        .collect();
    Ok(Hir { functions, entry })
}

#[derive(Clone, Copy)]
struct Binding {
    slot: usize,
    mutable: bool,
    span: Span,
}

struct Checker<'a, 'src> {
    names: &'a HashMap<&'src str, usize>,
    signatures: &'a [Signature],
    result: Type,
    locals: Vec<Type>,
    scopes: Vec<HashMap<&'src str, Binding>>,
}

impl<'src> Checker<'_, 'src> {
    fn bind(&mut self, name: Name<'src>, ty: Type, mutable: bool) -> Result<usize, Error> {
        unreserved(name)?;
        let scope = self.scopes.last_mut().expect("function scope exists");
        if let Some(previous) = scope.get(name.0) {
            return Err(duplicate(name, previous.span));
        }
        let slot = self.locals.len();
        self.locals.push(ty);
        scope.insert(
            name.0,
            Binding {
                slot,
                mutable,
                span: name.1,
            },
        );
        Ok(slot)
    }

    fn lookup(&self, name: &str) -> Option<Binding> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name).copied())
    }

    fn local(&self, name: Name<'_>) -> Result<Binding, Error> {
        self.lookup(name.0)
            .ok_or_else(|| semantic(name.1, format!("unknown binding '{}'", name.0)))
    }

    fn nested(&mut self, ast: &syntax::Block<'src>) -> Result<Block, Error> {
        self.scopes.push(HashMap::new());
        let result = self.block(ast);
        self.scopes.pop();
        result
    }

    fn block(&mut self, ast: &syntax::Block<'src>) -> Result<Block, Error> {
        let mut statements = Vec::new();
        let mut returns = false;
        for statement in ast {
            let span = statement.span;
            let (kind, exits) = match &statement.kind {
                Statement::Bind(name, mutable, annotation, init) => {
                    let init = self.expr(init)?;
                    if let Some(ty) = annotation {
                        require(init.ty, *ty, init.span)?;
                    }
                    (
                        Stmt::Store(self.bind(*name, init.ty, *mutable)?, init),
                        false,
                    )
                }
                Statement::Assign(name, value) => {
                    let binding = self.local(*name)?;
                    if !binding.mutable {
                        let mut error = semantic(name.1, "cannot assign to an immutable binding");
                        error.related = Some(binding.span);
                        return Err(error);
                    }
                    let value = self.expr(value)?;
                    require(value.ty, self.locals[binding.slot], value.span)?;
                    (Stmt::Store(binding.slot, value), false)
                }
                Statement::Return(value) => {
                    let value = value.as_ref().map(|value| self.expr(value)).transpose()?;
                    let (ty, check_span) = value
                        .as_ref()
                        .map_or((Type::Unit, span), |expr| (expr.ty, expr.span));
                    require(ty, self.result, check_span)?;
                    (Stmt::Return(value), true)
                }
                Statement::Call(call) => (Stmt::Drop(self.expr(call)?), false),
                Statement::If(condition, yes, no) => {
                    let condition = self.expr(condition)?;
                    require(condition.ty, Type::Bool, condition.span)?;
                    let yes = self.nested(yes)?;
                    let no = self.nested(no)?;
                    let exits = yes.returns && no.returns;
                    (Stmt::If(condition, yes, no), exits)
                }
                Statement::While(condition, body) => {
                    let condition = self.expr(condition)?;
                    require(condition.ty, Type::Bool, condition.span)?;
                    (Stmt::While(condition, self.nested(body)?), false)
                }
                Statement::Block(body) => {
                    let body = self.nested(body)?;
                    let exits = body.returns;
                    (Stmt::Block(body), exits)
                }
            };
            if !returns {
                statements.push((kind, span));
            }
            returns |= exits;
        }
        Ok(Block {
            statements,
            returns,
        })
    }

    fn expr(&self, ast: &syntax::Expr<'_>) -> Result<Expr, Error> {
        let span = ast.span;
        let constant = |value: Constant| Expr {
            ty: value.ty(),
            kind: ExprKind::Constant(value),
            span,
        };
        let (kind, ty) = match &ast.kind {
            Expression::Int(text) => {
                let value = text
                    .parse()
                    .map_err(|_| semantic(span, "integer literal outside Int range"))?;
                return Ok(constant(Constant::Int(value)));
            }
            Expression::Bool(value) => return Ok(constant(Constant::Bool(*value))),
            Expression::String(value) => return Ok(constant(Constant::String(value.clone()))),
            Expression::Local(name) => {
                let slot = self.local(*name)?.slot;
                (ExprKind::Load(slot), self.locals[slot])
            }
            Expression::Group(inner) => {
                let mut inner = self.expr(inner)?;
                inner.span = span;
                return Ok(inner);
            }
            Expression::Call(name, args) => {
                if self.lookup(name.0).is_some() {
                    return Err(semantic(name.1, "local binding is not callable"));
                }
                if name.0 == "print" {
                    let [arg] = args.as_slice() else {
                        return Err(semantic(span, "print expects one argument"));
                    };
                    let arg = self.expr(arg)?;
                    if arg.ty == Type::Unit {
                        return Err(semantic(arg.span, "print expects Int, Bool or String"));
                    }
                    (ExprKind::Print(Box::new(arg)), Type::Unit)
                } else {
                    let &id = self.names.get(name.0).ok_or_else(|| {
                        semantic(name.1, format!("unknown function '{}'", name.0))
                    })?;
                    let signature = &self.signatures[id];
                    if args.len() != signature.params.len() {
                        return Err(semantic(
                            span,
                            format!(
                                "expected {} arguments, found {}",
                                signature.params.len(),
                                args.len()
                            ),
                        ));
                    }
                    let mut checked = Vec::new();
                    for (arg, &ty) in args.iter().zip(&signature.params) {
                        let arg = self.expr(arg)?;
                        require(arg.ty, ty, arg.span)?;
                        checked.push(arg);
                    }
                    (ExprKind::Call(id, checked), signature.result)
                }
            }
            Expression::Unary(op, operand) => {
                if *op == Op::Neg
                    && let Expression::Int(text) = operand.kind
                    && text.trim_start_matches('0') == "9223372036854775808"
                {
                    return Ok(constant(Constant::Int(i64::MIN)));
                }
                let operand = self.expr(operand)?;
                let operator = Operator(*op, operand.ty);
                let (_, ty) = operator.signature().ok_or_else(|| {
                    semantic(
                        span,
                        format!("operator {op:?} does not accept {:?}", operand.ty),
                    )
                })?;
                (ExprKind::Unary(operator, Box::new(operand)), ty)
            }
            Expression::Binary(op, left, right) => {
                let left = self.expr(left)?;
                let right = self.expr(right)?;
                require(right.ty, left.ty, right.span)?;
                let operator = Operator(*op, left.ty);
                let (_, ty) = operator.signature().ok_or_else(|| {
                    semantic(
                        span,
                        format!("operator {op:?} does not accept {:?}", left.ty),
                    )
                })?;
                (
                    ExprKind::Binary(operator, Box::new(left), Box::new(right)),
                    ty,
                )
            }
        };
        Ok(Expr { kind, ty, span })
    }
}
