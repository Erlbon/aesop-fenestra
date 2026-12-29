use std::collections::HashMap;
use std::fmt::Write as _;

use super::context::{ActiveSymbol, ProgramObject};
use super::glsl::{
    AssignOp, BinaryOp, Expr, FunctionDef, GlslType, GlslVal, ShaderAst, Stmt, UnaryOp,
};

#[derive(Debug, Clone)]
pub(crate) struct UniformFieldLayout {
    pub(crate) location: u32,
    pub(crate) ty: GlslType,
    pub(crate) offset: usize,
}

#[derive(Debug, Clone)]
pub(crate) struct SamplerBindingLayout {
    pub(crate) name: String,
    pub(crate) location: u32,
    pub(crate) texture_binding: u32,
    pub(crate) sampler_binding: u32,
}

#[derive(Debug, Clone)]
pub(crate) struct CompiledWgslProgram {
    pub(crate) vertex_wgsl: String,
    pub(crate) fragment_wgsl: String,
    pub(crate) uniform_buffer_size: usize,
    pub(crate) uniform_fields: Vec<UniformFieldLayout>,
    pub(crate) samplers: Vec<SamplerBindingLayout>,
}

pub(crate) const ALPHA_MODE_DISABLED: f32 = 0.0;
pub(crate) const ALPHA_MODE_NEVER: f32 = 1.0;
pub(crate) const ALPHA_MODE_LESS: f32 = 2.0;
pub(crate) const ALPHA_MODE_EQUAL: f32 = 3.0;
pub(crate) const ALPHA_MODE_LEQUAL: f32 = 4.0;
pub(crate) const ALPHA_MODE_GREATER: f32 = 5.0;
pub(crate) const ALPHA_MODE_NOTEQUAL: f32 = 6.0;
pub(crate) const ALPHA_MODE_GEQUAL: f32 = 7.0;
pub(crate) const ALPHA_MODE_ALWAYS: f32 = 8.0;

pub(crate) fn compile_program_to_wgsl(
    program: &ProgramObject,
) -> Result<CompiledWgslProgram, String> {
    let (Some(vs_ast), Some(fs_ast)) = (&program.vertex_ast, &program.fragment_ast) else {
        return Err("program is missing vertex or fragment AST".to_owned());
    };

    let mut uniform_fields = Vec::new();
    let mut samplers = Vec::new();
    let mut uniform_struct = String::from(
        "struct _WdUniforms {\n  @align(16) _wd_alpha_cfg: vec4<f32>,\n  @align(16) _wd_fb_size: vec4<f32>,\n",
    );
    let mut offset = 32usize;
    let mut next_binding = 1u32;

    let mut uniform_types: HashMap<String, GlslType> = HashMap::new();
    let mut sampler_names: HashMap<String, String> = HashMap::new();

    for u in &program.active_uniforms {
        uniform_types.insert(u.name.clone(), u.ty);
        if u.ty == GlslType::Sampler2D {
            let safe = sanitize_ident(&u.name);
            let texture_binding = next_binding;
            let sampler_binding = next_binding + 1;
            next_binding += 2;
            sampler_names.insert(u.name.clone(), safe);
            samplers.push(SamplerBindingLayout {
                name: u.name.clone(),
                location: u.location,
                texture_binding,
                sampler_binding,
            });
            continue;
        }
        let field_name = sanitize_ident(&u.name);
        let (wgsl_ty, byte_size) = uniform_field_wgsl_type(u.ty);
        let _ = writeln!(uniform_struct, "  @align(16) {field_name}: {wgsl_ty},");
        uniform_fields.push(UniformFieldLayout {
            location: u.location,
            ty: u.ty,
            offset,
        });
        offset += byte_size;
    }
    uniform_struct.push_str("}\n@group(0) @binding(0) var<uniform> _wd_u: _WdUniforms;\n");

    let mut sampler_decls = String::new();
    for s in &samplers {
        let safe = sanitize_ident(&s.name);
        let _ = writeln!(
            sampler_decls,
            "@group(0) @binding({}) var _wd_tex_{safe}: texture_2d<f32>;",
            s.texture_binding
        );
        let _ = writeln!(
            sampler_decls,
            "@group(0) @binding({}) var _wd_smp_{safe}: sampler;",
            s.sampler_binding
        );
    }

    let mut varying_locs: HashMap<String, (u32, GlslType)> = HashMap::new();
    for (idx, v) in vs_ast.varyings.iter().enumerate() {
        varying_locs.insert(v.name.clone(), (idx as u32, v.ty));
    }

    let vertex_wgsl = emit_vertex_wgsl(
        vs_ast,
        &program.active_attribs,
        &uniform_struct,
        &sampler_decls,
        &uniform_types,
        &sampler_names,
        &varying_locs,
    );
    let fragment_wgsl = emit_fragment_wgsl(
        fs_ast,
        &uniform_struct,
        &sampler_decls,
        &uniform_types,
        &sampler_names,
        &varying_locs,
    );

    Ok(CompiledWgslProgram {
        vertex_wgsl,
        fragment_wgsl,
        uniform_buffer_size: offset,
        uniform_fields,
        samplers,
    })
}

