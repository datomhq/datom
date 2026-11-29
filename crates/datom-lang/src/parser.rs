use std::iter::Peekable;

use crate::{
    Collection, Primitive,
    ast::{BinOp, NumberLiteral, UnaryOp, UntypedAssignment, UntypedExpr},
    diagnostics::Diagnostics,
    error::{CompileError, ParseError},
    scanner::{Keyword, Token, TokenKind},
};

//#[derive(Debug, PartialEq, Eq, Clone)]
//pub(crate) struct Program {
//pub statements: Vec<Statement>,
//}

#[derive(Debug, PartialEq, Eq, Clone)]
pub(crate) enum Statement {
    Block(Vec<Statement>),
    Type(TypeStatement),
    Assignment(UntypedAssignment),
    Expr(UntypedExpr),
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub(crate) struct TypeConstructor {
    pub name: Token,
    pub fields: TypeFields,
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub(crate) enum TypeStatement {
    Single(TypeConstructor),
    // variadic carries both the name of the type, plus 1+ named variants
    Variadic((Token, Vec<TypeConstructor>)),
    InlineVariadic((Token, Vec<TypeName>)),
}

pub(crate) type TypeFields = Vec<TypeField>;

#[derive(Debug, PartialEq, Eq, Clone)]
pub(crate) struct TypeField {
    name: Token,
    ty: TypeName,
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub(crate) enum TypeName {
    /// Non-generic type names like identifiers and primitives.
    Concrete(Token),

    /// Generic type names, currently just collections.
    Generic {
        collection: Token,
        over: Box<TypeName>,
    },
}

pub(crate) type Generic = TypeName;

/// Every token kind that may begin a type name.
const TYPE_NAME_KINDS: &[TokenKind] = &[
    // user-named type
    TokenKind::Identifier,
    // primitives
    TokenKind::Keyword(Keyword::Primitive(Primitive::Bool)),
    TokenKind::Keyword(Keyword::Primitive(Primitive::DateTime)),
    TokenKind::Keyword(Keyword::Primitive(Primitive::Number)),
    TokenKind::Keyword(Keyword::Primitive(Primitive::String)),
    // collections
    TokenKind::Keyword(Keyword::Collection(Collection::List)),
    TokenKind::Keyword(Keyword::Collection(Collection::Map)),
    TokenKind::Keyword(Keyword::Collection(Collection::Set)),
];

/// Every token kind that may be a primary expression.
const PRIMARY_KINDS: &[TokenKind] = &[
    TokenKind::Number,
    TokenKind::String,
    TokenKind::Keyword(Keyword::True),
    TokenKind::Keyword(Keyword::False),
    TokenKind::Identifier,
];

pub(crate) fn parse(
    source: &str,
    diagnostics: &Diagnostics,
    tokens: impl Iterator<Item = Result<Token, CompileError>>,
) -> Result<Statement, CompileError> {
    Parser::new(source, diagnostics, tokens).parse()
}

struct Parser<'s, 'd, T>
where
    T: Iterator<Item = Result<Token, CompileError>>,
{
    source: &'s str,
    tokens: Peekable<T>,
    diag: &'d Diagnostics,
}

impl<'s, 'd, T> Parser<'s, 'd, T>
where
    T: Iterator<Item = Result<Token, CompileError>>,
{
    fn new(source: &'s str, diagnostics: &'d Diagnostics, tokens: T) -> Self {
        Self {
            source,
            tokens: tokens.peekable(),
            diag: diagnostics,
        }
    }

    fn parse(&mut self) -> Result<Statement, CompileError> {
        self.program()
    }

    // MARK: - Recursive descent productions

    fn program(&mut self) -> Result<Statement, CompileError> {
        let mut statements = Vec::new();

        while self.tokens.peek().is_some() {
            if self.is_next(&[TokenKind::Eof]) {
                self.advance_unchecked()?;
                break;
            }

            statements.push(self.statement()?);
        }

        Ok(Statement::Block(statements))
    }

    fn statement(&mut self) -> Result<Statement, CompileError> {
        if self.is_next(&[TokenKind::Keyword(Keyword::Type)]) {
            self.advance_unchecked()?;
            let stmt = self.type_statement()?;
            Ok(Statement::Type(stmt))
        } else if self.is_next(&[TokenKind::Keyword(Keyword::Let)]) {
            let stmt = self.assignment_statement()?;
            Ok(Statement::Assignment(stmt))
        } else {
            let expr = self.expr()?;
            let _semicolon = self.expect(TokenKind::Semicolon)?;
            Ok(Statement::Expr(expr))
        }
    }

    fn type_statement(&mut self) -> Result<TypeStatement, CompileError> {
        let ident = self.expect(TokenKind::Identifier)?;

        if self.is_next(&[TokenKind::LeftParen]) {
            let _left_paren = self.advance_unchecked()?;
            let fields = self.type_fields()?;
            let _right_paren = self.expect(TokenKind::RightParen)?;

            Ok(TypeStatement::Single(TypeConstructor {
                name: ident,
                fields,
            }))
        } else if self.is_next(&[TokenKind::LeftCurly]) {
            let _left_curly = self.advance_unchecked()?;

            let mut constructors = vec![self.type_constructor()?];

            while self.is_next(&[TokenKind::Comma]) {
                let _comma = self.advance_unchecked();

                if self.is_next(&[TokenKind::Identifier]) {
                    constructors.push(self.type_constructor()?);
                } else {
                    break;
                }
            }

            let _right_curly = self.expect(TokenKind::RightCurly)?;

            Ok(TypeStatement::Variadic((ident, constructors)))
        } else if self.is_next(&[TokenKind::Equals]) {
            let _equals = self.advance_unchecked()?;
            let mut tys = vec![self.type_name()?];

            while self.is_next(&[TokenKind::Bar]) {
                let _bar = self.advance_unchecked();
                tys.push(self.type_name()?);
            }

            let _semi = self.expect(TokenKind::Semicolon)?;
            Ok(TypeStatement::InlineVariadic((ident, tys)))
        } else {
            let actual = match self.tokens.next() {
                Some(token) => match token {
                    Ok(token) => Some(token.kind),
                    Err(_) => None,
                },
                None => None,
            };

            Err(
                ParseError::Expected(vec![TokenKind::LeftParen, TokenKind::LeftCurly], actual)
                    .into(),
            )
        }
    }

    fn type_name(&mut self) -> Result<TypeName, CompileError> {
        let type_name = self.expect_any(TYPE_NAME_KINDS)?;

        if matches!(type_name.kind, TokenKind::Keyword(Keyword::Collection(_))) {
            let generic = self.generic()?;

            Ok(TypeName::Generic {
                collection: type_name,
                over: Box::new(generic),
            })
        } else {
            Ok(TypeName::Concrete(type_name))
        }
    }

    fn generic(&mut self) -> Result<Generic, CompileError> {
        let _left_angle = self.expect(TokenKind::LeftAngle)?;
        let type_name = self.type_name()?;
        let _right_angle = self.expect(TokenKind::RightAngle)?;

        Ok(type_name)
    }

    fn type_constructor(&mut self) -> Result<TypeConstructor, CompileError> {
        let ident = self.expect(TokenKind::Identifier)?;
        let _left_paren = self.expect(TokenKind::LeftParen)?;
        let fields = self.type_fields()?;
        let _right_paren = self.expect(TokenKind::RightParen)?;

        Ok(TypeConstructor {
            name: ident,
            fields,
        })
    }

    fn type_fields(&mut self) -> Result<TypeFields, CompileError> {
        let mut fields = vec![self.type_field()?];

        while self.is_next(&[TokenKind::Comma]) {
            let _comma = self.advance_unchecked()?;

            if self.is_next(&[TokenKind::Identifier]) {
                fields.push(self.type_field()?);
            } else {
                break;
            }
        }

        Ok(fields)
    }

    fn type_field(&mut self) -> Result<TypeField, CompileError> {
        let name = self.expect(TokenKind::Identifier)?;
        let _colon = self.expect(TokenKind::Colon)?;
        let ty = self.type_name()?;

        Ok(TypeField { name, ty })
    }

    fn assignment_statement(&mut self) -> Result<UntypedAssignment, CompileError> {
        // the caller has already checked the let keyword comes next
        let let_keyword = self.advance_unchecked()?;
        let ident = self.expect(TokenKind::Identifier)?;
        let _equals = self.expect(TokenKind::Equals)?;
        let value = self.expr()?;
        let semi = self.expect(TokenKind::Semicolon)?;

        Ok(UntypedAssignment::new(
            let_keyword.location.merge(&semi.location),
            ident.lexeme(self.source).to_string(),
            value,
        ))
    }

    fn expr(&mut self) -> Result<UntypedExpr, CompileError> {
        self.term()
    }

    fn term(&mut self) -> Result<UntypedExpr, CompileError> {
        let mut expr = self.factor()?;

        while self.is_next(&[TokenKind::Minus, TokenKind::Plus]) {
            let operator_token = self.advance_unchecked()?;
            let right = self.factor()?;

            let operator = match operator_token.kind {
                TokenKind::Minus => BinOp::Minus,
                TokenKind::Plus => BinOp::Plus,

                // SAFETY: kind is checked by self.is_next above
                _ => unreachable!(),
            };

            expr = UntypedExpr::BinOp {
                location: expr.location().merge(right.location()),
                left: Box::new(expr),
                operator,
                right: Box::new(right),
            };
        }

        Ok(expr)
    }

    fn factor(&mut self) -> Result<UntypedExpr, CompileError> {
        let mut expr = self.unary()?;

        while self.is_next(&[TokenKind::Star, TokenKind::Slash]) {
            let operator_token = self.advance_unchecked()?;
            let right = self.unary()?;

            let operator = match operator_token.kind {
                TokenKind::Star => BinOp::Times,
                TokenKind::Slash => BinOp::Divide,

                // SAFETY: kind is checked by is_next above
                _ => unreachable!(),
            };

            expr = UntypedExpr::BinOp {
                location: expr.location().merge(right.location()),
                left: Box::new(expr),
                operator,
                right: Box::new(right),
            };
        }

        Ok(expr)
    }

    fn unary(&mut self) -> Result<UntypedExpr, CompileError> {
        if self.is_next(&[TokenKind::Bang, TokenKind::Minus]) {
            let operator_token = self.advance_unchecked()?;
            let right = self.unary()?;

            let operator = match operator_token.kind {
                TokenKind::Bang => UnaryOp::Not,
                TokenKind::Minus => UnaryOp::Negative,

                // SAFETY: kind checked by is_next above
                _ => unreachable!(),
            };

            return Ok(UntypedExpr::UnaryOp {
                location: operator_token.location.merge(right.location()),
                operator,
                right: Box::from(right),
            });
        }

        self.primary()
    }

    fn primary(&mut self) -> Result<UntypedExpr, CompileError> {
        let token = self.expect_any(PRIMARY_KINDS)?;

        let expr = match token.kind {
            TokenKind::Number => {
                let value = if let Some(value) = NumberLiteral::parse(token.lexeme(self.source)) {
                    value
                } else {
                    return Err(ParseError::InvalidNumber(token.location).into());
                };

                UntypedExpr::Number {
                    location: token.location,
                    value,
                }
            }
            TokenKind::String => UntypedExpr::String {
                location: token.location,
                value: String::from(token.lexeme(self.source)),
            },
            TokenKind::Keyword(Keyword::True | Keyword::False) => UntypedExpr::Bool {
                location: token.location,
                value: token.kind == TokenKind::Keyword(Keyword::True),
            },
            TokenKind::Identifier => UntypedExpr::Variable {
                location: token.location,
            },
            _ => return Err(ParseError::Unexpected(Some(token.kind)).into()),
        };

        Ok(expr)
    }

    // MARK: - Helpers

    fn is_next(&mut self, kinds: &[TokenKind]) -> bool {
        if let Some(Ok(token)) = self.tokens.peek() {
            for kind in kinds {
                if token.kind == *kind {
                    return true;
                }
            }
        }

        false
    }

    /// Advance the iterator, unwrapping the Option and returning the contained Result.
    /// Should only be called after peeking, such as with `is_next`.
    fn advance_unchecked(&mut self) -> Result<Token, CompileError> {
        self.tokens.next().unwrap()
    }

    /// Advance the iterator only if the peeked token matches the specified kind.
    fn advance_if(&mut self, kind: TokenKind) -> Result<Option<Token>, CompileError> {
        if self.is_next(&[kind]) {
            Ok(Some(self.advance_unchecked()?))
        } else {
            Ok(None)
        }
    }

    /// Advance the iterator and confirm the received token is of the expected kind. Returns
    /// a ParseError if the token is not the right kind.
    fn expect(&mut self, kind: TokenKind) -> Result<Token, CompileError> {
        if let Some(next_token) = self.tokens.next() {
            let next_token = next_token?;

            if next_token.kind == kind {
                Ok(next_token)
            } else {
                Err(ParseError::Expected(vec![kind], Some(next_token.kind)).into())
            }
        } else {
            Err(ParseError::Expected(vec![kind], Some(TokenKind::Eof)).into())
        }
    }

    fn expect_any(&mut self, kinds: &[TokenKind]) -> Result<Token, CompileError> {
        if let Some(next_token) = self.tokens.next() {
            let next_token = next_token?;

            for expected in kinds {
                if next_token.kind == *expected {
                    return Ok(next_token);
                }
            }

            Err(ParseError::Expected(Vec::from(kinds), Some(next_token.kind)).into())
        } else {
            Err(ParseError::Expected(Vec::from(kinds), Some(TokenKind::Eof)).into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    #[derive(Debug, PartialEq, Eq)]
    enum NodeKind {
        TypeStatement,
        SingleTypeStatement,
        VariadicTypeStatement,
        InlineVariadicTypeStatement,
        TypeConstructor,
        TypeField,
        TypeName,
        AssignmentStatement,
        ExprStatement,
        NumberExpr,
        StringExpr,
        BoolExpr,
        BinaryExpr,
        PlusOperator,
        MinusOperator,
        StarOperator,
        SlashOperator,
        BangOperator,
        VariableExpr,
    }

    #[derive(Debug, PartialEq, Eq)]
    struct Node {
        kind: NodeKind,
        lexeme: String,
    }

    trait IntoNodes<'src> {
        fn into_nodes(self, source: &'src str) -> Vec<Node>;
    }

    impl<'src> IntoNodes<'src> for TypeField {
        fn into_nodes(self, source: &'src str) -> Vec<Node> {
            vec![Node {
                kind: NodeKind::TypeField,
                lexeme: format!(
                    "{}: {}",
                    self.name.lexeme(source),
                    format_type_name(source, self.ty)
                ),
            }]
        }
    }

    impl<'src> IntoNodes<'src> for UntypedExpr {
        fn into_nodes(self, source: &'src str) -> Vec<Node> {
            match self {
                UntypedExpr::Number { location, .. } => vec![Node {
                    kind: NodeKind::NumberExpr,
                    lexeme: String::from(location.lexeme(source)),
                }],
                UntypedExpr::String { location, .. } => vec![Node {
                    kind: NodeKind::StringExpr,
                    lexeme: String::from(location.lexeme(source)),
                }],
                UntypedExpr::Bool { location, .. } => vec![Node {
                    kind: NodeKind::BoolExpr,
                    lexeme: String::from(location.lexeme(source)),
                }],
                UntypedExpr::Variable { location } => vec![Node {
                    kind: NodeKind::VariableExpr,
                    lexeme: String::from(location.lexeme(source)),
                }],
                UntypedExpr::BinOp {
                    left,
                    operator,
                    right,
                    ..
                } => {
                    let operator_node_kind = match operator {
                        BinOp::Plus => NodeKind::PlusOperator,
                        BinOp::Minus => NodeKind::MinusOperator,
                        BinOp::Times => NodeKind::StarOperator,
                        BinOp::Divide => NodeKind::SlashOperator,
                    };

                    let operator_node_lexeme = match operator {
                        BinOp::Plus => "+",
                        BinOp::Minus => "-",
                        BinOp::Times => "*",
                        BinOp::Divide => "/",
                    };

                    let operator_node = Node {
                        kind: operator_node_kind,
                        lexeme: String::from(operator_node_lexeme),
                    };

                    let left_nodes = left.into_nodes(source);
                    let right_nodes = right.into_nodes(source);

                    let mut nodes = vec![operator_node];
                    nodes.extend(left_nodes);
                    nodes.extend(right_nodes);
                    nodes
                }
                UntypedExpr::UnaryOp {
                    operator, right, ..
                } => {
                    let operator_node_kind = match operator {
                        UnaryOp::Not => NodeKind::BangOperator,
                        UnaryOp::Negative => NodeKind::MinusOperator,
                    };

                    let operator_node_lexeme = match operator {
                        UnaryOp::Not => "!",
                        UnaryOp::Negative => "-",
                    };

                    let operator_node = Node {
                        kind: operator_node_kind,
                        lexeme: String::from(operator_node_lexeme),
                    };

                    let right_nodes = right.into_nodes(source);

                    let mut nodes = vec![operator_node];
                    nodes.extend(right_nodes);
                    nodes
                }
            }
        }
    }

    fn format_type_name(source: &str, type_name: TypeName) -> String {
        match type_name {
            TypeName::Concrete(token) => token.lexeme(source).to_string(),
            TypeName::Generic { collection, over } => format!(
                "{}<{}>",
                collection.lexeme(source),
                format_type_name(source, *over)
            ),
        }
    }

    // NF: I am not in love with the format for the nodes or how this works, but writing
    // the assertions against a Vec<Node> is **much** nicer than writing a raw expected AST.
    fn bfs(source: &str, program: &Statement) -> Vec<Node> {
        let mut out = Vec::new();

        // seed the queue with all the statements
        let mut queue = VecDeque::new();
        if let Statement::Block(statements) = program {
            for stmt in statements.clone() {
                queue.push_back(stmt);
            }
        }
        while !queue.is_empty() {
            let item = queue.pop_front().unwrap();

            match item {
                Statement::Block(statements) => {
                    queue.extend(statements);
                }
                Statement::Type(ty) => {
                    out.push(Node {
                        kind: NodeKind::TypeStatement,
                        lexeme: String::new(),
                    });

                    match ty {
                        TypeStatement::Single(ctor) => {
                            out.push(Node {
                                kind: NodeKind::SingleTypeStatement,
                                lexeme: String::from(ctor.name.lexeme(source)),
                            });

                            for field in ctor.fields {
                                out.extend(field.into_nodes(source));
                            }
                        }
                        TypeStatement::Variadic((name, ctors)) => {
                            out.push(Node {
                                kind: NodeKind::VariadicTypeStatement,
                                lexeme: String::from(name.lexeme(source)),
                            });

                            for ctor in ctors {
                                out.push(Node {
                                    kind: NodeKind::TypeConstructor,
                                    lexeme: String::from(ctor.name.lexeme(source)),
                                });

                                for field in ctor.fields {
                                    out.extend(field.into_nodes(source));
                                }
                            }
                        }
                        TypeStatement::InlineVariadic((name, tys)) => {
                            out.push(Node {
                                kind: NodeKind::InlineVariadicTypeStatement,
                                lexeme: String::from(name.lexeme(source)),
                            });

                            for ty in tys {
                                out.push(Node {
                                    kind: NodeKind::TypeName,
                                    lexeme: format_type_name(source, ty),
                                })
                            }
                        }
                    }
                }
                Statement::Assignment(stmt) => {
                    out.push(Node {
                        kind: NodeKind::AssignmentStatement,
                        lexeme: stmt.lexeme(source).to_string(),
                    });

                    queue.push_back(Statement::Expr(stmt.value));
                }
                Statement::Expr(expr) => {
                    out.push(Node {
                        kind: NodeKind::ExprStatement,
                        lexeme: String::new(),
                    });

                    out.extend(expr.into_nodes(source));
                }
            }
        }

        out
    }

    fn assert_nodes(source: &str, program: &Statement, nodes: &[Node]) {
        let actual = bfs(source, program);

        assert_eq!(actual.len(), nodes.len());

        for (actual, expected) in actual.iter().zip(nodes) {
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn single_type() {
        let source = "type Person(id: number)";

        let diagnostics = Diagnostics::new();
        let tokens = crate::scanner::scan(source, &diagnostics);
        let program = parse(source, &diagnostics, tokens);

        assert!(program.is_ok());
        assert_nodes(
            source,
            &program.unwrap(),
            &[
                Node {
                    kind: NodeKind::TypeStatement,
                    lexeme: String::new(),
                },
                Node {
                    kind: NodeKind::SingleTypeStatement,
                    lexeme: String::from("Person"),
                },
                Node {
                    kind: NodeKind::TypeField,
                    lexeme: String::from("id: number"),
                },
            ],
        );
    }

    #[test]
    fn single_type_trailing_field_comma() {
        let source = "type Person(id: number,)";

        let diagnostics = Diagnostics::new();
        let tokens = crate::scanner::scan(source, &diagnostics);
        let program = parse(source, &diagnostics, tokens);

        assert!(program.is_ok());
        assert_nodes(
            source,
            &program.unwrap(),
            &[
                Node {
                    kind: NodeKind::TypeStatement,
                    lexeme: String::new(),
                },
                Node {
                    kind: NodeKind::SingleTypeStatement,
                    lexeme: String::from("Person"),
                },
                Node {
                    kind: NodeKind::TypeField,
                    lexeme: String::from("id: number"),
                },
            ],
        );
    }

    #[test]
    fn variadic_type() {
        let source = "type Person { Student(id: number, major: string), Professor(id: number), }";

        let diagnostics = Diagnostics::new();
        let tokens = crate::scanner::scan(source, &diagnostics);
        let program = parse(source, &diagnostics, tokens);

        assert!(program.is_ok());
        assert_nodes(
            source,
            &program.unwrap(),
            &[
                Node {
                    kind: NodeKind::TypeStatement,
                    lexeme: String::new(),
                },
                Node {
                    kind: NodeKind::VariadicTypeStatement,
                    lexeme: String::from("Person"),
                },
                Node {
                    kind: NodeKind::TypeConstructor,
                    lexeme: String::from("Student"),
                },
                Node {
                    kind: NodeKind::TypeField,
                    lexeme: String::from("id: number"),
                },
                Node {
                    kind: NodeKind::TypeField,
                    lexeme: String::from("major: string"),
                },
                Node {
                    kind: NodeKind::TypeConstructor,
                    lexeme: String::from("Professor"),
                },
                Node {
                    kind: NodeKind::TypeField,
                    lexeme: String::from("id: number"),
                },
            ],
        );
    }

    #[test]
    fn a_field_names_the_type_it_references() {
        let source = "type Person(home: Address, id: number)";

        let diagnostics = Diagnostics::new();
        let tokens = crate::scanner::scan(source, &diagnostics);
        let program = parse(source, &diagnostics, tokens);

        assert!(program.is_ok());
        assert_nodes(
            source,
            &program.unwrap(),
            &[
                Node {
                    kind: NodeKind::TypeStatement,
                    lexeme: String::new(),
                },
                Node {
                    kind: NodeKind::SingleTypeStatement,
                    lexeme: String::from("Person"),
                },
                Node {
                    kind: NodeKind::TypeField,
                    lexeme: String::from("home: Address"),
                },
                Node {
                    kind: NodeKind::TypeField,
                    lexeme: String::from("id: number"),
                },
            ],
        );
    }

    #[test]
    fn inline_variadic_type() {
        let source = "type Id = string | number;";

        let diagnostics = Diagnostics::new();
        let tokens = crate::scanner::scan(source, &diagnostics);
        let program = parse(source, &diagnostics, tokens);

        assert!(program.is_ok());
        assert!(diagnostics.is_ok());
        assert_nodes(
            source,
            &program.unwrap(),
            &[
                Node {
                    kind: NodeKind::TypeStatement,
                    lexeme: String::new(),
                },
                Node {
                    kind: NodeKind::InlineVariadicTypeStatement,
                    lexeme: String::from("Id"),
                },
                Node {
                    kind: NodeKind::TypeName,
                    lexeme: String::from("string"),
                },
                Node {
                    kind: NodeKind::TypeName,
                    lexeme: String::from("number"),
                },
            ],
        );
    }

    #[test]
    fn collections() {
        let source = "type X = list<number> | map<string> | set<datetime>;";

        let diagnostics = Diagnostics::new();
        let tokens = crate::scanner::scan(source, &diagnostics);
        let program = parse(source, &diagnostics, tokens);

        assert!(program.is_ok());
        assert!(diagnostics.is_ok());
        assert_nodes(
            source,
            &program.unwrap(),
            &[
                Node {
                    kind: NodeKind::TypeStatement,
                    lexeme: String::new(),
                },
                Node {
                    kind: NodeKind::InlineVariadicTypeStatement,
                    lexeme: String::from("X"),
                },
                Node {
                    kind: NodeKind::TypeName,
                    lexeme: String::from("list<number>"),
                },
                Node {
                    kind: NodeKind::TypeName,
                    lexeme: String::from("map<string>"),
                },
                Node {
                    kind: NodeKind::TypeName,
                    lexeme: String::from("set<datetime>"),
                },
            ],
        )
    }

    #[test]
    fn nested_collections() {
        let source = "type Grid(cells: list<list<number>>, tags: list<set<string>>)";

        let diagnostics = Diagnostics::new();
        let tokens = crate::scanner::scan(source, &diagnostics);
        let program = parse(source, &diagnostics, tokens);

        assert!(program.is_ok());
        assert!(diagnostics.is_ok());
        assert_nodes(
            source,
            &program.unwrap(),
            &[
                Node {
                    kind: NodeKind::TypeStatement,
                    lexeme: String::new(),
                },
                Node {
                    kind: NodeKind::SingleTypeStatement,
                    lexeme: String::from("Grid"),
                },
                Node {
                    kind: NodeKind::TypeField,
                    lexeme: String::from("cells: list<list<number>>"),
                },
                Node {
                    kind: NodeKind::TypeField,
                    lexeme: String::from("tags: list<set<string>>"),
                },
            ],
        )
    }

    #[test]
    fn number_expression() {
        let source = "1_000.23;";

        let diagnostics = Diagnostics::new();
        let tokens = crate::scanner::scan(source, &diagnostics);
        let program = parse(source, &diagnostics, tokens);

        assert!(program.is_ok());
        assert!(diagnostics.is_ok());
        assert_nodes(
            source,
            &program.unwrap(),
            &[
                Node {
                    kind: NodeKind::ExprStatement,
                    lexeme: String::new(),
                },
                Node {
                    kind: NodeKind::NumberExpr,
                    lexeme: String::from("1_000.23"),
                },
            ],
        );
    }

    #[test]
    fn string_expression() {
        let source = r#""hello";"#;

        let diagnostics = Diagnostics::new();
        let tokens = crate::scanner::scan(source, &diagnostics);
        let program = parse(source, &diagnostics, tokens);

        assert!(program.is_ok());
        assert!(diagnostics.is_ok());
        assert_nodes(
            source,
            &program.unwrap(),
            &[
                Node {
                    kind: NodeKind::ExprStatement,
                    lexeme: String::new(),
                },
                Node {
                    kind: NodeKind::StringExpr,
                    lexeme: String::from("\"hello\""),
                },
            ],
        );
    }

    #[test]
    fn bool_expression() {
        let source = r#"true; false;"#;

        let diagnostics = Diagnostics::new();
        let tokens = crate::scanner::scan(source, &diagnostics);
        let program = parse(source, &diagnostics, tokens);

        assert!(program.is_ok());
        assert!(diagnostics.is_ok());
        assert_nodes(
            source,
            &program.unwrap(),
            &[
                Node {
                    kind: NodeKind::ExprStatement,
                    lexeme: String::new(),
                },
                Node {
                    kind: NodeKind::BoolExpr,
                    lexeme: String::from("true"),
                },
                Node {
                    kind: NodeKind::ExprStatement,
                    lexeme: String::new(),
                },
                Node {
                    kind: NodeKind::BoolExpr,
                    lexeme: String::from("false"),
                },
            ],
        );
    }

    #[test]
    fn plus_expression() {
        let source = "4 + 2;";

        let diagnostics = Diagnostics::new();
        let tokens = crate::scanner::scan(source, &diagnostics);
        let program = parse(source, &diagnostics, tokens);

        assert!(program.is_ok());
        assert!(diagnostics.is_ok());
        assert_nodes(
            source,
            &program.unwrap(),
            &[
                Node {
                    kind: NodeKind::ExprStatement,
                    lexeme: String::new(),
                },
                Node {
                    kind: NodeKind::PlusOperator,
                    lexeme: String::from("+"),
                },
                Node {
                    kind: NodeKind::NumberExpr,
                    lexeme: String::from("4"),
                },
                Node {
                    kind: NodeKind::NumberExpr,
                    lexeme: String::from("2"),
                },
            ],
        );
    }

    #[test]
    fn complex_times_expression() {
        let source = "6 * 2 + 3;";

        let diagnostics = Diagnostics::new();
        let tokens = crate::scanner::scan(source, &diagnostics);
        let program = parse(source, &diagnostics, tokens);
        assert_nodes(
            source,
            &program.unwrap(),
            &[
                Node {
                    kind: NodeKind::ExprStatement,
                    lexeme: String::new(),
                },
                Node {
                    kind: NodeKind::PlusOperator,
                    lexeme: String::from("+"),
                },
                Node {
                    kind: NodeKind::StarOperator,
                    lexeme: String::from("*"),
                },
                Node {
                    kind: NodeKind::NumberExpr,
                    lexeme: String::from("6"),
                },
                Node {
                    kind: NodeKind::NumberExpr,
                    lexeme: String::from("2"),
                },
                Node {
                    kind: NodeKind::NumberExpr,
                    lexeme: String::from("3"),
                },
            ],
        )
    }

    #[test]
    fn not_expression() {
        let source = "!true;";

        let diagnostics = Diagnostics::new();
        let tokens = crate::scanner::scan(source, &diagnostics);
        let program = parse(source, &diagnostics, tokens);

        assert!(program.is_ok());
        assert!(diagnostics.is_ok());
        assert_nodes(
            source,
            &program.unwrap(),
            &[
                Node {
                    kind: NodeKind::ExprStatement,
                    lexeme: String::new(),
                },
                Node {
                    kind: NodeKind::BangOperator,
                    lexeme: String::from("!"),
                },
                Node {
                    kind: NodeKind::BoolExpr,
                    lexeme: String::from("true"),
                },
            ],
        );
    }

    #[test]
    fn assignment() {
        let source = "let x = 1;";

        let diagnostics = Diagnostics::new();
        let tokens = crate::scanner::scan(source, &diagnostics);
        let program = parse(source, &diagnostics, tokens);

        assert!(program.is_ok());
        assert!(diagnostics.is_ok());
        assert_nodes(
            source,
            &program.unwrap(),
            &[
                Node {
                    kind: NodeKind::AssignmentStatement,
                    lexeme: String::from("let x = 1;"),
                },
                Node {
                    kind: NodeKind::ExprStatement,
                    lexeme: String::from(""),
                },
                Node {
                    kind: NodeKind::NumberExpr,
                    lexeme: String::from("1"),
                },
            ],
        );
    }

    #[test]
    fn multiple_statements() {
        let source = "let x = 1; let y = 2; let z = x + y;";

        let diagnostics = Diagnostics::new();
        let tokens = crate::scanner::scan(source, &diagnostics);
        let program = parse(source, &diagnostics, tokens);

        assert!(program.is_ok());
        assert!(diagnostics.is_ok());
        assert_nodes(
            source,
            &program.unwrap(),
            &[
                Node {
                    kind: NodeKind::AssignmentStatement,
                    lexeme: String::from("let x = 1;"),
                },
                Node {
                    kind: NodeKind::AssignmentStatement,
                    lexeme: String::from("let y = 2;"),
                },
                Node {
                    kind: NodeKind::AssignmentStatement,
                    lexeme: String::from("let z = x + y;"),
                },
                Node {
                    kind: NodeKind::ExprStatement,
                    lexeme: String::from(""),
                },
                Node {
                    kind: NodeKind::NumberExpr,
                    lexeme: String::from("1"),
                },
                Node {
                    kind: NodeKind::ExprStatement,
                    lexeme: String::from(""),
                },
                Node {
                    kind: NodeKind::NumberExpr,
                    lexeme: String::from("2"),
                },
                Node {
                    kind: NodeKind::ExprStatement,
                    lexeme: String::from(""),
                },
                Node {
                    kind: NodeKind::PlusOperator,
                    lexeme: String::from("+"),
                },
                Node {
                    kind: NodeKind::VariableExpr,
                    lexeme: String::from("x"),
                },
                Node {
                    kind: NodeKind::VariableExpr,
                    lexeme: String::from("y"),
                },
            ],
        );
    }
}
