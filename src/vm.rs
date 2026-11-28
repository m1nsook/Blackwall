use std::{io::Write, mem::size_of, rc::Rc};

use crate::{
    Category, Error, Program, Span,
    bytecode::{Code, Instruction, Module},
    hir::{Constant, Operator},
    numeric::{Number, Outcome},
    syntax::{Op, Type},
};

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub instructions: usize,
    pub call_frames: usize,
    pub operands: usize,
    /// Cumulative bytes charged for local slots and generated string storage per invocation.
    pub allocation_bytes: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            instructions: 1_000_000,
            call_frames: 128,
            operands: 65_536,
            allocation_bytes: 64 * 1024 * 1024,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Ready,
    Running,
    Faulted,
    Closed,
}

#[derive(Debug)]
pub struct Frame {
    pub function: String,
    pub span: Span,
}

pub struct Runtime<'p> {
    program: &'p Program,
    limits: Limits,
    state: State,
}

impl<'p> Runtime<'p> {
    pub fn new(program: &'p Program, limits: Limits) -> Self {
        Self {
            program,
            limits,
            state: State::Ready,
        }
    }

    pub fn state(&self) -> State {
        self.state
    }

    pub fn close(&mut self) {
        self.state = State::Closed;
    }

    /// Invokes main on a fresh stack. Exclusive borrowing prevents safe reentrant calls.
    pub fn invoke(&mut self, output: &mut impl Write) -> Result<(), Error> {
        if self.state != State::Ready {
            return Err(Error::new(
                Category::Internal,
                Span::default(),
                "runtime is not ready",
            ));
        }
        // Leave a faulted runtime if a host writer unwinds and its caller catches the panic.
        self.state = State::Running;
        let state = ResetState(&mut self.state);
        let result = Execution {
            module: &self.program.0,
            limits: self.limits,
            stack: Vec::new(),
            frames: Vec::new(),
            output,
        }
        .run();
        drop(state);
        if !matches!(&result, Err(error) if error.category == Category::Internal) {
            self.state = State::Ready;
        }
        result
    }
}

struct ResetState<'a>(&'a mut State);

impl Drop for ResetState<'_> {
    fn drop(&mut self) {
        *self.0 = State::Faulted;
    }
}

#[derive(Clone)]
enum Value<'p> {
    Numeric(Number),
    Bool(bool),
    Literal(&'p str),
    String(Rc<String>),
    Unit,
}

impl<'p> From<&'p Constant> for Value<'p> {
    fn from(constant: &'p Constant) -> Self {
        match constant {
            Constant::Numeric(value) => Self::Numeric(*value),
            Constant::Bool(value) => Self::Bool(*value),
            Constant::String(value) => Self::Literal(value),
            Constant::Unit => Self::Unit,
        }
    }
}

impl Value<'_> {
    fn text(&self) -> Result<&str, Failure> {
        match self {
            Self::Literal(text) => Ok(text),
            Self::String(text) => Ok(text),
            _ => Err(Failure::Internal),
        }
    }
}

struct Activation<'p> {
    function: usize,
    pc: usize,
    base: usize,
    locals: Vec<Option<Value<'p>>>,
    span: Span,
}

enum Failure {
    Trap(&'static str),
    Host(std::io::Error),
    Internal,
}

const ALLOCATION_LIMIT: Failure = Failure::Trap("guest allocation budget exhausted");

struct Execution<'p, 'o, W> {
    module: &'p Module,
    limits: Limits,
    stack: Vec<Value<'p>>,
    frames: Vec<Activation<'p>>,
    output: &'o mut W,
}

impl<'p, W: Write> Execution<'p, '_, W> {
    fn run(mut self) -> Result<(), Error> {
        let entry_span = self
            .module
            .functions
            .get(self.module.entry)
            .map_or(Span::default(), |f| f.signature.span);
        self.call(self.module.entry, entry_span)
            .map_err(|failure| self.error(entry_span, failure))?;
        loop {
            let frame = self.frames.last_mut().expect("an invocation has a frame");
            let span = frame.span;
            let &Instruction(op, span) = self
                .module
                .functions
                .get(frame.function)
                .and_then(|function| function.code.get(frame.pc))
                .ok_or_else(|| self.error(span, Failure::Internal))?;
            let frame = self.frames.last_mut().expect("an invocation has a frame");
            frame.span = span;
            frame.pc += 1;
            self.limits.instructions =
                self.limits.instructions.checked_sub(1).ok_or_else(|| {
                    self.error(span, Failure::Trap("instruction budget exhausted"))
                })?;
            if self
                .step(op, span)
                .map_err(|failure| self.error(span, failure))?
            {
                return Ok(());
            }
        }
    }

