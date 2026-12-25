use std::{collections::HashMap, sync::Arc};

use crate::{
    Primitive, Type, TypeDetails,
    ast::{BinOp, UntypedExpr},
    diagnostic::Diagnostic,
    parser::{Program, Statement, TypeConstructor, TypeStatement},
    src_span::SrcSpan,
};

#[derive(Debug, Clone)]
pub(crate) struct TypedProgram {}

#[derive(Debug)]
struct Types {
    table: HashMap<String, Arc<Type>>,
    next_type_variable: usize,
}

impl Types {
    fn new() -> Self {
        let mut table = HashMap::new();
        table.insert(
            "number".to_string(),
            Arc::new(Type::primitive(Primitive::Number)),
        );
        table.insert(
            "string".to_string(),
            Arc::new(Type::primitive(Primitive::String)),
        );
        table.insert(
            "bool".to_string(),
            Arc::new(Type::primitive(Primitive::Bool)),
        );
        table.insert(
            "datetime".to_string(),
            Arc::new(Type::primitive(Primitive::DateTime)),
        );

        Self {
            table,
            next_type_variable: 1,
        }
    }

    fn number(&self) -> Arc<Type> {
        self.table
            .get("number")
            .expect("primitive type number should be in table")
            .clone()
    }

    fn type_variable(&mut self) -> Type {
        let ty = Type::variable(self.next_type_variable);
        self.next_type_variable += 1;
        ty
    }
}

pub(crate) fn typecheck(source: &str, program: Program) -> Result<TypedProgram, Diagnostic> {
    let mut types = Types::new();

    let mut env = HashMap::new();

    for stmt in program.statements {
        match stmt {
            Statement::Type(ty) => match ty {
                TypeStatement::Single(TypeConstructor { name, .. })
                | TypeStatement::Variadic((name, _))
                | TypeStatement::InlineVariadic((name, _)) => {
                    let name = name.lexeme(source).to_string();
                    types.table.insert(name, todo!());
                }
            },
            Statement::Assignment(assignment) => {
                let ty = infer(source, &mut types, &env, assignment.value)?;
                env.insert(assignment.variable.clone(), ty);
            }
            _ => todo!(),
        }
    }

    eprintln!("types: {types:?}");
    eprintln!("env: {env:?}");

    Ok(TypedProgram {})
}

fn infer(
    source: &str,
    types: &mut Types,
    env: &HashMap<String, Type>,
    expr: UntypedExpr,
) -> Result<Type, Diagnostic> {
    match expr {
        UntypedExpr::Number { .. } => Ok(Type::primitive(Primitive::Number)),
        UntypedExpr::String { .. } => Ok(Type::primitive(Primitive::String)),
        UntypedExpr::Bool { .. } => Ok(Type::primitive(Primitive::Bool)),
        UntypedExpr::BinOp {
            location,
            operator,
            left,
            right,
        } => {
            let operator_type = match operator {
                BinOp::Plus => Type::function(
                    types.number(),
                    Arc::new(Type::function(types.number(), types.number())),
                ),
                BinOp::Minus => todo!(),
                BinOp::Times => todo!(),
                BinOp::Divide => todo!(),
            };

            let left_type = infer(source, types, env, *left)?;
            let right_type = infer(source, types, env, *right)?;
            let result_type = types.type_variable();

            let projected = Type::function(
                Arc::new(left_type),
                Arc::new(Type::function(Arc::new(right_type), Arc::new(result_type))),
            );

            let substitutions = unify(location, projected, operator_type)?;
            Ok(todo!())
        }
        UntypedExpr::UnaryOp {
            location: _location,
            operator: _operator,
            right: _right,
        } => todo!(),
        UntypedExpr::Variable { location } => {
            let name = location.lexeme(source);
            match env.get(&name.to_string()) {
                // TODO: avoid a clone here, maybe with an Arc<Type>
                Some(ty) => Ok(ty.clone()),
                None => Err(Diagnostic::undefined_variable(location)),
            }
        }
    }
}

type Substitutions = HashMap<String, Type>;

fn unify(location: SrcSpan, a: Type, b: Type) -> Result<Substitutions, Diagnostic> {
    match (&a.details, &b.details) {
        (TypeDetails::Variable(_), _) => {
            if occurs(&a, &b) {
                Err(Diagnostic::recursive_type(location))
            } else {
                let mut substitutions = Substitutions::new();
                substitutions.insert(a.name, b);
                Ok(substitutions)
            }
        }
        _ => todo!(),
    }
}

fn occurs(a: &Type, b: &Type) -> bool {
    todo!()
}

#[cfg(test)]
mod tests {
    use crate::{parser::parse, scanner::scan};

    use super::*;

    #[test]
    fn basic_assignment() {
        let source = "let x = 1;";
        let program = parse(source, scan(source)).unwrap();
        let typed = typecheck(source, program);
        eprintln!("result: {typed:?}");
        panic!("fake failure");
    }

    #[test]
    fn assignment_to_variable() {
        let source = "let x = 1; let y = x;";
        let program = parse(source, scan(source)).unwrap();
        let typed = typecheck(source, program);
        eprintln!("result: {typed:?}");
        panic!("fake failure");
    }
}