pub(crate) fn pack_uniform_buffer(
    compiled: &CompiledWgslProgram,
    program: &ProgramObject,
    alpha_mode: f32,
    alpha_ref: f32,
    fb_width: u32,
    fb_height: u32,
    out: &mut Vec<u8>,
) {
    out.clear();
    out.resize(compiled.uniform_buffer_size, 0);
    write_vec4(out, 0, [alpha_mode, alpha_ref, 0.0, 0.0]);
    write_vec4(out, 16, [fb_width as f32, fb_height as f32, 0.0, 0.0]);

    for field in &compiled.uniform_fields {
        let val = program
            .uniform_values
            .get(&field.location)
            .copied()
            .unwrap_or_else(|| field.ty.default_val());
        match field.ty {
            GlslType::Float => write_f32(out, field.offset, val.as_f32()),
            GlslType::Int => write_i32(out, field.offset, val.as_i32()),
            GlslType::Bool => write_u32(out, field.offset, u32::from(val.as_bool())),
            GlslType::Vec2 => {
                let v = match val {
                    GlslVal::Vec2(v) => v,
                    other => {
                        let a = other.as_vec4();
                        [a[0], a[1]]
                    }
                };
                write_f32(out, field.offset, v[0]);
                write_f32(out, field.offset + 4, v[1]);
            }
            GlslType::Vec3 => {
                let v = match val {
                    GlslVal::Vec3(v) => v,
                    other => {
                        let a = other.as_vec4();
                        [a[0], a[1], a[2]]
                    }
                };
                write_f32(out, field.offset, v[0]);
                write_f32(out, field.offset + 4, v[1]);
                write_f32(out, field.offset + 8, v[2]);
            }
            GlslType::Vec4 => write_vec4(out, field.offset, val.as_vec4()),
            GlslType::Mat2 => {
                let m = match val {
                    GlslVal::Mat4(m) => [m[0], m[1], m[4], m[5]],
                    other => other.as_vec4(),
                };
                write_vec4(out, field.offset, m);
            }
            GlslType::Mat3 => {
                let m = match val {
                    GlslVal::Mat4(m) => m,
                    _ => [
                        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0,
                        1.0,
                    ],
                };
                for col in 0..3 {
                    let base = field.offset + col * 16;
                    write_f32(out, base, m[col * 4]);
                    write_f32(out, base + 4, m[col * 4 + 1]);
                    write_f32(out, base + 8, m[col * 4 + 2]);
                }
            }
            GlslType::Mat4 => {
                let m = match val {
                    GlslVal::Mat4(m) => m,
                    _ => [
                        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0,
                        1.0,
                    ],
                };
                for col in 0..4 {
                    write_vec4(
                        out,
                        field.offset + col * 16,
                        [m[col * 4], m[col * 4 + 1], m[col * 4 + 2], m[col * 4 + 3]],
                    );
                }
            }
            GlslType::Sampler2D | GlslType::Void => {}
        }
    }
}

fn write_f32(buf: &mut [u8], off: usize, v: f32) {
    buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
}

fn write_i32(buf: &mut [u8], off: usize, v: i32) {
    buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
}

fn write_u32(buf: &mut [u8], off: usize, v: u32) {
    buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
}

