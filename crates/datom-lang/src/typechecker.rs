use std::collections::HashMap;

use crate::{
    Primitive, Type,
    ast::UntypedExpr,
    diagnostics::Diagnostics,
    error::CompileError,
    parser::{Statement, TypeConstructor, TypeStatement},
};

#[derive(Debug, Clone)]
pub(crate) struct TypedProgram {}

pub(crate) fn typecheck(
    source: &str,
    diagnostics: &Diagnostics,
    program: Statement,
) -> Result<TypedProgram, CompileError> {
    let mut types = HashMap::new();
    types.insert("number".to_string(), Type::primitive(Primitive::Number));
    types.insert("string".to_string(), Type::primitive(Primitive::String));
    types.insert("bool".to_string(), Type::primitive(Primitive::Bool));
    types.insert("datetime".to_string(), Type::primitive(Primitive::DateTime));

    let mut env = HashMap::new();

    if let Statement::Block(statements) = program {
        for stmt in statements {
            match stmt {
                Statement::Type(ty) => match ty {
                    TypeStatement::Single(TypeConstructor { name, .. })
                    | TypeStatement::Variadic((name, _))
                    | TypeStatement::InlineVariadic((name, _)) => {
                        let name = name.lexeme(source).to_string();
                        types.insert(name, todo!());
                    }
                },
                Statement::Assignment(assignment) => {
                    let ty = type_of_expr(source, assignment.value)?;
                    env.insert(assignment.variable.clone(), ty);
                }
                _ => todo!(),
            }
        }
    }

    eprintln!("types: {types:?}");
    eprintln!("env: {env:?}");

    Ok(TypedProgram {})
}

fn type_of_expr(source: &str, expr: UntypedExpr) -> Result<Type, CompileError> {
    match expr {
        UntypedExpr::Number { .. } => Ok(Type::primitive(Primitive::Number)),
        UntypedExpr::String { .. } => Ok(Type::primitive(Primitive::String)),
        UntypedExpr::Bool { .. } => Ok(Type::primitive(Primitive::Bool)),
        UntypedExpr::BinOp {
            location,
            operator,
            left,
            right,
        } => todo!(),
        UntypedExpr::UnaryOp {
            location,
            operator,
            right,
        } => todo!(),
        UntypedExpr::Variable { location } => todo!(),
    }
}

#[cfg(test)]
mod tests {
    use crate::{parser::parse, scanner::scan};

    use super::*;

    #[test]
    fn basic_assignment() {
        let source = "let x = 1;";
        let diagnostics = Diagnostics::new();
        let program = parse(source, &diagnostics, scan(source, &diagnostics)).unwrap();
        let typed = typecheck(source, &diagnostics, program);
        assert!(false);
        eprintln!("result: {typed:?}");
    }
}
