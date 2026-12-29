use std::collections::HashMap;

use super::raster::Texture2D;

pub(crate) const GL_FLOAT: u32 = 0x1406;
pub(crate) const GL_FLOAT_VEC2: u32 = 0x8B50;
pub(crate) const GL_FLOAT_VEC3: u32 = 0x8B51;
pub(crate) const GL_FLOAT_VEC4: u32 = 0x8B52;
pub(crate) const GL_INT: u32 = 0x1404;
pub(crate) const GL_BOOL: u32 = 0x8B56;
pub(crate) const GL_FLOAT_MAT2: u32 = 0x8B5A;
pub(crate) const GL_FLOAT_MAT3: u32 = 0x8B5B;
pub(crate) const GL_FLOAT_MAT4: u32 = 0x8B5C;
pub(crate) const GL_SAMPLER_2D: u32 = 0x8B5E;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GlslType {
    Void,
    Float,
    Int,
    Bool,
    Vec2,
    Vec3,
    Vec4,
    Mat2,
    Mat3,
    Mat4,
    Sampler2D,
}

impl GlslType {
    pub(crate) fn gl_type(self) -> u32 {
        match self {
            Self::Float => GL_FLOAT,
            Self::Vec2 => GL_FLOAT_VEC2,
            Self::Vec3 => GL_FLOAT_VEC3,
            Self::Vec4 => GL_FLOAT_VEC4,
            Self::Int => GL_INT,
            Self::Bool => GL_BOOL,
            Self::Mat2 => GL_FLOAT_MAT2,
            Self::Mat3 => GL_FLOAT_MAT3,
            Self::Mat4 => GL_FLOAT_MAT4,
            Self::Sampler2D => GL_SAMPLER_2D,
            Self::Void => 0,
        }
    }