fn write_vec4(buf: &mut [u8], off: usize, v: [f32; 4]) {
    for (i, c) in v.into_iter().enumerate() {
        write_f32(buf, off + i * 4, c);
    }
}

fn uniform_field_wgsl_type(ty: GlslType) -> (&'static str, usize) {
    match ty {
        GlslType::Float => ("f32", 16),
        GlslType::Int => ("i32", 16),
        GlslType::Bool => ("u32", 16),
        GlslType::Vec2 => ("vec2<f32>", 16),
        GlslType::Vec3 => ("vec3<f32>", 16),
        GlslType::Vec4 | GlslType::Mat2 => ("vec4<f32>", 16),
        GlslType::Mat3 => ("mat3x3<f32>", 48),
        GlslType::Mat4 => ("mat4x4<f32>", 64),
        GlslType::Sampler2D | GlslType::Void => ("f32", 16),
    }
}

fn wgsl_type(ty: GlslType) -> &'static str {
    match ty {
        GlslType::Void => "",
        GlslType::Float => "f32",
        GlslType::Int => "i32",
        GlslType::Bool => "bool",
        GlslType::Vec2 => "vec2<f32>",
        GlslType::Vec3 => "vec3<f32>",
        GlslType::Vec4 => "vec4<f32>",
        GlslType::Mat2 => "mat2x2<f32>",
        GlslType::Mat3 => "mat3x3<f32>",
        GlslType::Mat4 => "mat4x4<f32>",
        GlslType::Sampler2D => "i32",
    }
}

fn sanitize_ident(name: &str) -> String {
    format!("_u_{name}")
}

fn map_swizzle(mask: &str) -> String {
    mask.bytes()
        .map(|b| match b {
            b's' => 'x',
            b't' => 'y',
            b'p' => 'z',
            b'q' => 'w',
            other => other as char,
        })
        .collect()
}

struct EmitCtx<'a> {
    uniform_types: &'a HashMap<String, GlslType>,
    sampler_names: &'a HashMap<String, String>,
    functions: &'a HashMap<String, FunctionDef>,
    is_fragment: bool,
}

impl<'a> EmitCtx<'a> {
    fn emit_ident(&self, name: &str) -> String {
        match name {
            "gl_Position" => "_wd_gl_pos".to_owned(),
            "gl_FragColor" => "_wd_gl_frag_color".to_owned(),
            "gl_FragCoord" => {
                "vec4<f32>(_wd_frag_pos.x, _wd_u._wd_fb_size.y - _wd_frag_pos.y, _wd_frag_pos.z, _wd_frag_pos.w)".to_owned()
            }
            _ => {
                if let Some(&ty) = self.uniform_types.get(name) {
                    let safe = sanitize_ident(name);
                    match ty {
                        GlslType::Bool => format!("(_wd_u.{safe} != 0u)"),
                        GlslType::Mat2 => {
                            format!("mat2x2<f32>(_wd_u.{safe}.xy, _wd_u.{safe}.zw)")
                        }
                        _ => format!("_wd_u.{safe}"),
                    }
                } else {
                    sanitize_ident(name)
                }
            }
        }
    }

    fn emit_expr(&self, expr: &Expr) -> String {
        match expr {
            Expr::Float(v) => format_wgsl_f32(*v),
            Expr::Int(v) => format!("{v}"),
            Expr::Bool(b) => {
                if *b {
                    "true".to_owned()
                } else {
                    "false".to_owned()
                }
            }
            Expr::Ident(name) => self.emit_ident(name),
            Expr::Swizzle { base, mask } => {
                format!("({}).{}", self.emit_expr(base), map_swizzle(mask))
            }
            Expr::Unary { op, expr } => match op {
                UnaryOp::Neg => format!("(-({}))", self.emit_expr(expr)),
                UnaryOp::Not => format!("(!({}))", self.emit_expr(expr)),
            },
            Expr::Binary { op, lhs, rhs } => {
                let op_str = match op {
                    BinaryOp::Add => "+",
                    BinaryOp::Sub => "-",
                    BinaryOp::Mul => "*",
                    BinaryOp::Div => "/",
                    BinaryOp::Lt => "<",
                    BinaryOp::Le => "<=",
                    BinaryOp::Gt => ">",
                    BinaryOp::Ge => ">=",
                    BinaryOp::Eq => "==",
                    BinaryOp::Ne => "!=",
                    BinaryOp::And => "&&",
                    BinaryOp::Or => "||",
                };
                format!(
                    "(({}) {op_str} ({}))",
                    self.emit_expr(lhs),
                    self.emit_expr(rhs)
                )
            }
            Expr::Ternary {
                cond,
                then_expr,
                else_expr,
            } => format!(
                "select(({}), ({}), ({}))",
                self.emit_expr(else_expr),
                self.emit_expr(then_expr),
                self.emit_expr(cond)
            ),
            Expr::Call { name, args } => self.emit_call(name, args),
        }
    }