    fn error(&self, span: Span, failure: Failure) -> Error {
        let mut error = match failure {
            Failure::Trap(message) => Error::new(Category::Trap, span, message),
            Failure::Host(error) => {
                Error::new(Category::Host, span, format!("output failed: {error}"))
            }
            Failure::Internal => Error::new(Category::Internal, span, "invalid VM state"),
        };
        error.frames = self
            .frames
            .iter()
            .rev()
            .filter_map(|frame| {
                Some(Frame {
                    function: self
                        .module
                        .functions
                        .get(frame.function)?
                        .signature
                        .name
                        .clone(),
                    span: frame.span,
                })
            })
            .collect();
        error
    }

    fn frame(&mut self) -> Result<&mut Activation<'p>, Failure> {
        self.frames.last_mut().ok_or(Failure::Internal)
    }

    fn charge(&mut self, bytes: usize) -> Result<(), Failure> {
        self.limits.allocation_bytes = self
            .limits
            .allocation_bytes
            .checked_sub(bytes)
            .ok_or(ALLOCATION_LIMIT)?;
        Ok(())
    }

    fn pop(&mut self) -> Result<Value<'p>, Failure> {
        let base = self.frame()?.base;
        if self.stack.len() <= base {
            return Err(Failure::Internal);
        }
        self.stack.pop().ok_or(Failure::Internal)
    }

    fn push(&mut self, value: Value<'p>) -> Result<(), Failure> {
        if self.stack.len() >= self.limits.operands {
            return Err(Failure::Trap("operand stack limit exceeded"));
        }
        self.stack.try_reserve(1).map_err(|_| ALLOCATION_LIMIT)?;
        self.stack.push(value);
        Ok(())
    }

    fn call(&mut self, id: usize, span: Span) -> Result<(), Failure> {
        if self.frames.len() >= self.limits.call_frames {
            return Err(Failure::Trap("call frame limit exceeded"));
        }
        let target = self.module.functions.get(id).ok_or(Failure::Internal)?;
        let argc = target.signature.params.len();
        let local_count = target.locals.len();
        let base = self
            .stack
            .len()
            .checked_sub(argc)
            .ok_or(Failure::Internal)?;
        if self.frames.last().is_some_and(|caller| caller.base > base) || local_count < argc {
            return Err(Failure::Internal);
        }
        self.charge(
            local_count
                .checked_mul(size_of::<Option<Value<'_>>>())
                .ok_or(ALLOCATION_LIMIT)?,
        )?;
        let mut locals = Vec::new();
        locals
            .try_reserve_exact(local_count)
            .map_err(|_| ALLOCATION_LIMIT)?;
        locals.extend(self.stack.drain(base..).map(Some));
        locals.resize(local_count, None);
        self.frames.try_reserve(1).map_err(|_| ALLOCATION_LIMIT)?;
        self.frames.push(Activation {
            function: id,
            pc: 0,
            base,
            locals,
            span,
        });
        Ok(())
    }

    fn step(&mut self, op: Code, span: Span) -> Result<bool, Failure> {
        match op {
            Code::Constant(id) => self.push(
                self.module
                    .constants
                    .get(id)
                    .ok_or(Failure::Internal)?
                    .into(),
            )?,
            Code::Load(slot) => {
                let value = self
                    .frame()?
                    .locals
                    .get(slot)
                    .and_then(Option::as_ref)
                    .ok_or(Failure::Internal)?
                    .clone();
                self.push(value)?;
            }
            Code::Store(slot) => {
                let value = self.pop()?;
                *self
                    .frame()?
                    .locals
                    .get_mut(slot)
                    .ok_or(Failure::Internal)? = Some(value);
            }
            Code::Drop => {
                self.pop()?;
            }
            Code::Apply(operator) => {
                let right = self.pop()?;
                let value = match operator.0 {
                    Op::Neg => match right {
                        Value::Numeric(value) => {
                            Value::Numeric(value.negate().ok_or(Failure::Trap("numeric overflow"))?)
                        }
                        _ => return Err(Failure::Internal),
                    },
                    Op::Not => match right {
                        Value::Bool(value) => Value::Bool(!value),
                        _ => return Err(Failure::Internal),
                    },
                    _ => {
                        let left = self.pop()?;
                        self.binary(operator, left, right)?
                    }
                };
                self.push(value)?;
            }
            Code::Jump(target) => self.frame()?.pc = target,
            Code::Branch { when, target } => match self.pop()? {
                Value::Bool(value) => {
                    if value == when {
                        self.frame()?.pc = target;
                    }
                }
                _ => return Err(Failure::Internal),
            },
            Code::Call(id) => self.call(id, span)?,
            Code::Convert(_, ty) => {
                let Value::Numeric(value) = self.pop()? else {
                    return Err(Failure::Internal);
                };
                self.push(Value::Numeric(value.convert(ty).ok_or(Failure::Trap(
                    "numeric conversion outside target range",
                ))?))?;
            }
            Code::Interpolate(count) => self.interpolate(count)?,
            Code::Print => {
                let result = match self.pop()? {
                    Value::Numeric(value) => writeln!(self.output, "{value}"),
                    Value::Bool(value) => writeln!(self.output, "{value}"),
                    value @ (Value::Literal(_) | Value::String(_)) => self
                        .output
                        .write_all(value.text()?.as_bytes())
                        .and_then(|()| self.output.write_all(b"\n")),
                    Value::Unit => return Err(Failure::Internal),
                };
                result.map_err(Failure::Host)?;
                self.push(Value::Unit)?;
            }
            Code::Return => {
                let result = self.pop()?;
                if self.stack.len() != self.frame()?.base {
                    return Err(Failure::Internal);
                }
                self.frames.pop();
                if self.frames.is_empty() {
                    return Ok(true);
                }
                self.push(result)?;
            }
        }
        Ok(false)
    }

    fn interpolate(&mut self, count: usize) -> Result<(), Failure> {
        let start = self
            .stack
            .len()
            .checked_sub(count)
            .ok_or(Failure::Internal)?;
        if start < self.frame()?.base {
            return Err(Failure::Internal);
        }

        let mut result = String::new();
        self.charge(size_of::<String>())?;
        for index in start..self.stack.len() {
            let value = self.stack[index].clone();
            let formatted;
            let text = match &value {
                Value::Numeric(value) => {
                    formatted = value.to_string();
                    &formatted
                }
                Value::Bool(true) => "true",
                Value::Bool(false) => "false",
                _ => value.text()?,
            };
            self.charge(text.len())?;
            let capacity = result.capacity();
            result
                .try_reserve(text.len())
                .map_err(|_| ALLOCATION_LIMIT)?;
            // Keep cumulative growth charges even if a later allocation traps.
            let growth = result.capacity() - capacity;
            self.charge(growth.saturating_sub(text.len()))?;
            result.push_str(text);
        }
        self.stack.truncate(start);
        self.push(Value::String(Rc::new(result)))
    }

    fn binary(
        &mut self,
        operator: Operator,
        left: Value<'p>,
        right: Value<'p>,
    ) -> Result<Value<'p>, Failure> {
        use Op::*;
        match (operator, left, right) {
            (Operator(op, _), Value::Numeric(left), Value::Numeric(right)) => {
                match left.binary(op, right).map_err(Failure::Trap)? {
                    Outcome::Value(value) => Ok(Value::Numeric(value)),
                    Outcome::Comparison(value) => Ok(Value::Bool(value)),
                }
            }
            (Operator(op @ (Eq | Ne), Type::Bool), Value::Bool(left), Value::Bool(right)) => {
                Ok(Value::Bool((left == right) == (op == Eq)))
            }
            (Operator(op @ (Eq | Ne), Type::String), left, right) => {
                Ok(Value::Bool((left.text()? == right.text()?) == (op == Eq)))
            }
            (Operator(Add, Type::String), left, right) => {
                let (left, right) = (left.text()?, right.text()?);
                let len = left
                    .len()
                    .checked_add(right.len())
                    .ok_or(ALLOCATION_LIMIT)?;
                // Account for the string object even when the payload is empty.
                self.charge(
                    len.checked_add(size_of::<String>())
                        .ok_or(ALLOCATION_LIMIT)?,
                )?;
                let mut result = String::new();
                result
                    .try_reserve_exact(len)
                    .map_err(|_| ALLOCATION_LIMIT)?;
                result.push_str(left);
                result.push_str(right);
                Ok(Value::String(Rc::new(result)))
            }
            _ => Err(Failure::Internal),
        }
    }
}
