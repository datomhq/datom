use std::collections::HashMap;

use crate::{
    Primitive, Type,
    ast::UntypedExpr,
    diagnostics::Diagnostics,
    error::{CompileError, TypecheckError},
    parser::{Program, Statement, TypeConstructor, TypeStatement},
};

#[derive(Debug, Clone)]
pub(crate) struct TypedProgram {}

pub(crate) fn typecheck(
    source: &str,
    diagnostics: &Diagnostics,
    program: Program,
) -> Result<TypedProgram, CompileError> {
    let mut types = HashMap::new();
    types.insert("number".to_string(), Type::primitive(Primitive::Number));
    types.insert("string".to_string(), Type::primitive(Primitive::String));
    types.insert("bool".to_string(), Type::primitive(Primitive::Bool));
    types.insert("datetime".to_string(), Type::primitive(Primitive::DateTime));

    let mut env = HashMap::new();

    for stmt in program.statements {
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
                let ty = type_of_expr(source, diagnostics, &env, assignment.value)?;
                env.insert(assignment.variable.clone(), ty);
            }
            _ => todo!(),
        }
    }

    eprintln!("types: {types:?}");
    eprintln!("env: {env:?}");

    Ok(TypedProgram {})
}

fn type_of_expr(
    source: &str,
    diagnostics: &Diagnostics,
    env: &HashMap<String, Type>,
    expr: UntypedExpr,
) -> Result<Type, CompileError> {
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
        UntypedExpr::Variable { location } => {
            let name = location.lexeme(source);
            match env.get(&name.to_string()) {
                // TODO: avoid a clone here, maybe with an Arc<Type>
                Some(ty) => Ok(ty.clone()),
                None => {
                    diagnostics.error(
                        format!("Undefined variable '{name}'"),
                        location.start(),
                        location.end(),
                    );
                    Err(CompileError::Typecheck(TypecheckError::UndefinedVariable(
                        name.to_string(),
                    )))
                }
            }
        }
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
        eprintln!("result: {typed:?}");
        panic!("fake failure");
    }

    #[test]
    fn assignment_to_variable() {
        let source = "let x = 1; let y = x;";
        let diagnostics = Diagnostics::new();
        let program = parse(source, &diagnostics, scan(source, &diagnostics)).unwrap();
        let typed = typecheck(source, &diagnostics, program);
        eprintln!("result: {typed:?}");
        panic!("fake failure");
    }
}