    fn emit_call(&self, name: &str, args: &[Expr]) -> String {
        if matches!(name, "texture2D" | "texture") && args.len() >= 2 {
            let sampler_safe = match &args[0] {
                Expr::Ident(s_name) => self.sampler_names.get(s_name).cloned(),
                _ => None,
            };
            if let Some(safe) = sampler_safe {
                let uv = self.emit_expr(&args[1]);
                return format!("textureSampleLevel(_wd_tex_{safe}, _wd_smp_{safe}, ({uv}), 0.0)");
            }
            return "vec4<f32>(0.0, 0.0, 0.0, 1.0)".to_owned();
        }
        if name == "mod" && args.len() >= 2 {
            let x = self.emit_expr(&args[0]);
            let y = self.emit_expr(&args[1]);
            return format!("(({x}) - ({y}) * floor(({x}) / ({y})))");
        }
        let emitted_args: Vec<String> = args.iter().map(|a| self.emit_expr(a)).collect();
        let joined = emitted_args.join(", ");
        let target = match name {
            "float" => "f32".to_owned(),
            "int" => "i32".to_owned(),
            "bool" => "bool".to_owned(),
            "vec2" => "vec2<f32>".to_owned(),
            "vec3" => "vec3<f32>".to_owned(),
            "vec4" => "vec4<f32>".to_owned(),
            "mat2" => "mat2x2<f32>".to_owned(),
            "mat3" => "mat3x3<f32>".to_owned(),
            "mat4" => "mat4x4<f32>".to_owned(),
            "inversesqrt" => "inverseSqrt".to_owned(),
            "atan" if args.len() == 2 => "atan2".to_owned(),
            "mix" | "clamp" | "min" | "max" | "abs" | "floor" | "ceil" | "fract" | "sin"
            | "cos" | "tan" | "asin" | "acos" | "atan" | "sqrt" | "pow" | "exp" | "exp2"
            | "log" | "log2" | "dot" | "cross" | "length" | "distance" | "normalize"
            | "reflect" | "refract" | "step" | "smoothstep" | "sign" | "radians" | "degrees" => {
                name.to_owned()
            }
            other if self.functions.contains_key(other) => sanitize_ident(other),
            other => other.to_owned(),
        };
        format!("{target}({joined})")
    }

    fn emit_stmt_inline(&self, stmt: &Stmt) -> String {
        match stmt {
            Stmt::VarDecl { name, ty, init } => {
                let safe = sanitize_ident(name);
                let ty_s = wgsl_type(*ty);
                if let Some(init_e) = init {
                    format!("var {safe}: {ty_s} = {}", self.emit_expr(init_e))
                } else {
                    format!("var {safe}: {ty_s}")
                }
            }
            Stmt::Assign {
                target,
                swizzle,
                op,
                value,
            } => {
                let lhs = self.emit_ident(target);
                let lhs_full = match swizzle {
                    Some(mask) => format!("{lhs}.{}", map_swizzle(mask)),
                    None => lhs,
                };
                let op_s = match op {
                    AssignOp::Set => "=",
                    AssignOp::Add => "+=",
                    AssignOp::Sub => "-=",
                    AssignOp::Mul => "*=",
                    AssignOp::Div => "/=",
                };
                format!("{lhs_full} {op_s} {}", self.emit_expr(value))
            }
            Stmt::Expr(e) => format!("_ = {}", self.emit_expr(e)),
            _ => String::new(),
        }
    }

