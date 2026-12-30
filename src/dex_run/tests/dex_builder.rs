use super::helpers::{write_test_u32, write_test_uleb128};

const DEX_HEADER_SIZE: usize = 0x70;
const ACC_PUBLIC: u32 = 0x1;
const ACC_STATIC: u32 = 0x8;
const ACC_VOLATILE: u32 = 0x40;
const ACC_NATIVE: u32 = 0x100;
const ACC_ENUM: u32 = 0x4000;
const ACC_CONSTRUCTOR: u32 = 0x10000;
const ENUM: &str = "Ljava/lang/Enum;";
const NO_INDEX: u32 = u32::MAX;

#[derive(Clone)]
pub(super) enum Op {
    Sget(u8, &'static str),
    Sput(u8, &'static str),
    SputObject(u8, &'static str),
    MulLit8(u8, u8, i8),
    AddLit8(u8, u8, i8),
    InvokeDirectSuperInit(u8),
    Const4(u8, i8),
    ConstWide16(u8, i16),
    ConstString(u8, &'static str),
    InvokeVirtual {
        owner: &'static str,
        name: &'static str,
        return_type: &'static str,
        parameters: &'static [&'static str],
        registers: &'static [u8],
    },
    InvokeSuper {
        owner: &'static str,
        name: &'static str,
        return_type: &'static str,
        parameters: &'static [&'static str],
        registers: &'static [u8],
    },
    InvokeStatic {
        owner: &'static str,
        name: &'static str,
        return_type: &'static str,
        parameters: &'static [&'static str],
        registers: &'static [u8],
    },
    MoveResult(u8),
    MoveResultObject(u8),
    Return(u8),
    ReturnObject(u8),
    ReturnVoid,
}

fn method_key(owner: &str, name: &str, return_type: &str, parameters: &[&str]) -> String {
    format!("{owner}.{name}({}){return_type}", parameters.concat())
}

#[derive(Default)]
struct Refs {
    strings: Vec<(&'static str, u16)>,
    methods: std::collections::HashMap<String, u16>,
}

pub(super) struct TestMethod {
    pub(super) name: &'static str,
    pub(super) return_type: &'static str,
    pub(super) parameters: &'static [&'static str],
    pub(super) constructor: bool,
    pub(super) registers: u16,
    pub(super) code: Vec<Op>,
}

pub(super) struct TestClass {
    pub(super) descriptor: &'static str,
    pub(super) superclass: &'static str,
    pub(super) static_fields: &'static [(&'static str, &'static str)],
    pub(super) methods: Vec<TestMethod>,
}

impl TestClass {
    fn is_static(&self, method: &TestMethod) -> bool {
        self.superclass == ENUM && method.name == "values"
    }

    fn is_direct(&self, method: &TestMethod) -> bool {
        method.constructor || self.is_static(method)
    }
}

#[derive(Default)]
struct Tables {
    strings: Vec<String>,
    types: Vec<u32>,
    protos: Vec<(u32, u32, Vec<u16>)>,
    fields: Vec<(u16, u16, u32)>,
    methods: Vec<(u16, u16, u32)>,
}

impl Tables {
    fn string(&mut self, text: &str) -> u32 {
        if let Some(index) = self.strings.iter().position(|known| known == text) {
            return index as u32;
        }
        self.strings.push(text.to_owned());
        (self.strings.len() - 1) as u32
    }

    fn type_id(&mut self, descriptor: &str) -> u16 {
        let string = self.string(descriptor);
        if let Some(index) = self.types.iter().position(|known| *known == string) {
            return index as u16;
        }
        self.types.push(string);
        (self.types.len() - 1) as u16
    }

    fn proto(&mut self, return_type: &str, parameters: &[&str]) -> u16 {
        let mut shorty = String::new();
        shorty.push(shorty_char(return_type));
        for parameter in parameters {
            shorty.push(shorty_char(parameter));
        }
        let shorty = self.string(&shorty);
        let return_type = u32::from(self.type_id(return_type));
        let parameters: Vec<u16> = parameters.iter().map(|p| self.type_id(p)).collect();
        self.protos.push((shorty, return_type, parameters));
        (self.protos.len() - 1) as u16
    }

