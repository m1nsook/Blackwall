use std::collections::HashMap;

use crate::{
    Category, Error, Span,
    numeric::Number,
    syntax::{self, Expression, Name, Op, Statement, Type, TypeSyntax},
    types::{Aggregate, Field, Layouts, Shape, Types},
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
            Self(Eq | Ne, Bool | String | Enum(_)) | Self(And | Or, Bool) => (2, Bool),
            _ => return None,
        })
    }
}

pub(crate) struct Hir {
    pub functions: Vec<Function>,
    pub entry: usize,
    pub layouts: Layouts,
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
    pub clear: Vec<(usize, Span)>,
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
    Aggregate(Aggregate, Vec<Expr>),
    Coalesce(Box<Expr>, Box<Expr>),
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
    if Type::named(name.0).is_some()
        || matches!(
            name.0,
            "Array" | "print" | "some" | "unwrap" | "is_null" | "len" | "push" | "pop"
        )
    {
        return Err(semantic(name.1, format!("'{}' is reserved", name.0)));
    }
    Ok(())
}

type NominalNames<'src> = HashMap<&'src str, (Type, Span)>;

fn intern(types: &mut Types, shape: Shape, span: Span) -> Result<Type, Error> {
    types
        .intern(shape)
        .ok_or_else(|| semantic(span, "invalid or excessively nested structural type"))
}

fn resolve(
    ty: &TypeSyntax<'_>,
    types: &mut Types,
    nominals: &NominalNames<'_>,
) -> Result<Type, Error> {
    let (name, span) = ty.name;
    let inner = if let Some(element) = &ty.element {
        let element = resolve(element, types, nominals)?;
        intern(types, Shape::Array(element), span)?
    } else {
        Type::named(name)
            .or_else(|| nominals.get(name).map(|entry| entry.0))
            .ok_or_else(|| semantic(span, format!("unknown type '{name}'")))?
    };
    if ty.optional {
        intern(types, Shape::Optional(inner), span)
    } else {
        Ok(inner)
    }
}

fn collect_layout<'src>(
    name: Name<'_>,
    nominal: &syntax::Nominal<'src>,
    types: &mut Types,
    nominals: &NominalNames<'_>,
) -> Result<(), Error> {
    let mut seen = HashMap::new();
    let mut check_member = |member: Name<'src>| {
        unreserved(member)?;
        if let Some(previous) = seen.insert(member.0, member.1) {
            return Err(duplicate(member, previous));
        }
        Ok(())
    };
    match (nominals[name.0].0, nominal) {
        (Type::Record(id), syntax::Nominal::Record(fields)) => {
            if fields.is_empty() {
                return Err(semantic(name.1, "struct requires at least one field"));
            }
            let mut layout = Vec::new();
            for (field, mutable, ty) in fields {
                check_member(*field)?;
                layout.push(Field {
                    name: field.0.into(),
                    span: field.1,
                    ty: resolve(ty, types, nominals)?,
                    mutable: *mutable,
                });
            }
            types.layouts.records[id] = layout;
        }
        (Type::Enum(id), syntax::Nominal::Enum(variants)) => {
            if variants.is_empty() {
                return Err(semantic(name.1, "enum requires at least one variant"));
            }
            let mut layout = Vec::new();
            for &variant in variants {
                check_member(variant)?;
                layout.push(variant.0.into());
            }
            types.layouts.enums[id] = layout;
        }
        _ => unreachable!("nominal kind is fixed at declaration"),
    }
    Ok(())
}