    fn emit_stmts(&self, stmts: &[Stmt], out: &mut String, indent: usize) {
        let pad = " ".repeat(indent);
        for stmt in stmts {
            match stmt {
                Stmt::Assign {
                    target,
                    swizzle: Some(mask),
                    op,
                    value,
                } if mask.len() > 1 => {
                    let lhs = self.emit_ident(target);
                    let mask = map_swizzle(mask);
                    let value = self.emit_expr(value);
                    let value = match op {
                        AssignOp::Set => value,
                        AssignOp::Add => format!("{lhs}.{mask} + ({value})"),
                        AssignOp::Sub => format!("{lhs}.{mask} - ({value})"),
                        AssignOp::Mul => format!("{lhs}.{mask} * ({value})"),
                        AssignOp::Div => format!("{lhs}.{mask} / ({value})"),
                    };
                    let _ = writeln!(out, "{pad}{{");
                    let _ = writeln!(out, "{pad}  let _wd_swizzle = {value};");
                    for (from, to) in "xyzw".chars().zip(mask.chars()) {
                        let _ = writeln!(out, "{pad}  {lhs}.{to} = _wd_swizzle.{from};");
                    }
                    let _ = writeln!(out, "{pad}}}");
                }
                Stmt::VarDecl { .. } | Stmt::Assign { .. } => {
                    let _ = writeln!(out, "{pad}{};", self.emit_stmt_inline(stmt));
                }
                Stmt::Expr(e) => {
                    let _ = writeln!(out, "{pad}_ = {};", self.emit_expr(e));
                }
                Stmt::If {
                    cond,
                    then_branch,
                    else_branch,
                } => {
                    let _ = writeln!(out, "{pad}if ({}) {{", self.emit_expr(cond));
                    self.emit_stmts(then_branch, out, indent + 2);
                    if else_branch.is_empty() {
                        let _ = writeln!(out, "{pad}}}");
                    } else {
                        let _ = writeln!(out, "{pad}}} else {{");
                        self.emit_stmts(else_branch, out, indent + 2);
                        let _ = writeln!(out, "{pad}}}");
                    }
                }
                Stmt::For {
                    init,
                    cond,
                    step,
                    body,
                } => {
                    let init_s = init
                        .as_deref()
                        .map(|s| self.emit_stmt_inline(s))
                        .unwrap_or_default();
                    let cond_s = cond.as_ref().map(|e| self.emit_expr(e)).unwrap_or_default();
                    let step_s = step
                        .as_deref()
                        .map(|s| self.emit_stmt_inline(s))
                        .unwrap_or_default();
                    let _ = writeln!(out, "{pad}for ({init_s}; {cond_s}; {step_s}) {{");
                    self.emit_stmts(body, out, indent + 2);
                    let _ = writeln!(out, "{pad}}}");
                }
                Stmt::Return(expr) => {
                    if let Some(e) = expr {
                        let _ = writeln!(out, "{pad}return {};", self.emit_expr(e));
                    } else {
                        let _ = writeln!(out, "{pad}return;");
                    }
                }
                Stmt::Discard => {
                    if self.is_fragment {
                        let _ = writeln!(out, "{pad}discard;");
                    }
                }
            }
        }
    }

    fn emit_main(&self, ast: &ShaderAst, out: &mut String) {
        out.push_str("fn _wd_main() {\n");
        if let Some(main_fn) = ast.functions.get("main") {
            self.emit_stmts(&main_fn.body, out, 2);
        }
        out.push_str("}\n");
    }

    fn emit_helper_functions(&self, ast: &ShaderAst, out: &mut String) {
        let mut names: Vec<&String> = ast
            .functions
            .keys()
            .filter(|n| n.as_str() != "main")
            .collect();
        names.sort();
        for name in names {
            let func = &ast.functions[name];
            let safe = sanitize_ident(name);
            let params: Vec<String> = func
                .params
                .iter()
                .enumerate()
                .map(|(i, (pname, pty))| {
                    let p = if pname.is_empty() {
                        format!("_p{i}")
                    } else {
                        sanitize_ident(pname)
                    };
                    format!("{p}: {}", wgsl_type(*pty))
                })
                .collect();
            let has_ret = has_value_return(&func.body);
            if has_ret {
                let _ = writeln!(out, "fn {safe}({}) -> vec4<f32> {{", params.join(", "));
            } else {
                let _ = writeln!(out, "fn {safe}({}) {{", params.join(", "));
            }
            self.emit_stmts(&func.body, out, 2);
            out.push_str("}\n");
        }
    }
}