    fn field(&mut self, class: u16, type_descriptor: &str, name: &str) -> u16 {
        let type_id = self.type_id(type_descriptor);
        let name = self.string(name);
        self.fields.push((class, type_id, name));
        (self.fields.len() - 1) as u16
    }

    fn method(&mut self, class: u16, return_type: &str, parameters: &[&str], name: &str) -> u16 {
        let proto = self.proto(return_type, parameters);
        let name = self.string(name);
        self.methods.push((class, proto, name));
        (self.methods.len() - 1) as u16
    }
}

fn shorty_char(descriptor: &str) -> char {
    match descriptor.as_bytes()[0] {
        b'L' | b'[' => 'L',
        other => other as char,
    }
}

fn encode(op: &Op, fields: &[(&str, u16)], super_init: u16, refs: &Refs, out: &mut Vec<u16>) {
    let field_index = |name: &str| {
        fields
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, index)| *index)
            .expect("field is declared by the test class")
    };
    match op {
        Op::Sget(register, name) => {
            out.push((u16::from(*register) << 8) | 0x60);
            out.push(field_index(name));
        }
        Op::Sput(register, name) => {
            out.push((u16::from(*register) << 8) | 0x67);
            out.push(field_index(name));
        }
        Op::SputObject(register, name) => {
            out.push((u16::from(*register) << 8) | 0x69);
            out.push(field_index(name));
        }
        Op::MulLit8(destination, source, literal) => {
            out.push((u16::from(*destination) << 8) | 0xda);
            out.push((u16::from(*literal as u8) << 8) | u16::from(*source));
        }
        Op::AddLit8(destination, source, literal) => {
            out.push((u16::from(*destination) << 8) | 0xd8);
            out.push((u16::from(*literal as u8) << 8) | u16::from(*source));
        }
        Op::InvokeDirectSuperInit(register) => {
            out.push((1 << 12) | 0x70);
            out.push(super_init);
            out.push(u16::from(*register));
        }
        Op::Const4(register, literal) => {
            out.push((u16::from(*literal as u8 & 0x0f) << 12) | (u16::from(*register) << 8) | 0x12);
        }
        Op::ConstWide16(register, literal) => {
            out.push((u16::from(*register) << 8) | 0x16);
            out.push(*literal as u16);
        }
        Op::ConstString(register, text) => {
            let index = refs
                .strings
                .iter()
                .find(|(known, _)| known == text)
                .map(|(_, index)| *index)
                .expect("string is registered before encoding");
            out.push((u16::from(*register) << 8) | 0x1a);
            out.push(index);
        }
        Op::InvokeVirtual {
            owner,
            name,
            return_type,
            parameters,
            registers,
        }
        | Op::InvokeSuper {
            owner,
            name,
            return_type,
            parameters,
            registers,
        }
        | Op::InvokeStatic {
            owner,
            name,
            return_type,
            parameters,
            registers,
        } => {
            let index = refs.methods[&method_key(owner, name, return_type, parameters)];
            let register =
                |position: usize| u16::from(registers.get(position).copied().unwrap_or(0));
            let opcode = match op {
                Op::InvokeStatic { .. } => 0x71,
                Op::InvokeSuper { .. } => 0x6f,
                _ => 0x6e,
            };
            out.push(((registers.len() as u16) << 12) | (register(4) << 8) | opcode);
            out.push(index);
            out.push((register(3) << 12) | (register(2) << 8) | (register(1) << 4) | register(0));
        }
        Op::MoveResult(register) => out.push((u16::from(*register) << 8) | 0x0a),
        Op::MoveResultObject(register) => out.push((u16::from(*register) << 8) | 0x0c),
        Op::Return(register) => out.push((u16::from(*register) << 8) | 0x0f),
        Op::ReturnObject(register) => out.push((u16::from(*register) << 8) | 0x11),
        Op::ReturnVoid => out.push(0x000e),
    }
}

pub(super) fn build_dex(class: &TestClass) -> Vec<u8> {
    build_dex_with_instance_fields(class, &[])
}

