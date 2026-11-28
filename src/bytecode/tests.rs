use super::*;

fn module(code: Vec<Code>) -> Module {
    Module {
        entry: 0,
        constants: vec![
            Constant::Unit,
            Constant::Bool(true),
            Constant::Numeric(crate::numeric::Number::Integer(Type::Int, 42)),
        ],
        functions: vec![Function {
            signature: Signature {
                name: "main".into(),
                span: Span::default(),
                params: vec![],
                result: Type::Unit,
            },
            locals: vec![Type::Int],
            code: code
                .into_iter()
                .enumerate()
                .map(|(start, code)| {
                    Instruction(
                        code,
                        Span {
                            start,
                            end: start + 1,
                        },
                    )
                })
                .collect(),
        }],
    }
}

fn rejects(code: Vec<Code>, message: &str) -> Error {
    let error = verify(&module(code)).unwrap_err();
    assert_eq!(error.category, Category::Internal);
    assert!(error.message.contains(message), "{error}");
    error
}

#[test]
fn structural_operands_are_checked_even_after_return() {
    for invalid in [
        Code::Constant(3),
        Code::Load(1),
        Code::Store(1),
        Code::Jump(100),
        Code::Branch {
            when: true,
            target: 100,
        },
        Code::Call(1),
        Code::Apply(Operator(Op::Add, Type::Bool)),
        Code::Apply(Operator(Op::And, Type::Bool)),
    ] {
        let error = rejects(
            vec![Code::Constant(0), Code::Return, invalid],
            "invalid bytecode operand",
        );
        assert_eq!(error.span, Span { start: 2, end: 3 });
    }
}

#[test]
fn validates_entry_signatures_and_locals() {
    let mut test = module(vec![Code::Constant(0), Code::Return]);
    test.entry = 1;
    assert!(verify(&test).unwrap_err().message.contains("entry"));
    test.entry = 0;
    test.functions[0].signature.params.push(Type::Int);
    assert!(verify(&test).unwrap_err().message.contains("entry"));
    test.entry = 1;
    test.functions.push(
        module(vec![Code::Constant(0), Code::Return])
            .functions
            .remove(0),
    );
    assert!(verify(&test).is_ok());
    test.functions[0].signature.params[0] = Type::Bool;
    assert!(verify(&test).unwrap_err().message.contains("layout"));
}

#[test]
fn validates_stack_effects_and_termination() {
    rejects(vec![Code::Drop], "underflow");
    rejects(
        vec![Code::Constant(0), Code::Print],
        "invalid bytecode print",
    );
    rejects(vec![Code::Constant(2), Code::Return], "type or height");
    rejects(
        vec![Code::Constant(0), Code::Constant(0), Code::Return],
        "extra bytecode return operands",
    );
    rejects(
        vec![Code::Constant(2), Code::Apply(Operator(Op::Add, Type::Int))],
        "type or height",
    );
    rejects(vec![Code::Constant(1), Code::Store(0)], "type or height");
    rejects(
        vec![
            Code::Constant(2),
            Code::Branch {
                when: true,
                target: 0,
            },
        ],
        "branch falls off",
    );
    rejects(
        vec![
            Code::Constant(2),
            Code::Branch {
                when: true,
                target: 0,
            },
            Code::Jump(0),
        ],
        "type or height",
    );
    rejects(vec![Code::Constant(0)], "falls off");
    assert!(verify(&module(vec![Code::Jump(0)])).is_ok());
}

#[test]
fn calls_check_parameter_order() {
    let mut test = module(vec![
        Code::Constant(1),
        Code::Constant(2),
        Code::Call(1),
        Code::Return,
    ]);
    let mut other = module(vec![
        Code::Load(0),
        Code::Drop,
        Code::Constant(0),
        Code::Return,
    ])
    .functions
    .remove(0);
    other.signature.params = vec![Type::Bool, Type::Int];
    other.locals = other.signature.params.clone();
    test.functions.push(other);
    assert!(verify(&test).is_ok());
    test.functions[0].code.swap(0, 1);
    assert!(
        verify(&test)
            .unwrap_err()
            .message
            .contains("type or height")
    );
}

#[test]
fn joins_check_stack_shape_and_type() {
    use Code::*;
    for different in [Constant(2), Jump(5)] {
        rejects(
            vec![
                Constant(1),
                Branch {
                    when: true,
                    target: 4,
                },
                Constant(1),
                Jump(5),
                different,
                Drop,
                Constant(0),
                Return,
            ],
            "incompatible bytecode stacks",
        );
    }
}

#[test]
fn revisits_join_when_definite_initialization_weakens() {
    use Code::*;
    // The first path initializes slot zero and reaches the join before the
    // second path. The second path must invalidate the earlier load proof.
    rejects(
        vec![
            Constant(1),
            Branch {
                when: true,
                target: 5,
            },
            Constant(2),
            Store(0),
            Jump(8),
            Jump(6),
            Jump(7),
            Jump(8),
            Load(0),
            Drop,
            Constant(0),
            Return,
        ],
        "uninitialized local",
    );
}

#[test]
fn verifier_work_is_bounded() {
    let test = module(vec![Code::Jump(0)]);
    let error = verify_function(&test, &test.functions[0], &mut 1).unwrap_err();
    assert_eq!(error.category, Category::Semantic);
    assert!(error.message.contains("verification limit"));
}

#[test]
fn numeric_constants_and_conversions_are_verified() {
    use crate::numeric::Number;

    for value in [
        Number::Integer(Type::Int8, 128),
        Number::Double(f64::INFINITY),
    ] {
        let mut test = module(vec![Code::Constant(0), Code::Return]);
        test.constants.push(Constant::Numeric(value));
        assert!(
            verify(&test)
                .unwrap_err()
                .message
                .contains("numeric bytecode constant")
        );
    }

    rejects(
        vec![
            Code::Constant(0),
            Code::Return,
            Code::Convert(Type::Bool, Type::Int),
        ],
        "invalid bytecode operand",
    );
    rejects(
        vec![Code::Constant(2), Code::Convert(Type::Int8, Type::Float)],
        "type or height",
    );
}
