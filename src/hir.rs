use std::collections::HashMap;

use crate::{
    Category, Error, Span,
    numeric::Number,
    syntax::{self, Expression, Name, Op, Statement, Type},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Operator(pub Op, pub Type);

impl Operator {
    pub fn signature(self) -> Option<(usize, Type)> {
        use Op::*;
        use Type::*;
        Some(match self {
            Self(Neg, ty) if ty.signed_numeric() => (1, ty),
            Self(Not, Bool) => (1, Bool),
            Self(Add | Sub | Mul | Div, ty) if ty.numeric() => (2, ty),
            Self(Eq | Ne | Lt | Le | Gt | Ge, ty) if ty.numeric() => (2, Bool),
            Self(Add, String) => (2, String),
            Self(Eq | Ne, Bool | String) | Self(And | Or, Bool) => (2, Bool),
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
    Numeric(Number),
    Bool(bool),
    String(String),
    Unit,
}

impl Constant {
    pub fn ty(&self) -> Type {
        match self {
            Self::Numeric(value) => value.ty(),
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
    Convert(Type, Type, Box<Expr>),
    Interpolate(Vec<Expr>),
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
    if Type::named(name.0).is_some() || name.0 == "print" {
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

pub(crate) fn check(ast: &[syntax::Function<'_>]) -> Result<Hir, Vec<Error>> {
    let mut names: HashMap<_, usize> = HashMap::new();
    let mut signatures: Vec<Signature> = Vec::new();
    let mut errors = Vec::new();
    for function in ast {
        let name = function.name;
        let result = unreserved(name).and_then(|()| {
            if let Some(&previous) = names.get(name.0) {
                return Err(duplicate(name, signatures[previous].span));
            }
            Ok(())
        });
        if let Err(error) = result {
            errors.push(error);
            if errors.len() == 100 {
                break;
            }
            continue;
        }
        names.insert(name.0, signatures.len());
        signatures.push(Signature {
            name: name.0.into(),
            span: name.1,
            params: function.params.iter().map(|(_, ty)| *ty).collect(),
            result: function.result,
        });
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let entry = *names
        .get("main")
        .ok_or_else(|| vec![semantic(Span::default(), "missing main()")])?;
    let main = &signatures[entry];
    if !main.params.is_empty() || main.result != Type::Unit {
        return Err(vec![semantic(
            main.span,
            "main must take no parameters and return Unit",
        )]);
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
        let result = (|| {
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
            Ok((checker.locals, body, function.end))
        })();
        match result {
            Ok(body) => bodies.push(body),
            Err(error) => errors.push(error),
        }
        if errors.len() == 100 {
            break;
        }
    }
    if !errors.is_empty() {
        return Err(errors);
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
                    let init = self.expected(init, *annotation)?;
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
                    let value = self.expected(value, Some(self.locals[binding.slot]))?;
                    require(value.ty, self.locals[binding.slot], value.span)?;
                    (Stmt::Store(binding.slot, value), false)
                }
                Statement::Return(value) => {
                    let value = value
                        .as_ref()
                        .map(|value| self.expected(value, Some(self.result)))
                        .transpose()?;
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
        self.expected(ast, None)
    }

    fn expected(&self, ast: &syntax::Expr<'_>, expected: Option<Type>) -> Result<Expr, Error> {
        let span = ast.span;
        let constant = |value: Constant| Expr {
            ty: value.ty(),
            kind: ExprKind::Constant(value),
            span,
        };
        let (kind, ty) = match &ast.kind {
            Expression::Int(text) => {
                return literal_integer(text, false, expected, span).map(constant);
            }
            Expression::Float(text) => {
                let ty = expected.filter(|ty| ty.numeric()).unwrap_or(Type::Float);
                let number = Number::decimal(text, ty).ok_or_else(|| {
                    semantic(span, format!("invalid floating literal for {ty:?}"))
                })?;
                return Ok(constant(Constant::Numeric(number)));
            }
            Expression::Bool(value) => return Ok(constant(Constant::Bool(*value))),
            Expression::String(value) => return Ok(constant(Constant::String(value.clone()))),
            Expression::Interpolation(fragments) => {
                let mut parts = Vec::with_capacity(fragments.len());
                for fragment in fragments {
                    match fragment {
                        syntax::Fragment::Text(text) => {
                            parts.push(constant(Constant::String(text.clone())));
                        }
                        syntax::Fragment::Binding(name) => {
                            let slot = self.local(*name)?.slot;
                            let ty = self.locals[slot];
                            if !ty.printable() {
                                return Err(semantic(
                                    name.1,
                                    "interpolation requires a printable scalar",
                                ));
                            }
                            parts.push(Expr {
                                kind: ExprKind::Load(slot),
                                ty,
                                span: name.1,
                            });
                        }
                    }
                }
                (ExprKind::Interpolate(parts), Type::String)
            }
            Expression::Local(name) => {
                let slot = self.local(*name)?.slot;
                (ExprKind::Load(slot), self.locals[slot])
            }
            Expression::Group(inner) => {
                let mut inner = self.expected(inner, expected)?;
                inner.span = span;
                return Ok(inner);
            }
            Expression::Call(name, args) => {
                if self.lookup(name.0).is_some() {
                    return Err(semantic(name.1, "local binding is not callable"));
                }
                if let Some(ty) = Type::named(name.0).filter(|ty| ty.numeric()) {
                    let [arg] = args.as_slice() else {
                        return Err(semantic(span, "numeric conversion expects one argument"));
                    };
                    let arg = self.expr(arg)?;
                    if !arg.ty.numeric() {
                        return Err(semantic(
                            arg.span,
                            "numeric conversion requires a numeric operand",
                        ));
                    }
                    (ExprKind::Convert(arg.ty, ty, Box::new(arg)), ty)
                } else if name.0 == "print" {
                    let [arg] = args.as_slice() else {
                        return Err(semantic(span, "print expects one argument"));
                    };
                    let arg = self.expr(arg)?;
                    if !arg.ty.printable() {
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
                        let arg = self.expected(arg, Some(ty))?;
                        require(arg.ty, ty, arg.span)?;
                        checked.push(arg);
                    }
                    (ExprKind::Call(id, checked), signature.result)
                }
            }
            Expression::Unary(op, operand) => {
                if *op == Op::Neg
                    && let Expression::Int(text) = operand.kind
                    && (expected.is_some_and(|ty| ty.numeric() && ty != Type::Int)
                        || text.trim_start_matches('0') == "9223372036854775808")
                {
                    return literal_integer(text, true, expected, span).map(constant);
                }
                let context = expected.filter(|ty| *op == Op::Neg && ty.numeric());
                let operand = self.expected(operand, context)?;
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
                let context = expected.filter(|ty| {
                    ty.numeric() && matches!(op, Op::Add | Op::Sub | Op::Mul | Op::Div)
                });
                let left = self.expected(left, context)?;
                let right = self.expected(right, context)?;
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

fn literal_integer(
    text: &str,
    negative: bool,
    expected: Option<Type>,
    span: Span,
) -> Result<Constant, Error> {
    let ty = expected.filter(|ty| ty.numeric()).unwrap_or(Type::Int);
    let value = Number::integer(text, negative, ty)
        .ok_or_else(|| semantic(span, format!("integer literal outside {ty:?} range")))?;
    Ok(Constant::Numeric(value))
}