pub(super) fn build_dex_with_instance_fields(
    class: &TestClass,
    instance_fields: &[(&str, &str, bool)],
) -> Vec<u8> {
    let mut tables = Tables::default();
    let class_type = tables.type_id(class.descriptor);
    let super_type = tables.type_id(class.superclass);

    let static_field_ids: Vec<(&str, u16)> = class
        .static_fields
        .iter()
        .map(|(name, type_descriptor)| (*name, tables.field(class_type, type_descriptor, name)))
        .collect();
    let instance_field_ids: Vec<u16> = instance_fields
        .iter()
        .map(|(name, type_descriptor, _)| tables.field(class_type, type_descriptor, name))
        .collect();
    let mut method_ids = Vec::new();
    for method in &class.methods {
        method_ids.push(tables.method(
            class_type,
            method.return_type,
            method.parameters,
            method.name,
        ));
    }
    let super_init = tables.method(super_type, "V", &[], "<init>");
    let mut refs = Refs::default();
    for op in class.methods.iter().flat_map(|method| &method.code) {
        match op {
            Op::ConstString(_, text) => {
                let index = tables.string(text) as u16;
                refs.strings.push((text, index));
            }
            Op::InvokeVirtual {
                owner,
                name,
                return_type,
                parameters,
                ..
            }
            | Op::InvokeSuper {
                owner,
                name,
                return_type,
                parameters,
                ..
            }
            | Op::InvokeStatic {
                owner,
                name,
                return_type,
                parameters,
                ..
            } => {
                let owner_type = tables.type_id(owner);
                let index = tables.method(owner_type, return_type, parameters, name);
                refs.methods
                    .insert(method_key(owner, name, return_type, parameters), index);
            }
            _ => {}
        }
    }

    let mut data = vec![0u8; DEX_HEADER_SIZE];
    let mut type_list_offsets = Vec::new();
    let protos = std::mem::take(&mut tables.protos);
    for (_, _, parameters) in &protos {
        if parameters.is_empty() {
            type_list_offsets.push(0u32);
            continue;
        }
        while data.len() % 4 != 0 {
            data.push(0);
        }
        type_list_offsets.push(data.len() as u32);
        data.extend_from_slice(&(parameters.len() as u32).to_le_bytes());
        for parameter in parameters {
            data.extend_from_slice(&parameter.to_le_bytes());
        }
    }
    while data.len() % 4 != 0 {
        data.push(0);
    }

    let mut string_offsets = Vec::new();
    for text in &tables.strings {
        string_offsets.push(data.len() as u32);
        write_test_uleb128(&mut data, text.len() as u32);
        data.extend_from_slice(text.as_bytes());
        data.push(0);
    }

    let mut code_offsets = Vec::new();
    for method in &class.methods {
        while data.len() % 4 != 0 {
            data.push(0);
        }
        if method.code.is_empty() {
            code_offsets.push(0);
            continue;
        }
        code_offsets.push(data.len() as u32);
        let mut code = Vec::new();
        for op in &method.code {
            encode(op, &static_field_ids, super_init, &refs, &mut code);
        }
        let ins = method.parameters.len() as u16 + u16::from(!class.is_static(method));
        data.extend_from_slice(&method.registers.to_le_bytes());
        data.extend_from_slice(&ins.to_le_bytes());
        data.extend_from_slice(&1u16.to_le_bytes());
        data.extend_from_slice(&0u16.to_le_bytes());
        data.extend_from_slice(&0u32.to_le_bytes());
        data.extend_from_slice(&(code.len() as u32).to_le_bytes());
        for word in code {
            data.extend_from_slice(&word.to_le_bytes());
        }
    }

    let direct: Vec<usize> = (0..class.methods.len())
        .filter(|index| class.is_direct(&class.methods[*index]))
        .collect();
    let virtual_methods: Vec<usize> = (0..class.methods.len())
        .filter(|index| !class.is_direct(&class.methods[*index]))
        .collect();
    let class_data_off = data.len() as u32;
    write_test_uleb128(&mut data, class.static_fields.len() as u32);
    write_test_uleb128(&mut data, instance_fields.len() as u32);
    write_test_uleb128(&mut data, direct.len() as u32);
    write_test_uleb128(&mut data, virtual_methods.len() as u32);
    let mut previous = 0u32;
    for (_, index) in &static_field_ids {
        write_test_uleb128(&mut data, u32::from(*index) - previous);
        write_test_uleb128(&mut data, ACC_PUBLIC | ACC_STATIC);
        previous = u32::from(*index);
    }
    let mut previous = 0u32;
    for (index, (_, _, volatile)) in instance_field_ids.iter().zip(instance_fields) {
        write_test_uleb128(&mut data, u32::from(*index) - previous);
        let volatile_flag = if *volatile { ACC_VOLATILE } else { 0 };
        write_test_uleb128(&mut data, ACC_PUBLIC | volatile_flag);
        previous = u32::from(*index);
    }
    for list in [&direct, &virtual_methods] {
        let mut previous = 0u32;
        for position in list {
            let index = u32::from(method_ids[*position]);
            write_test_uleb128(&mut data, index - previous);
            let method = &class.methods[*position];
            let flags = if method.constructor {
                ACC_PUBLIC | ACC_CONSTRUCTOR
            } else if class.is_static(method) {
                ACC_PUBLIC | ACC_STATIC
            } else {
                ACC_PUBLIC
            };
            let native = if method.code.is_empty() {
                ACC_NATIVE
            } else {
                0
            };
            write_test_uleb128(&mut data, flags | native);
            write_test_uleb128(&mut data, code_offsets[*position]);
            previous = index;
        }
    }
    while data.len() % 4 != 0 {
        data.push(0);
    }

    let string_ids_off = data.len();
    for offset in &string_offsets {
        data.extend_from_slice(&offset.to_le_bytes());
    }
    let type_ids_off = data.len();
    for string in &tables.types {
        data.extend_from_slice(&string.to_le_bytes());
    }
    let proto_ids_off = data.len();
    for (index, (shorty, return_type, _)) in protos.iter().enumerate() {
        data.extend_from_slice(&shorty.to_le_bytes());
        data.extend_from_slice(&return_type.to_le_bytes());
        data.extend_from_slice(&type_list_offsets[index].to_le_bytes());
    }
    let field_ids_off = data.len();
    for (class_index, type_index, name) in &tables.fields {
        data.extend_from_slice(&class_index.to_le_bytes());
        data.extend_from_slice(&type_index.to_le_bytes());
        data.extend_from_slice(&name.to_le_bytes());
    }
    let method_ids_off = data.len();
    for (class_index, proto_index, name) in &tables.methods {
        data.extend_from_slice(&class_index.to_le_bytes());
        data.extend_from_slice(&proto_index.to_le_bytes());
        data.extend_from_slice(&name.to_le_bytes());
    }
    let class_defs_off = data.len();
    for value in [
        u32::from(class_type),
        if class.superclass == ENUM {
            ACC_PUBLIC | ACC_ENUM
        } else {
            ACC_PUBLIC
        },
        u32::from(super_type),
        0,
        NO_INDEX,
        0,
        class_data_off,
        0,
    ] {
        data.extend_from_slice(&value.to_le_bytes());
    }

    let file_size = data.len() as u32;
    data[0..8].copy_from_slice(b"dex\n035\0");
    write_test_u32(&mut data, 32, file_size);
    write_test_u32(&mut data, 36, DEX_HEADER_SIZE as u32);
    write_test_u32(&mut data, 40, 0x1234_5678);
    write_test_u32(&mut data, 56, tables.strings.len() as u32);
    write_test_u32(&mut data, 60, string_ids_off as u32);
    write_test_u32(&mut data, 64, tables.types.len() as u32);
    write_test_u32(&mut data, 68, type_ids_off as u32);
    write_test_u32(&mut data, 72, protos.len() as u32);
    write_test_u32(&mut data, 76, proto_ids_off as u32);
    write_test_u32(&mut data, 80, tables.fields.len() as u32);
    write_test_u32(&mut data, 84, field_ids_off as u32);
    write_test_u32(&mut data, 88, tables.methods.len() as u32);
    write_test_u32(&mut data, 92, method_ids_off as u32);
    write_test_u32(&mut data, 96, 1);
    write_test_u32(&mut data, 100, class_defs_off as u32);
    write_test_u32(&mut data, 104, file_size - DEX_HEADER_SIZE as u32);
    write_test_u32(&mut data, 108, DEX_HEADER_SIZE as u32);
    data
}