    pub(crate) fn default_val(self) -> GlslVal {
        match self {
            Self::Float => GlslVal::Float(0.0),
            Self::Int | Self::Sampler2D => GlslVal::Int(0),
            Self::Bool => GlslVal::Bool(false),
            Self::Vec2 => GlslVal::Vec2([0.0; 2]),
            Self::Vec3 => GlslVal::Vec3([0.0; 3]),
            Self::Vec4 => GlslVal::Vec4([0.0, 0.0, 0.0, 1.0]),
            Self::Mat2 => GlslVal::Mat4([
                1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
            ]),
            Self::Mat3 | Self::Mat4 => GlslVal::Mat4([
                1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
            ]),
            Self::Void => GlslVal::Float(0.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum GlslVal {
    Float(f32),
    Int(i32),
    Bool(bool),
    Vec2([f32; 2]),
    Vec3([f32; 3]),
    Vec4([f32; 4]),
    Mat4([f32; 16]),
}

impl GlslVal {
    pub(crate) fn as_f32(self) -> f32 {
        match self {
            Self::Float(v) => v,
            Self::Int(v) => v as f32,
            Self::Bool(v) => {
                if v {
                    1.0
                } else {
                    0.0
                }
            }
            Self::Vec2(v) => v[0],
            Self::Vec3(v) => v[0],
            Self::Vec4(v) => v[0],
            Self::Mat4(m) => m[0],
        }
    }

    pub(crate) fn as_i32(self) -> i32 {
        match self {
            Self::Int(v) => v,
            Self::Float(v) => v as i32,
            Self::Bool(v) => i32::from(v),
            _ => 0,
        }
    }

    pub(crate) fn as_bool(self) -> bool {
        match self {
            Self::Bool(v) => v,
            Self::Int(v) => v != 0,
            Self::Float(v) => v != 0.0,
            _ => false,
        }
    }

    pub(crate) fn as_vec4(self) -> [f32; 4] {
        match self {
            Self::Vec4(v) => v,
            Self::Vec3(v) => [v[0], v[1], v[2], 1.0],
            Self::Vec2(v) => [v[0], v[1], 0.0, 1.0],
            Self::Float(v) => [v, v, v, v],
            Self::Int(v) => {
                let f = v as f32;
                [f, f, f, f]
            }
            Self::Bool(v) => {
                let f = if v { 1.0 } else { 0.0 };
                [f, f, f, f]
            }
            Self::Mat4(m) => [m[0], m[1], m[2], m[3]],
        }
    }

    fn components(self) -> Vec<f32> {
        match self {
            Self::Float(v) => vec![v],
            Self::Int(v) => vec![v as f32],
            Self::Bool(v) => vec![if v { 1.0 } else { 0.0 }],
            Self::Vec2(v) => v.to_vec(),
            Self::Vec3(v) => v.to_vec(),
            Self::Vec4(v) => v.to_vec(),
            Self::Mat4(m) => m.to_vec(),
        }
    }

    fn from_components(c: &[f32]) -> Self {
        match c.len() {
            1 => Self::Float(c[0]),
            2 => Self::Vec2([c[0], c[1]]),
            3 => Self::Vec3([c[0], c[1], c[2]]),
            _ => Self::Vec4([
                *c.first().unwrap_or(&0.0),
                *c.get(1).unwrap_or(&0.0),
                *c.get(2).unwrap_or(&0.0),
                *c.get(3).unwrap_or(&1.0),
            ]),
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct DeclVar {
    pub(crate) name: String,
    pub(crate) ty: GlslType,
}

#[derive(Debug, Clone)]
pub(crate) struct ShaderAst {
    pub(crate) uniforms: Vec<DeclVar>,
    pub(crate) attributes: Vec<DeclVar>,
    pub(crate) varyings: Vec<DeclVar>,
    pub(crate) globals: Vec<(String, GlslType, Option<Expr>)>,
    pub(crate) functions: HashMap<String, FunctionDef>,
}

#[derive(Debug, Clone)]
pub(crate) struct FunctionDef {
    pub(crate) params: Vec<(String, GlslType)>,
    pub(crate) body: Vec<Stmt>,
}

#[derive(Debug, Clone)]
pub(crate) enum Stmt {
    VarDecl {
        name: String,
        ty: GlslType,
        init: Option<Expr>,
    },
    Assign {
        target: String,
        swizzle: Option<String>,
        op: AssignOp,
        value: Expr,
    },
    Expr(Expr),
    If {
        cond: Expr,
        then_branch: Vec<Stmt>,
        else_branch: Vec<Stmt>,
    },
    For {
        init: Option<Box<Stmt>>,
        cond: Option<Expr>,
        step: Option<Box<Stmt>>,
        body: Vec<Stmt>,
    },
    Return(Option<Expr>),
    Discard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AssignOp {
    Set,
    Add,
    Sub,
    Mul,
    Div,
}

#[derive(Debug, Clone)]
pub(crate) enum Expr {
    Float(f32),
    Int(i32),
    Bool(bool),
    Ident(String),
    Swizzle {
        base: Box<Expr>,
        mask: String,
    },
    Unary {
        op: UnaryOp,
        expr: Box<Expr>,
    },
    Binary {
        op: BinaryOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    Ternary {
        cond: Box<Expr>,
        then_expr: Box<Expr>,
        else_expr: Box<Expr>,
    },
    Call {
        name: String,
        args: Vec<Expr>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UnaryOp {
    Neg,
    Not,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
    Ne,
    And,
    Or,
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Ident(String),
    Int(i32),
    Float(f32),
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Semi,
    Comma,
    Dot,
    Question,
    Colon,
    Plus,
    Minus,
    Star,
    Slash,
    Bang,
    Eq,
    EqEq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    AndAnd,
    OrOr,
    PlusEq,
    MinusEq,
    StarEq,
    SlashEq,
    PlusPlus,
    MinusMinus,
}

fn tokenize(source: &str) -> Result<Vec<Token>, String> {
    let mut cleaned = String::with_capacity(source.len());
    for line in source.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with('#') {
            cleaned.push('\n');
            continue;
        }
        cleaned.push_str(line);
        cleaned.push('\n');
    }
    let bytes = cleaned.as_bytes();
    let mut i = 0;
    let mut tokens = Vec::new();
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            tokens.push(Token::Ident(cleaned[start..i].to_owned()));
            continue;
        }
        if b.is_ascii_digit() || (b == b'.' && i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit())
        {
            let start = i;
            let mut is_float = false;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            if i < bytes.len() && bytes[i] == b'.' {
                is_float = true;
                i += 1;
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
            }
            if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
                is_float = true;
                i += 1;
                if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
                    i += 1;
                }
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
            }
            let num_end = i;
            if i < bytes.len() && (bytes[i] == b'f' || bytes[i] == b'F') {
                is_float = true;
                i += 1;
            }
            let text = &cleaned[start..num_end];
            if is_float {
                let v = text
                    .parse::<f32>()
                    .map_err(|_| format!("invalid float literal `{text}`"))?;
                tokens.push(Token::Float(v));
            } else {
                let v = text
                    .parse::<i32>()
                    .map_err(|_| format!("invalid int literal `{text}`"))?;
                tokens.push(Token::Int(v));
            }
            continue;
        }
        let next = bytes.get(i + 1).copied();
        let tok = match (b, next) {
            (b'=', Some(b'=')) => {
                i += 2;
                Token::EqEq
            }
            (b'!', Some(b'=')) => {
                i += 2;
                Token::Ne
            }
            (b'<', Some(b'=')) => {
                i += 2;
                Token::Le
            }
            (b'>', Some(b'=')) => {
                i += 2;
                Token::Ge
            }
            (b'&', Some(b'&')) => {
                i += 2;
                Token::AndAnd
            }
            (b'|', Some(b'|')) => {
                i += 2;
                Token::OrOr
            }
            (b'+', Some(b'=')) => {
                i += 2;
                Token::PlusEq
            }
            (b'-', Some(b'=')) => {
                i += 2;
                Token::MinusEq
            }
            (b'*', Some(b'=')) => {
                i += 2;
                Token::StarEq
            }
            (b'/', Some(b'=')) => {
                i += 2;
                Token::SlashEq
            }
            (b'+', Some(b'+')) => {
                i += 2;
                Token::PlusPlus
            }
            (b'-', Some(b'-')) => {
                i += 2;
                Token::MinusMinus
            }
            _ => {
                i += 1;
                match b {
                    b'(' => Token::LParen,
                    b')' => Token::RParen,
                    b'{' => Token::LBrace,
                    b'}' => Token::RBrace,
                    b'[' => Token::LBracket,
                    b']' => Token::RBracket,
                    b';' => Token::Semi,
                    b',' => Token::Comma,
                    b'.' => Token::Dot,
                    b'?' => Token::Question,
                    b':' => Token::Colon,
                    b'+' => Token::Plus,
                    b'-' => Token::Minus,
                    b'*' => Token::Star,
                    b'/' => Token::Slash,
                    b'!' => Token::Bang,
                    b'=' => Token::Eq,
                    b'<' => Token::Lt,
                    b'>' => Token::Gt,
                    other => return Err(format!("unexpected character `{}`", other as char)),
                }
            }
        };
        tokens.push(tok);
    }
    Ok(tokens)
}

fn parse_type_name(s: &str) -> Option<GlslType> {
    match s {
        "void" => Some(GlslType::Void),
        "float" => Some(GlslType::Float),
        "int" => Some(GlslType::Int),
        "bool" => Some(GlslType::Bool),
        "vec2" => Some(GlslType::Vec2),
        "vec3" => Some(GlslType::Vec3),
        "vec4" => Some(GlslType::Vec4),
        "mat2" => Some(GlslType::Mat2),
        "mat3" => Some(GlslType::Mat3),
        "mat4" => Some(GlslType::Mat4),
        "sampler2D" => Some(GlslType::Sampler2D),
        _ => None,
    }
}

fn is_qualifier(s: &str) -> bool {
    matches!(
        s,
        "lowp" | "mediump" | "highp" | "const" | "in" | "out" | "inout" | "invariant"
    )
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn next(&mut self) -> Option<Token> {
        let tok = self.tokens.get(self.pos).cloned();
        if tok.is_some() {
            self.pos += 1;
        }
        tok
    }

    fn eat(&mut self, expected: &Token) -> bool {
        if self.peek() == Some(expected) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, expected: &Token) -> Result<(), String> {
        if self.eat(expected) {
            Ok(())
        } else {
            Err(format!("expected {expected:?}, got {:?}", self.peek()))
        }
    }

    fn expect_ident(&mut self) -> Result<String, String> {
        match self.next() {
            Some(Token::Ident(s)) => Ok(s),
            other => Err(format!("expected identifier, got {other:?}")),
        }
    }

    fn skip_qualifiers(&mut self) {
        while let Some(Token::Ident(s)) = self.peek() {
            if is_qualifier(s) {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn parse_shader(&mut self) -> Result<ShaderAst, String> {
        let mut ast = ShaderAst {
            uniforms: Vec::new(),
            attributes: Vec::new(),
            varyings: Vec::new(),
            globals: Vec::new(),
            functions: HashMap::new(),
        };
        while self.peek().is_some() {
            if self.eat(&Token::Semi) {
                continue;
            }
            if let Some(Token::Ident(word)) = self.peek().cloned() {
                if word == "precision" {
                    self.pos += 1;
                    while let Some(tok) = self.next() {
                        if tok == Token::Semi {
                            break;
                        }
                    }
                    continue;
                }
                if matches!(word.as_str(), "uniform" | "attribute" | "varying") {
                    self.pos += 1;
                    self.skip_qualifiers();
                    let ty_name = self.expect_ident()?;
                    let ty = parse_type_name(&ty_name)
                        .ok_or_else(|| format!("unknown GLSL type `{ty_name}`"))?;
                    loop {
                        let name = self.expect_ident()?;
                        if self.eat(&Token::LBracket) {
                            while let Some(tok) = self.next() {
                                if tok == Token::RBracket {
                                    break;
                                }
                            }
                        }
                        let decl = DeclVar { name, ty };
                        match word.as_str() {
                            "uniform" => ast.uniforms.push(decl),
                            "attribute" => ast.attributes.push(decl),
                            "varying" => ast.varyings.push(decl),
                            _ => {}
                        }
                        if !self.eat(&Token::Comma) {
                            break;
                        }
                    }
                    self.expect(&Token::Semi)?;
                    continue;
                }
            }
            self.skip_qualifiers();
            let ty_name = self.expect_ident()?;
            let ty = parse_type_name(&ty_name)
                .ok_or_else(|| format!("unknown GLSL type `{ty_name}`"))?;
            let name = self.expect_ident()?;
            if self.eat(&Token::LParen) {
                let mut params = Vec::new();
                if !self.eat(&Token::RParen) {
                    loop {
                        self.skip_qualifiers();
                        let p_ty_name = self.expect_ident()?;
                        if p_ty_name == "void" && self.peek() == Some(&Token::RParen) {
                            break;
                        }
                        let p_ty = parse_type_name(&p_ty_name)
                            .ok_or_else(|| format!("unknown param type `{p_ty_name}`"))?;
                        let p_name = if let Some(Token::Ident(_)) = self.peek() {
                            self.expect_ident()?
                        } else {
                            String::new()
                        };
                        params.push((p_name, p_ty));
                        if !self.eat(&Token::Comma) {
                            break;
                        }
                    }
                    self.expect(&Token::RParen)?;
                }
                if self.eat(&Token::Semi) {
                    continue;
                }
                let body = self.parse_block()?;
                ast.functions.insert(name, FunctionDef { params, body });
            } else {
                let init = if self.eat(&Token::Eq) {
                    Some(self.parse_expr()?)
                } else {
                    None
                };
                self.expect(&Token::Semi)?;
                ast.globals.push((name, ty, init));
            }
        }
        Ok(ast)
    }

    fn parse_block(&mut self) -> Result<Vec<Stmt>, String> {
        self.expect(&Token::LBrace)?;
        let mut stmts = Vec::new();
        while let Some(tok) = self.peek() {
            if *tok == Token::RBrace {
                self.pos += 1;
                return Ok(stmts);
            }
            stmts.push(self.parse_stmt()?);
        }
        Err("unterminated block".to_owned())
    }

    fn parse_stmt(&mut self) -> Result<Stmt, String> {
        if let Some(Token::Ident(word)) = self.peek().cloned() {
            match word.as_str() {
                "if" => {
                    self.pos += 1;
                    self.expect(&Token::LParen)?;
                    let cond = self.parse_expr()?;
                    self.expect(&Token::RParen)?;
                    let then_branch = if self.peek() == Some(&Token::LBrace) {
                        self.parse_block()?
                    } else {
                        vec![self.parse_stmt()?]
                    };
                    let else_branch = if matches!(self.peek(), Some(Token::Ident(s)) if s == "else")
                    {
                        self.pos += 1;
                        if self.peek() == Some(&Token::LBrace) {
                            self.parse_block()?
                        } else {
                            vec![self.parse_stmt()?]
                        }
                    } else {
                        Vec::new()
                    };
                    return Ok(Stmt::If {
                        cond,
                        then_branch,
                        else_branch,
                    });
                }
                "for" => {
                    self.pos += 1;
                    self.expect(&Token::LParen)?;
                    let init = if self.eat(&Token::Semi) {
                        None
                    } else {
                        Some(Box::new(self.parse_stmt()?))
                    };
                    let cond = if self.eat(&Token::Semi) {
                        None
                    } else {
                        let e = self.parse_expr()?;
                        self.expect(&Token::Semi)?;
                        Some(e)
                    };
                    let step = if self.eat(&Token::RParen) {
                        None
                    } else {
                        let s = self.parse_simple_stmt_no_semi()?;
                        self.expect(&Token::RParen)?;
                        Some(Box::new(s))
                    };
                    let body = if self.peek() == Some(&Token::LBrace) {
                        self.parse_block()?
                    } else {
                        vec![self.parse_stmt()?]
                    };
                    return Ok(Stmt::For {
                        init,
                        cond,
                        step,
                        body,
                    });
                }
                "return" => {
                    self.pos += 1;
                    let val = if self.eat(&Token::Semi) {
                        None
                    } else {
                        let e = self.parse_expr()?;
                        self.expect(&Token::Semi)?;
                        Some(e)
                    };
                    return Ok(Stmt::Return(val));
                }
                "discard" => {
                    self.pos += 1;
                    self.expect(&Token::Semi)?;
                    return Ok(Stmt::Discard);
                }
                _ => {}
            }
        }
        let stmt = self.parse_simple_stmt_no_semi()?;
        self.expect(&Token::Semi)?;
        Ok(stmt)
    }

    fn parse_simple_stmt_no_semi(&mut self) -> Result<Stmt, String> {
        let saved = self.pos;
        self.skip_qualifiers();
        if let Some(Token::Ident(word)) = self.peek().cloned() {
            if let Some(ty) = parse_type_name(&word) {
                if matches!(self.tokens.get(self.pos + 1), Some(Token::Ident(_))) {
                    self.pos += 1;
                    let name = self.expect_ident()?;
                    let init = if self.eat(&Token::Eq) {
                        Some(self.parse_expr()?)
                    } else {
                        None
                    };
                    return Ok(Stmt::VarDecl { name, ty, init });
                }
            }
        }
        self.pos = saved;

        if let Some(Token::Ident(target)) = self.peek().cloned() {
            let after_ident = self.pos + 1;
            let (swizzle, op_pos) = if self.tokens.get(after_ident) == Some(&Token::Dot) {
                if let Some(Token::Ident(mask)) = self.tokens.get(after_ident + 1).cloned() {
                    (Some(mask), after_ident + 2)
                } else {
                    (None, after_ident)
                }
            } else {
                (None, after_ident)
            };
            if let Some(op) = self.tokens.get(op_pos).and_then(|t| match t {
                Token::Eq => Some(AssignOp::Set),
                Token::PlusEq => Some(AssignOp::Add),
                Token::MinusEq => Some(AssignOp::Sub),
                Token::StarEq => Some(AssignOp::Mul),
                Token::SlashEq => Some(AssignOp::Div),
                _ => None,
            }) {
                self.pos = op_pos + 1;
                let value = self.parse_expr()?;
                return Ok(Stmt::Assign {
                    target,
                    swizzle,
                    op,
                    value,
                });
            }
            if matches!(self.tokens.get(after_ident), Some(Token::PlusPlus)) {
                self.pos = after_ident + 1;
                return Ok(Stmt::Assign {
                    target: target.clone(),
                    swizzle: None,
                    op: AssignOp::Add,
                    value: Expr::Int(1),
                });
            }
            if matches!(self.tokens.get(after_ident), Some(Token::MinusMinus)) {
                self.pos = after_ident + 1;
                return Ok(Stmt::Assign {
                    target: target.clone(),
                    swizzle: None,
                    op: AssignOp::Sub,
                    value: Expr::Int(1),
                });
            }
        }

        let expr = self.parse_expr()?;
        Ok(Stmt::Expr(expr))
    }

    fn parse_expr(&mut self) -> Result<Expr, String> {
        let cond = self.parse_or()?;
        if self.eat(&Token::Question) {
            let then_expr = self.parse_expr()?;
            self.expect(&Token::Colon)?;
            let else_expr = self.parse_expr()?;
            return Ok(Expr::Ternary {
                cond: Box::new(cond),
                then_expr: Box::new(then_expr),
                else_expr: Box::new(else_expr),
            });
        }
        Ok(cond)
    }

    fn parse_or(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_and()?;
        while self.eat(&Token::OrOr) {
            let rhs = self.parse_and()?;
            lhs = Expr::Binary {
                op: BinaryOp::Or,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_and(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_eq()?;
        while self.eat(&Token::AndAnd) {
            let rhs = self.parse_eq()?;
            lhs = Expr::Binary {
                op: BinaryOp::And,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_eq(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_rel()?;
        loop {
            let op = match self.peek() {
                Some(Token::EqEq) => BinaryOp::Eq,
                Some(Token::Ne) => BinaryOp::Ne,
                _ => break,
            };
            self.pos += 1;
            let rhs = self.parse_rel()?;
            lhs = Expr::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_rel(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_add()?;
        loop {
            let op = match self.peek() {
                Some(Token::Lt) => BinaryOp::Lt,
                Some(Token::Le) => BinaryOp::Le,
                Some(Token::Gt) => BinaryOp::Gt,
                Some(Token::Ge) => BinaryOp::Ge,
                _ => break,
            };
            self.pos += 1;
            let rhs = self.parse_add()?;
            lhs = Expr::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_add(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_mul()?;
        loop {
            let op = match self.peek() {
                Some(Token::Plus) => BinaryOp::Add,
                Some(Token::Minus) => BinaryOp::Sub,
                _ => break,
            };
            self.pos += 1;
            let rhs = self.parse_mul()?;
            lhs = Expr::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_mul(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_unary()?;
        loop {
            let op = match self.peek() {
                Some(Token::Star) => BinaryOp::Mul,
                Some(Token::Slash) => BinaryOp::Div,
                _ => break,
            };
            self.pos += 1;
            let rhs = self.parse_unary()?;
            lhs = Expr::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_unary(&mut self) -> Result<Expr, String> {
        match self.peek() {
            Some(Token::Minus) => {
                self.pos += 1;
                Ok(Expr::Unary {
                    op: UnaryOp::Neg,
                    expr: Box::new(self.parse_unary()?),
                })
            }
            Some(Token::Bang) => {
                self.pos += 1;
                Ok(Expr::Unary {
                    op: UnaryOp::Not,
                    expr: Box::new(self.parse_unary()?),
                })
            }
            Some(Token::Plus) => {
                self.pos += 1;
                self.parse_unary()
            }
            _ => self.parse_postfix(),
        }
    }

    fn parse_postfix(&mut self) -> Result<Expr, String> {
        let mut expr = self.parse_primary()?;
        while self.eat(&Token::Dot) {
            let mask = self.expect_ident()?;
            expr = Expr::Swizzle {
                base: Box::new(expr),
                mask,
            };
        }
        Ok(expr)
    }

    fn parse_primary(&mut self) -> Result<Expr, String> {
        match self.next() {
            Some(Token::Float(v)) => Ok(Expr::Float(v)),
            Some(Token::Int(v)) => Ok(Expr::Int(v)),
            Some(Token::Ident(name)) => {
                if name == "true" {
                    return Ok(Expr::Bool(true));
                }
                if name == "false" {
                    return Ok(Expr::Bool(false));
                }
                if self.eat(&Token::LParen) {
                    let mut args = Vec::new();
                    if !self.eat(&Token::RParen) {
                        loop {
                            args.push(self.parse_expr()?);
                            if !self.eat(&Token::Comma) {
                                break;
                            }
                        }
                        self.expect(&Token::RParen)?;
                    }
                    Ok(Expr::Call { name, args })
                } else {
                    Ok(Expr::Ident(name))
                }
            }
            Some(Token::LParen) => {
                let expr = self.parse_expr()?;
                self.expect(&Token::RParen)?;
                Ok(expr)
            }
            other => Err(format!("unexpected token in expression: {other:?}")),
        }
    }
}

pub(crate) fn parse_glsl(source: &str) -> Result<ShaderAst, String> {
    let tokens = tokenize(source)?;
    let mut parser = Parser { tokens, pos: 0 };
    parser.parse_shader()
}

pub(crate) struct EvalEnv<'a> {
    pub(crate) vars: HashMap<String, GlslVal>,
    pub(crate) textures: &'a [Option<&'a Texture2D>],
    pub(crate) functions: &'a HashMap<String, FunctionDef>,
    pub(crate) discarded: bool,
}

impl<'a> EvalEnv<'a> {
    pub(crate) fn exec_main(&mut self) {
        if let Some(main_fn) = self.functions.get("main").cloned() {
            let _ = self.exec_stmts(&main_fn.body);
        }
    }

    fn exec_stmts(&mut self, stmts: &[Stmt]) -> Option<GlslVal> {
        for stmt in stmts {
            if self.discarded {
                return None;
            }
            match stmt {
                Stmt::VarDecl { name, ty, init } => {
                    let val = init
                        .as_ref()
                        .map(|e| self.eval_expr(e))
                        .unwrap_or_else(|| ty.default_val());
                    self.vars.insert(name.clone(), val);
                }
                Stmt::Assign {
                    target,
                    swizzle,
                    op,
                    value,
                } => {
                    let rhs = self.eval_expr(value);
                    let cur = self
                        .vars
                        .get(target)
                        .copied()
                        .unwrap_or(GlslVal::Vec4([0.0, 0.0, 0.0, 1.0]));
                    let updated = apply_assign(cur, swizzle.as_deref(), *op, rhs);
                    self.vars.insert(target.clone(), updated);
                }
                Stmt::Expr(expr) => {
                    let _ = self.eval_expr(expr);
                }
                Stmt::If {
                    cond,
                    then_branch,
                    else_branch,
                } => {
                    let branch = if self.eval_expr(cond).as_bool() {
                        then_branch
                    } else {
                        else_branch
                    };
                    if let Some(ret) = self.exec_stmts(branch) {
                        return Some(ret);
                    }
                }
                Stmt::For {
                    init,
                    cond,
                    step,
                    body,
                } => {
                    if let Some(init_stmt) = init {
                        let _ = self.exec_stmts(std::slice::from_ref(init_stmt.as_ref()));
                    }
                    for _ in 0..1024 {
                        if let Some(c) = cond {
                            if !self.eval_expr(c).as_bool() {
                                break;
                            }
                        }
                        if let Some(ret) = self.exec_stmts(body) {
                            return Some(ret);
                        }
                        if self.discarded {
                            break;
                        }
                        if let Some(step_stmt) = step {
                            let _ = self.exec_stmts(std::slice::from_ref(step_stmt.as_ref()));
                        }
                    }
                }
                Stmt::Return(expr) => {
                    return Some(
                        expr.as_ref()
                            .map(|e| self.eval_expr(e))
                            .unwrap_or(GlslVal::Float(0.0)),
                    );
                }
                Stmt::Discard => {
                    self.discarded = true;
                    return None;
                }
            }
        }
        None
    }

    pub(crate) fn eval_expr(&mut self, expr: &Expr) -> GlslVal {
        match expr {
            Expr::Float(v) => GlslVal::Float(*v),
            Expr::Int(v) => GlslVal::Int(*v),
            Expr::Bool(v) => GlslVal::Bool(*v),
            Expr::Ident(name) => self.vars.get(name).copied().unwrap_or(GlslVal::Float(0.0)),
            Expr::Swizzle { base, mask } => {
                let val = self.eval_expr(base);
                eval_swizzle(val, mask)
            }
            Expr::Unary { op, expr } => {
                let val = self.eval_expr(expr);
                match op {
                    UnaryOp::Neg => map_unary(val, |x| -x),
                    UnaryOp::Not => GlslVal::Bool(!val.as_bool()),
                }
            }
            Expr::Binary { op, lhs, rhs } => {
                let a = self.eval_expr(lhs);
                let b = self.eval_expr(rhs);
                eval_binary(*op, a, b)
            }
            Expr::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                if self.eval_expr(cond).as_bool() {
                    self.eval_expr(then_expr)
                } else {
                    self.eval_expr(else_expr)
                }
            }
            Expr::Call { name, args } => {
                let eval_args: Vec<GlslVal> = args.iter().map(|a| self.eval_expr(a)).collect();
                self.eval_call(name, &eval_args)
            }
        }
    }

    fn eval_call(&mut self, name: &str, args: &[GlslVal]) -> GlslVal {
        match name {
            "float" => GlslVal::Float(args.first().copied().map(GlslVal::as_f32).unwrap_or(0.0)),
            "int" => GlslVal::Int(args.first().copied().map(GlslVal::as_i32).unwrap_or(0)),
            "bool" => GlslVal::Bool(args.first().copied().map(GlslVal::as_bool).unwrap_or(false)),
            "vec2" => construct_vec(args, 2),
            "vec3" => construct_vec(args, 3),
            "vec4" => construct_vec(args, 4),
            "texture2D" | "texture" => {
                let unit = args.first().copied().map(GlslVal::as_i32).unwrap_or(0);
                let uv = match args.get(1).copied() {
                    Some(GlslVal::Vec2(v)) => v,
                    Some(GlslVal::Vec4(v)) => [v[0], v[1]],
                    Some(GlslVal::Vec3(v)) => [v[0], v[1]],
                    _ => [0.0, 0.0],
                };
                let sampled = self
                    .textures
                    .get(unit.max(0) as usize)
                    .and_then(|t| *t)
                    .map(|tex| tex.sample(uv[0], uv[1]))
                    .unwrap_or([0.0, 0.0, 0.0, 1.0]);
                GlslVal::Vec4(sampled)
            }
            "mix" if args.len() >= 3 => {
                let x = args[0].components();
                let y = args[1].components();
                let t = args[2].components();
                let n = x.len().max(y.len());
                let out: Vec<f32> = (0..n)
                    .map(|i| {
                        let xv = x[i % x.len()];
                        let yv = y[i % y.len()];
                        let tv = t[i % t.len()];
                        xv + (yv - xv) * tv
                    })
                    .collect();
                GlslVal::from_components(&out)
            }
            "clamp" if args.len() >= 3 => {
                let x = args[0].components();
                let lo = args[1].components();
                let hi = args[2].components();
                let out: Vec<f32> = (0..x.len())
                    .map(|i| x[i].clamp(lo[i % lo.len()], hi[i % hi.len()]))
                    .collect();
                GlslVal::from_components(&out)
            }
            "min" if args.len() >= 2 => map_binary_comp(args[0], args[1], f32::min),
            "max" if args.len() >= 2 => map_binary_comp(args[0], args[1], f32::max),
            "abs" if !args.is_empty() => map_unary(args[0], f32::abs),
            "floor" if !args.is_empty() => map_unary(args[0], f32::floor),
            "ceil" if !args.is_empty() => map_unary(args[0], f32::ceil),
            "fract" if !args.is_empty() => map_unary(args[0], |x| x - x.floor()),
            "sin" if !args.is_empty() => map_unary(args[0], f32::sin),
            "cos" if !args.is_empty() => map_unary(args[0], f32::cos),
            "sqrt" if !args.is_empty() => map_unary(args[0], f32::sqrt),
            "pow" if args.len() >= 2 => map_binary_comp(args[0], args[1], f32::powf),
            "mod" if args.len() >= 2 => {
                map_binary_comp(args[0], args[1], |x, y| x - y * (x / y).floor())
            }
            "dot" if args.len() >= 2 => {
                let a = args[0].components();
                let b = args[1].components();
                let sum: f32 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
                GlslVal::Float(sum)
            }
            "length" if !args.is_empty() => {
                let a = args[0].components();
                let sum: f32 = a.iter().map(|x| x * x).sum();
                GlslVal::Float(sum.sqrt())
            }
            "normalize" if !args.is_empty() => {
                let a = args[0].components();
                let len = a.iter().map(|x| x * x).sum::<f32>().sqrt();
                if len == 0.0 {
                    args[0]
                } else {
                    let out: Vec<f32> = a.into_iter().map(|x| x / len).collect();
                    GlslVal::from_components(&out)
                }
            }
            "step" if args.len() >= 2 => {
                map_binary_comp(args[0], args[1], |edge, x| if x < edge { 0.0 } else { 1.0 })
            }
            "smoothstep" if args.len() >= 3 => {
                let e0 = args[0].components();
                let e1 = args[1].components();
                let x = args[2].components();
                let out: Vec<f32> = (0..x.len())
                    .map(|i| {
                        let a = e0[i % e0.len()];
                        let b = e1[i % e1.len()];
                        let t = ((x[i] - a) / (b - a)).clamp(0.0, 1.0);
                        t * t * (3.0 - 2.0 * t)
                    })
                    .collect();
                GlslVal::from_components(&out)
            }
            _ => {
                if let Some(func) = self.functions.get(name).cloned() {
                    let saved = self.vars.clone();
                    for ((pname, pty), arg) in func.params.iter().zip(args.iter().copied()) {
                        if !pname.is_empty() {
                            self.vars.insert(pname.clone(), arg);
                        } else {
                            let _ = pty;
                        }
                    }
                    let ret = self.exec_stmts(&func.body).unwrap_or(GlslVal::Float(0.0));
                    self.vars = saved;
                    ret
                } else {
                    GlslVal::Float(0.0)
                }
            }
        }
    }
}

fn swizzle_index(ch: u8) -> usize {
    match ch {
        b'x' | b'r' | b's' => 0,
        b'y' | b'g' | b't' => 1,
        b'z' | b'b' | b'p' => 2,
        _ => 3,
    }
}

fn eval_swizzle(val: GlslVal, mask: &str) -> GlslVal {
    let comp = val.components();
    let out: Vec<f32> = mask
        .bytes()
        .map(|b| *comp.get(swizzle_index(b)).unwrap_or(&0.0))
        .collect();
    GlslVal::from_components(&out)
}

fn apply_assign(cur: GlslVal, swizzle: Option<&str>, op: AssignOp, rhs: GlslVal) -> GlslVal {
    let apply_op = |a: GlslVal, b: GlslVal| match op {
        AssignOp::Set => b,
        AssignOp::Add => eval_binary(BinaryOp::Add, a, b),
        AssignOp::Sub => eval_binary(BinaryOp::Sub, a, b),
        AssignOp::Mul => eval_binary(BinaryOp::Mul, a, b),
        AssignOp::Div => eval_binary(BinaryOp::Div, a, b),
    };
    let Some(mask) = swizzle else {
        return apply_op(cur, rhs);
    };
    let mut comp = cur.components();
    let existing = eval_swizzle(cur, mask);
    let new_sub = apply_op(existing, rhs).components();
    for (i, b) in mask.bytes().enumerate() {
        let dst = swizzle_index(b);
        if dst < comp.len() {
            comp[dst] = new_sub[i % new_sub.len()];
        }
    }
    GlslVal::from_components(&comp)
}

fn construct_vec(args: &[GlslVal], dims: usize) -> GlslVal {
    let mut flat = Vec::with_capacity(dims);
    for a in args {
        flat.extend(a.components());
    }
    if flat.len() == 1 {
        let s = flat[0];
        flat.resize(dims, s);
    } else {
        flat.resize(dims, 0.0);
    }
    GlslVal::from_components(&flat[..dims])
}

fn map_unary(val: GlslVal, f: fn(f32) -> f32) -> GlslVal {
    match val {
        GlslVal::Int(v) => GlslVal::Int(f(v as f32) as i32),
        other => {
            let c: Vec<f32> = other.components().into_iter().map(f).collect();
            GlslVal::from_components(&c)
        }
    }
}

fn map_binary_comp(a: GlslVal, b: GlslVal, f: fn(f32, f32) -> f32) -> GlslVal {
    let ca = a.components();
    let cb = b.components();
    let n = ca.len().max(cb.len());
    let out: Vec<f32> = (0..n)
        .map(|i| f(ca[i % ca.len()], cb[i % cb.len()]))
        .collect();
    GlslVal::from_components(&out)
}

fn eval_binary(op: BinaryOp, a: GlslVal, b: GlslVal) -> GlslVal {
    match op {
        BinaryOp::Mul => match (a, b) {
            (GlslVal::Mat4(m), GlslVal::Vec4(v)) => GlslVal::Vec4(mat4_mul_vec4(&m, v)),
            (GlslVal::Mat4(m1), GlslVal::Mat4(m2)) => GlslVal::Mat4(mat4_mul_mat4(&m1, &m2)),
            (GlslVal::Int(x), GlslVal::Int(y)) => GlslVal::Int(x.wrapping_mul(y)),
            _ => map_binary_comp(a, b, |x, y| x * y),
        },
        BinaryOp::Add => match (a, b) {
            (GlslVal::Int(x), GlslVal::Int(y)) => GlslVal::Int(x.wrapping_add(y)),
            _ => map_binary_comp(a, b, |x, y| x + y),
        },
        BinaryOp::Sub => match (a, b) {
            (GlslVal::Int(x), GlslVal::Int(y)) => GlslVal::Int(x.wrapping_sub(y)),
            _ => map_binary_comp(a, b, |x, y| x - y),
        },
        BinaryOp::Div => match (a, b) {
            (GlslVal::Int(x), GlslVal::Int(y)) if y != 0 => GlslVal::Int(x / y),
            _ => map_binary_comp(a, b, |x, y| x / y),
        },
        BinaryOp::Lt => GlslVal::Bool(a.as_f32() < b.as_f32()),
        BinaryOp::Le => GlslVal::Bool(a.as_f32() <= b.as_f32()),
        BinaryOp::Gt => GlslVal::Bool(a.as_f32() > b.as_f32()),
        BinaryOp::Ge => GlslVal::Bool(a.as_f32() >= b.as_f32()),
        BinaryOp::Eq => GlslVal::Bool(a.as_f32() == b.as_f32()),
        BinaryOp::Ne => GlslVal::Bool(a.as_f32() != b.as_f32()),
        BinaryOp::And => GlslVal::Bool(a.as_bool() && b.as_bool()),
        BinaryOp::Or => GlslVal::Bool(a.as_bool() || b.as_bool()),
    }
}

#[inline]
pub(crate) fn mat4_mul_vec4(m: &[f32; 16], v: [f32; 4]) -> [f32; 4] {
    [
        m[0] * v[0] + m[4] * v[1] + m[8] * v[2] + m[12] * v[3],
        m[1] * v[0] + m[5] * v[1] + m[9] * v[2] + m[13] * v[3],
        m[2] * v[0] + m[6] * v[1] + m[10] * v[2] + m[14] * v[3],
        m[3] * v[0] + m[7] * v[1] + m[11] * v[2] + m[15] * v[3],
    ]
}

fn mat4_mul_mat4(lhs: &[f32; 16], rhs: &[f32; 16]) -> [f32; 16] {
    let mut out = [0.0f32; 16];
    for col in 0..4 {
        for row in 0..4 {
            let mut sum = 0.0f32;
            for k in 0..4 {
                sum += lhs[k * 4 + row] * rhs[col * 4 + k];
            }
            out[col * 4 + row] = sum;
        }
    }
    out
}

#[derive(Debug, Clone)]
pub(crate) enum FastFragProgram {
    ColorTimesTexture {
        color_varying: String,
        uv_varying: String,
        sampler_uniform: String,
    },
    TextureOnly {
        uv_varying: String,
        sampler_uniform: String,
    },
    ColorOnly {
        color_varying: String,
    },
    UniformColor {
        color_uniform: String,
    },
}

pub(crate) fn detect_fast_frag(ast: &ShaderAst) -> Option<FastFragProgram> {
    let main_fn = ast.functions.get("main")?;
    if main_fn.body.len() != 1 {
        return None;
    }
    let Stmt::Assign {
        target,
        swizzle: None,
        op: AssignOp::Set,
        value,
    } = &main_fn.body[0]
    else {
        return None;
    };
    if target != "gl_FragColor" {
        return None;
    }
    let is_varying = |n: &str| ast.varyings.iter().any(|v| v.name == n);
    let is_uniform = |n: &str| ast.uniforms.iter().any(|u| u.name == n);
    let extract_tex = |expr: &Expr| -> Option<(String, String)> {
        if let Expr::Call { name, args } = expr {
            if matches!(name.as_str(), "texture2D" | "texture") && args.len() == 2 {
                if let (Expr::Ident(samp), Expr::Ident(uv)) = (&args[0], &args[1]) {
                    if is_uniform(samp) && is_varying(uv) {
                        return Some((samp.clone(), uv.clone()));
                    }
                }
            }
        }
        None
    };
    match value {
        Expr::Binary {
            op: BinaryOp::Mul,
            lhs,
            rhs,
        } => {
            if let (Expr::Ident(col), Some((samp, uv))) = (lhs.as_ref(), extract_tex(rhs)) {
                if is_varying(col) {
                    return Some(FastFragProgram::ColorTimesTexture {
                        color_varying: col.clone(),
                        uv_varying: uv,
                        sampler_uniform: samp,
                    });
                }
            }
            if let (Some((samp, uv)), Expr::Ident(col)) = (extract_tex(lhs), rhs.as_ref()) {
                if is_varying(col) {
                    return Some(FastFragProgram::ColorTimesTexture {
                        color_varying: col.clone(),
                        uv_varying: uv,
                        sampler_uniform: samp,
                    });
                }
            }
            None
        }
        Expr::Ident(name) if is_varying(name) => Some(FastFragProgram::ColorOnly {
            color_varying: name.clone(),
        }),
        Expr::Ident(name) if is_uniform(name) => Some(FastFragProgram::UniformColor {
            color_uniform: name.clone(),
        }),
        other => extract_tex(other).map(|(samp, uv)| FastFragProgram::TextureOnly {
            uv_varying: uv,
            sampler_uniform: samp,
        }),
    }
}