fn has_value_return(stmts: &[Stmt]) -> bool {
    for stmt in stmts {
        match stmt {
            Stmt::Return(Some(_)) => return true,
            Stmt::If {
                then_branch,
                else_branch,
                ..
            } => {
                if has_value_return(then_branch) || has_value_return(else_branch) {
                    return true;
                }
            }
            Stmt::For { body, .. } => {
                if has_value_return(body) {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

fn format_wgsl_f32(v: f32) -> String {
    if !v.is_finite() {
        return "0.0".to_owned();
    }
    let s = format!("{v:?}");
    if s.contains('.') || s.contains('e') || s.contains('E') {
        s
    } else {
        format!("{s}.0")
    }
}

fn emit_vertex_wgsl(
    vs_ast: &ShaderAst,
    active_attribs: &[ActiveSymbol],
    uniform_struct: &str,
    sampler_decls: &str,
    uniform_types: &HashMap<String, GlslType>,
    sampler_names: &HashMap<String, String>,
    varying_locs: &HashMap<String, (u32, GlslType)>,
) -> String {
    let mut out = String::new();
    out.push_str(uniform_struct);
    out.push_str(sampler_decls);

    out.push_str("struct _WdVertIn {\n");
    for attr in active_attribs {
        let safe = sanitize_ident(&attr.name);
        let _ = writeln!(out, "  @location({}) {safe}: vec4<f32>,", attr.location);
    }
    out.push_str("}\n");

    out.push_str("struct _WdVertOut {\n  @builtin(position) _pos: vec4<f32>,\n");
    for v in &vs_ast.varyings {
        let (loc, ty) = varying_locs[&v.name];
        let safe = sanitize_ident(&v.name);
        let _ = writeln!(out, "  @location({loc}) {safe}: {},", wgsl_type(ty));
    }
    out.push_str("}\n");

    out.push_str("var<private> _wd_gl_pos: vec4<f32> = vec4<f32>(0.0, 0.0, 0.0, 1.0);\n");
    for attr in active_attribs {
        let safe = sanitize_ident(&attr.name);
        let _ = writeln!(out, "var<private> {safe}: {};", wgsl_type(attr.ty));
    }
    for v in &vs_ast.varyings {
        let safe = sanitize_ident(&v.name);
        let _ = writeln!(out, "var<private> {safe}: {};", wgsl_type(v.ty));
    }
    for (gname, gty, _) in &vs_ast.globals {
        let safe = sanitize_ident(gname);
        let _ = writeln!(out, "var<private> {safe}: {};", wgsl_type(*gty));
    }

    let ctx = EmitCtx {
        uniform_types,
        sampler_names,
        functions: &vs_ast.functions,
        is_fragment: false,
    };
    ctx.emit_helper_functions(vs_ast, &mut out);
    ctx.emit_main(vs_ast, &mut out);

    if active_attribs.is_empty() {
        out.push_str("@vertex\nfn vs_main() -> _WdVertOut {\n");
    } else {
        out.push_str("@vertex\nfn vs_main(_in: _WdVertIn) -> _WdVertOut {\n");
    }
    for attr in active_attribs {
        let safe = sanitize_ident(&attr.name);
        let extract = match attr.ty {
            GlslType::Float => format!("_in.{safe}.x"),
            GlslType::Vec2 => format!("_in.{safe}.xy"),
            GlslType::Vec3 => format!("_in.{safe}.xyz"),
            _ => format!("_in.{safe}"),
        };
        let _ = writeln!(out, "  {safe} = {extract};");
    }
    for (gname, _, ginit) in &vs_ast.globals {
        if let Some(init_e) = ginit {
            let safe = sanitize_ident(gname);
            let _ = writeln!(out, "  {safe} = {};", ctx.emit_expr(init_e));
        }
    }
    out.push_str("  _wd_main();\n");
    // cite: frameworks-base android_opengl_GLES20.cpp#glViewport, glDepthRangef
    out.push_str(
        "  var _out: _WdVertOut;\n  _out._pos = vec4<f32>(_wd_gl_pos.x, _wd_gl_pos.y, _wd_gl_pos.z * 0.5 + _wd_gl_pos.w * 0.5, _wd_gl_pos.w);\n",
    );
    for v in &vs_ast.varyings {
        let safe = sanitize_ident(&v.name);
        let _ = writeln!(out, "  _out.{safe} = {safe};");
    }
    out.push_str("  return _out;\n}\n");
    out
}

fn emit_fragment_wgsl(
    fs_ast: &ShaderAst,
    uniform_struct: &str,
    sampler_decls: &str,
    uniform_types: &HashMap<String, GlslType>,
    sampler_names: &HashMap<String, String>,
    varying_locs: &HashMap<String, (u32, GlslType)>,
) -> String {
    let mut out = String::new();
    out.push_str(uniform_struct);
    out.push_str(sampler_decls);

    out.push_str("struct _WdFragIn {\n  @builtin(position) _pos: vec4<f32>,\n");
    for v in &fs_ast.varyings {
        if let Some(&(loc, ty)) = varying_locs.get(&v.name) {
            let safe = sanitize_ident(&v.name);
            let _ = writeln!(out, "  @location({loc}) {safe}: {},", wgsl_type(ty));
        }
    }
    out.push_str("}\n");

    out.push_str("var<private> _wd_frag_pos: vec4<f32> = vec4<f32>(0.0);\n");
    out.push_str("var<private> _wd_gl_frag_color: vec4<f32> = vec4<f32>(0.0, 0.0, 0.0, 1.0);\n");
    for v in &fs_ast.varyings {
        let safe = sanitize_ident(&v.name);
        let _ = writeln!(out, "var<private> {safe}: {};", wgsl_type(v.ty));
    }
    for (gname, gty, _) in &fs_ast.globals {
        let safe = sanitize_ident(gname);
        let _ = writeln!(out, "var<private> {safe}: {};", wgsl_type(*gty));
    }

    let ctx = EmitCtx {
        uniform_types,
        sampler_names,
        functions: &fs_ast.functions,
        is_fragment: true,
    };
    ctx.emit_helper_functions(fs_ast, &mut out);
    ctx.emit_main(fs_ast, &mut out);

    out.push_str("@fragment\nfn fs_main(_in: _WdFragIn) -> @location(0) vec4<f32> {\n");
    out.push_str("  _wd_frag_pos = _in._pos;\n");
    for v in &fs_ast.varyings {
        if varying_locs.contains_key(&v.name) {
            let safe = sanitize_ident(&v.name);
            let _ = writeln!(out, "  {safe} = _in.{safe};");
        }
    }
    for (gname, _, ginit) in &fs_ast.globals {
        if let Some(init_e) = ginit {
            let safe = sanitize_ident(gname);
            let _ = writeln!(out, "  {safe} = {};", ctx.emit_expr(init_e));
        }
    }
    out.push_str("  _wd_main();\n");
    // cite: frameworks-base com_google_android_gles_jni_GLImpl.cpp#glAlphaFunc
    out.push_str(
        "  let _am = _wd_u._wd_alpha_cfg.x;\n\
         \x20 if (_am > 0.5) {\n\
         \x20   let _a = _wd_gl_frag_color.a;\n\
         \x20   let _ar = _wd_u._wd_alpha_cfg.y;\n\
         \x20   var _pass = true;\n\
         \x20   if (_am < 1.5) { _pass = false; }\n\
         \x20   else if (_am < 2.5) { _pass = (_a < _ar); }\n\
         \x20   else if (_am < 3.5) { _pass = (_a == _ar); }\n\
         \x20   else if (_am < 4.5) { _pass = (_a <= _ar); }\n\
         \x20   else if (_am < 5.5) { _pass = (_a > _ar); }\n\
         \x20   else if (_am < 6.5) { _pass = (_a != _ar); }\n\
         \x20   else if (_am < 7.5) { _pass = (_a >= _ar); }\n\
         \x20   if (!_pass) { discard; }\n\
         \x20 }\n\
         \x20 return _wd_gl_frag_color;\n}\n",
    );
    out
}