pub(crate) fn check(ast: &syntax::Ast<'_>) -> Result<Hir, Vec<Error>> {
    let mut names: HashMap<_, usize> = HashMap::new();
    let mut nominals = NominalNames::new();
    let mut types = Types::default();
    let mut signatures: Vec<Signature> = Vec::new();
    let mut errors = Vec::new();
    for (name, declaration) in &ast.nominals {
        let result = unreserved(*name).and_then(|()| {
            if let Some(&(_, previous)) = nominals.get(name.0) {
                return Err(duplicate(*name, previous));
            }
            let ty = match declaration {
                syntax::Nominal::Enum(_) => {
                    let id = types.layouts.enums.len();
                    types.layouts.enums.push(Vec::new());
                    Type::Enum(id)
                }
                syntax::Nominal::Record(_) => {
                    let id = types.layouts.records.len();
                    types.layouts.records.push(Vec::new());
                    Type::Record(id)
                }
            };
            nominals.insert(name.0, (ty, name.1));
            Ok(())
        });
        if let Err(error) = result {
            errors.push(error);
            if errors.len() == 100 {
                return Err(errors);
            }
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    for (name, declaration) in &ast.nominals {
        if let Err(error) = collect_layout(*name, declaration, &mut types, &nominals) {
            errors.push(error);
            if errors.len() == 100 {
                return Err(errors);
            }
        }
    }
    for function in &ast.functions {
        let name = function.name;
        let result = (|| {
            unreserved(name)?;
            if let Some(&previous) = names.get(name.0) {
                return Err(duplicate(name, signatures[previous].span));
            }
            if let Some(&(_, previous)) = nominals.get(name.0) {
                let (later, earlier) = if name.1.start < previous.start {
                    ((name.0, previous), name.1)
                } else {
                    (name, previous)
                };
                return Err(duplicate(later, earlier));
            }
            let params = function
                .params
                .iter()
                .map(|(_, ty)| resolve(ty, &mut types, &nominals))
                .collect::<Result<Vec<_>, _>>()?;
            let result = match &function.result {
                Some(ty) => resolve(ty, &mut types, &nominals)?,
                None => Type::Unit,
            };
            names.insert(name.0, signatures.len());
            signatures.push(Signature {
                name: name.0.into(),
                span: name.1,
                params,
                result,
            });
            Ok(())
        })();
        if let Err(error) = result {
            errors.push(error);
            if errors.len() == 100 {
                return Err(errors);
            }
        }
    }
    if !errors.is_empty() {
        errors.sort_by_key(|error| error.span.start);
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
    for (function, signature) in ast.functions.iter().zip(&signatures) {
        let mut checker = Checker {
            names: &names,
            signatures: &signatures,
            result: signature.result,
            types: &mut types,
            nominals: &nominals,
            locals: Vec::new(),
            scopes: vec![HashMap::new()],
        };
        let result = (|| {
            for ((name, _), &ty) in function.params.iter().zip(&signature.params) {
                checker.bind(*name, ty, false)?;
            }
            let body = checker.block(&function.body)?;
            if signature.result != Type::Unit && !body.returns {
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
    Ok(Hir {
        functions,
        entry,
        layouts: types.layouts,
    })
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
    types: &'a mut Types,
    nominals: &'a NominalNames<'src>,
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
        let scope = self.scopes.pop().expect("nested scope exists");
        result.map(|mut block| {
            if !block.returns {
                block.clear = scope
                    .values()
                    .filter_map(|binding| {
                        matches!(
                            self.locals[binding.slot],
                            Type::Structural(_) | Type::Record(_) | Type::String
                        )
                        .then_some((binding.slot, binding.span))
                    })
                    .collect();
                block.clear.sort_unstable_by_key(|&(slot, _)| slot);
            }
            block
        })
    }

    fn block(&mut self, ast: &syntax::Block<'src>) -> Result<Block, Error> {
        let mut statements = Vec::new();
        let mut returns = false;
        for statement in ast {
            let span = statement.span;
            let (kind, exits) = match &statement.kind {
                Statement::Bind(name, mutable, annotation, init) => {
                    let ty = annotation
                        .as_ref()
                        .map(|ty| resolve(ty, self.types, self.nominals))
                        .transpose()?;
                    let init = self.expected(init, ty)?;
                    if let Some(ty) = ty {
                        self.require(init.ty, ty, init.span)?;
                    }
                    (
                        Stmt::Store(self.bind(*name, init.ty, *mutable)?, init),
                        false,
                    )
                }
                Statement::Assign(target, value) => (self.assignment(target, value)?, false),
                Statement::Return(value) => {
                    let value = value
                        .as_ref()
                        .map(|value| self.expected(value, Some(self.result)))
                        .transpose()?;
                    let (ty, check_span) = value
                        .as_ref()
                        .map_or((Type::Unit, span), |expr| (expr.ty, expr.span));
                    self.require(ty, self.result, check_span)?;
                    (Stmt::Return(value), true)
                }
                Statement::Call(call) => (Stmt::Drop(self.expr(call)?), false),
                Statement::If(condition, yes, no) => {
                    let condition = self.expr(condition)?;
                    self.require(condition.ty, Type::Bool, condition.span)?;
                    let yes = self.nested(yes)?;
                    let no = self.nested(no)?;
                    let exits = yes.returns && no.returns;
                    (Stmt::If(condition, yes, no), exits)
                }
                Statement::While(condition, body) => {
                    let condition = self.expr(condition)?;
                    self.require(condition.ty, Type::Bool, condition.span)?;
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
            clear: Vec::new(),
        })
    }

    fn require(&self, actual: Type, expected: Type, span: Span) -> Result<(), Error> {
        if actual == expected {
            return Ok(());
        }
        let mut expected_name = String::new();
        self.write_type(expected, &mut expected_name);
        let mut actual_name = String::new();
        self.write_type(actual, &mut actual_name);
        Err(semantic(
            span,
            format!("expected {expected_name}, found {actual_name}"),
        ))
    }

    fn write_type(&self, ty: Type, out: &mut String) {
        use std::fmt::Write as _;
        match self.types.layouts.shape(ty) {
            Some(Shape::Array(inner)) => {
                out.push_str("Array<");
                self.write_type(inner, out);
                out.push('>');
            }
            Some(Shape::Optional(inner)) => {
                self.write_type(inner, out);
                out.push('?');
            }
            None => {
                if matches!(ty, Type::Record(_) | Type::Enum(_))
                    && let Some((name, _)) = self
                        .nominals
                        .iter()
                        .find(|(_, (nominal, _))| *nominal == ty)
                {
                    out.push_str(name);
                } else {
                    write!(out, "{ty:?}").expect("writing to a String cannot fail");
                }
            }
        }
    }

    fn checked(&mut self, ast: &syntax::Expr<'src>, ty: Type) -> Result<Expr, Error> {
        let value = self.expected(ast, Some(ty))?;
        self.require(value.ty, ty, value.span)?;
        Ok(value)
    }

    fn array_type(&self, value: &Expr) -> Result<(Type, Type), Error> {
        match self.types.layouts.shape(value.ty) {
            Some(Shape::Array(element)) => Ok((value.ty, element)),
            _ => Err(semantic(value.span, "expected an array")),
        }
    }

    fn optional_type(&self, value: &Expr) -> Result<Type, Error> {
        match self.types.layouts.shape(value.ty) {
            Some(Shape::Optional(inner)) => Ok(inner),
            _ => Err(semantic(value.span, "expected an optional value")),
        }
    }

    fn field(&self, receiver: &Expr, name: Name<'_>) -> Result<(usize, usize, &Field), Error> {
        let Type::Record(id) = receiver.ty else {
            return Err(semantic(
                receiver.span,
                "field receiver must be a struct or an unshadowed enum name",
            ));
        };
        self.types.layouts.records[id]
            .iter()
            .enumerate()
            .find(|(_, field)| field.name == name.0)
            .map(|(index, field)| (id, index, field))
            .ok_or_else(|| semantic(name.1, format!("unknown field '{}'", name.0)))
    }

    fn assignment(
        &mut self,
        target: &syntax::Expr<'src>,
        rhs: &syntax::Expr<'src>,
    ) -> Result<Stmt, Error> {
        let span = target.span;
        let (op, args) = match &target.kind {
            Expression::Local(name) => {
                let binding = self.local(*name)?;
                if !binding.mutable {
                    let mut error = semantic(name.1, "cannot assign to an immutable binding");
                    error.related = Some(binding.span);
                    return Err(error);
                }
                return Ok(Stmt::Store(
                    binding.slot,
                    self.checked(rhs, self.locals[binding.slot])?,
                ));
            }
            Expression::Index(receiver, index) => {
                let receiver = self.expr(receiver)?;
                let (array, element) = self.array_type(&receiver)?;
                let index = self.checked(index, Type::Int)?;
                let value = self.checked(rhs, element)?;
                (Aggregate::IndexStore(array), vec![receiver, index, value])
            }
            Expression::Member(receiver, name) => {
                let receiver = self.expr(receiver)?;
                let (id, index, field) = self.field(&receiver, *name)?;
                if !field.mutable {
                    let mut error = semantic(name.1, "cannot assign to an immutable field");
                    error.related = Some(field.span);
                    return Err(error);
                }
                let value = self.checked(rhs, field.ty)?;
                (Aggregate::FieldStore(id, index), vec![receiver, value])
            }
            _ => unreachable!("parser checks assignment targets"),
        };
        Ok(Stmt::Drop(Expr {
            kind: ExprKind::Aggregate(op, args),
            ty: Type::Unit,
            span,
        }))
    }

    fn construct(
        &mut self,
        name: Name<'src>,
        fields: &[(Name<'src>, syntax::Expr<'src>)],
        span: Span,
    ) -> Result<Expr, Error> {
        if self.lookup(name.0).is_some() {
            return Err(semantic(
                name.1,
                "constructor type name is shadowed by a local binding",
            ));
        }
        let Some(&(Type::Record(id), _)) = self.nominals.get(name.0) else {
            return Err(semantic(name.1, "constructor requires a struct name"));
        };
        let lookup: HashMap<_, _> = self.types.layouts.records[id]
            .iter()
            .enumerate()
            .map(|(index, field)| (field.name.clone(), (index, field.ty)))
            .collect();
        let mut seen = HashMap::new();
        let mut order = Vec::new();
        let mut args = Vec::new();
        for (field, value) in fields {
            let &(index, ty) = lookup
                .get(field.0)
                .ok_or_else(|| semantic(field.1, format!("unknown field '{}'", field.0)))?;
            if let Some(previous) = seen.insert(index, field.1) {
                return Err(duplicate(*field, previous));
            }
            order.push(index);
            args.push(self.checked(value, ty)?);
        }
        if seen.len() != lookup.len() {
            let missing = self.types.layouts.records[id]
                .iter()
                .enumerate()
                .find(|(index, _)| !seen.contains_key(index))
                .expect("missing field")
                .1;
            return Err(semantic(span, format!("missing field '{}'", missing.name)));
        }
        let constructor = self.types.layouts.constructors.len();
        self.types.layouts.constructors.push((id, order));
        Ok(Expr {
            kind: ExprKind::Aggregate(Aggregate::Record(constructor), args),
            ty: Type::Record(id),
            span,
        })
    }

    fn intrinsic(
        &mut self,
        name: &str,
        args: &[syntax::Expr<'src>],
        expected: Option<Type>,
        span: Span,
    ) -> Result<Option<Expr>, Error> {
        let arity = match name {
            "some" | "unwrap" | "is_null" | "len" | "pop" => 1,
            "push" => 2,
            _ => return Ok(None),
        };
        if args.len() != arity {
            return Err(semantic(
                span,
                format!("{name} expects {arity} argument(s)"),
            ));
        }
        let (op, ty, values) = match name {
            "some" => {
                let context = expected.and_then(|ty| match self.types.layouts.shape(ty) {
                    Some(Shape::Optional(inner)) => Some(inner),
                    _ => None,
                });
                let arg = match context {
                    Some(inner) => self.checked(&args[0], inner)?,
                    None => self.expr(&args[0])?,
                };
                let optional = intern(self.types, Shape::Optional(arg.ty), span)?;
                (Aggregate::Wrap(optional), optional, vec![arg])
            }
            "unwrap" | "is_null" => {
                let arg = self.expr(&args[0])?;
                let inner = self.optional_type(&arg)?;
                if name == "unwrap" {
                    (Aggregate::Unwrap(arg.ty), inner, vec![arg])
                } else {
                    (Aggregate::IsNull(arg.ty), Type::Bool, vec![arg])
                }
            }
            _ => {
                let arg = self.expr(&args[0])?;
                let (array, element) = self.array_type(&arg)?;
                match name {
                    "len" => (Aggregate::Len(array), Type::Int, vec![arg]),
                    "pop" => {
                        let optional = intern(self.types, Shape::Optional(element), span)?;
                        (Aggregate::Pop(array, optional), optional, vec![arg])
                    }
                    "push" => {
                        let value = self.checked(&args[1], element)?;
                        (Aggregate::Push(array), Type::Unit, vec![arg, value])
                    }
                    _ => unreachable!("arity table filters intrinsics"),
                }
            }
        };
        Ok(Some(Expr {
            kind: ExprKind::Aggregate(op, values),
            ty,
            span,
        }))
    }

    fn expr(&mut self, ast: &syntax::Expr<'src>) -> Result<Expr, Error> {
        self.expected(ast, None)
    }

    fn aggregate_expr(
        &mut self,
        ast: &syntax::Expr<'src>,
        expected: Option<Type>,
    ) -> Result<Expr, Error> {
        let span = ast.span;
        let (kind, ty) = match &ast.kind {
            Expression::Null => {
                let ty = expected
                    .filter(|&ty| matches!(self.types.layouts.shape(ty), Some(Shape::Optional(_))))
                    .ok_or_else(|| semantic(span, "null requires an expected optional type"))?;
                (ExprKind::Aggregate(Aggregate::Null(ty), vec![]), ty)
            }
            Expression::Array(items) => {
                let mut element = match expected.and_then(|ty| self.types.layouts.shape(ty)) {
                    Some(Shape::Array(ty)) => Some(ty),
                    _ => None,
                };
                let mut values = Vec::new();
                for item in items {
                    let value = self.expected(item, element)?;
                    if let Some(ty) = element {
                        self.require(value.ty, ty, value.span)?;
                    }
                    element = Some(value.ty);
                    values.push(value);
                }
                let element = element
                    .ok_or_else(|| semantic(span, "empty array requires an expected array type"))?;
                let ty = intern(self.types, Shape::Array(element), span)?;
                (
                    ExprKind::Aggregate(Aggregate::Array(ty, values.len()), values),
                    ty,
                )
            }
            Expression::Index(receiver, index) => {
                let receiver = self.expr(receiver)?;
                let (array, element) = self.array_type(&receiver)?;
                let index = self.checked(index, Type::Int)?;
                (
                    ExprKind::Aggregate(Aggregate::Index(array), vec![receiver, index]),
                    element,
                )
            }
            Expression::Member(receiver, name) => {
                if let Expression::Local(base) = receiver.kind
                    && self.lookup(base.0).is_none()
                    && let Some(&(Type::Enum(id), _)) = self.nominals.get(base.0)
                {
                    let variant = self.types.layouts.enums[id]
                        .iter()
                        .position(|variant| variant == name.0)
                        .ok_or_else(|| {
                            semantic(name.1, format!("unknown enum variant '{}'", name.0))
                        })?;
                    (
                        ExprKind::Aggregate(Aggregate::Variant(id, variant), vec![]),
                        Type::Enum(id),
                    )
                } else {
                    let receiver = self.expr(receiver)?;
                    let (id, index, field) = self.field(&receiver, *name)?;
                    (
                        ExprKind::Aggregate(Aggregate::Field(id, index), vec![receiver]),
                        field.ty,
                    )
                }
            }
            Expression::New(name, fields) => return self.construct(*name, fields, span),
            _ => unreachable!("only aggregate syntax is routed here"),
        };
        Ok(Expr { kind, ty, span })
    }

    fn expected(
        &mut self,
        ast: &syntax::Expr<'src>,
        expected: Option<Type>,
    ) -> Result<Expr, Error> {
        let span = ast.span;
        let constant = |value: Constant| Expr {
            ty: value.ty(),
            kind: ExprKind::Constant(value),
            span,
        };
        let (kind, ty) = match &ast.kind {
            Expression::Null
            | Expression::Array(_)
            | Expression::Index(..)
            | Expression::Member(..)
            | Expression::New(..) => return self.aggregate_expr(ast, expected),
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
                if let Some(result) = self.intrinsic(name.0, args, expected, span)? {
                    return Ok(result);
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
                        return Err(semantic(
                            arg.span,
                            "print expects Int, another numeric type, Bool or String",
                        ));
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
                        self.require(arg.ty, ty, arg.span)?;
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
            Expression::Binary(Op::Coalesce, left, right) => {
                let left = self.expr(left)?;
                let result = self.optional_type(&left)?;
                let right = self.checked(right, result)?;
                (ExprKind::Coalesce(Box::new(left), Box::new(right)), result)
            }
            Expression::Binary(op, left, right) => {
                let context = expected.filter(|ty| {
                    ty.numeric() && matches!(op, Op::Add | Op::Sub | Op::Mul | Op::Div)
                });
                let left = self.expected(left, context)?;
                let right = self.expected(right, context)?;
                self.require(right.ty, left.ty, right.span)?;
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
