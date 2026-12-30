use std::collections::HashMap;

use windows_sys::Win32::System::Memory::{
    VirtualAlloc, VirtualFree, VirtualProtect, MEM_COMMIT, MEM_RELEASE, MEM_RESERVE,
    PAGE_EXECUTE_READ, PAGE_READWRITE,
};

const EM_X86_64: u64 = 62;
const PT_LOAD: u64 = 1;
const PT_DYNAMIC: u64 = 2;
const PT_TLS: u64 = 7;
const PF_X: u64 = 1;
const DT_NULL: u64 = 0;
const DT_PLTRELSZ: u64 = 2;
const DT_HASH: u64 = 4;
const DT_STRTAB: u64 = 5;
const DT_SYMTAB: u64 = 6;
const DT_RELA: u64 = 7;
const DT_RELASZ: u64 = 8;
const DT_REL: u64 = 17;
const DT_JMPREL: u64 = 23;
const DT_INIT_ARRAY: u64 = 25;
const DT_INIT_ARRAYSZ: u64 = 27;
const DT_RELR: u64 = 36;
const DT_ANDROID_REL: u64 = 0x6000_000f;
const DT_ANDROID_RELA: u64 = 0x6000_0011;
const DT_ANDROID_RELR: u64 = 0x6fff_e000;
const DT_GNU_HASH: u64 = 0x6fff_fef5;
const R_X86_64_NONE: u64 = 0;
const R_X86_64_64: u64 = 1;
const R_X86_64_GLOB_DAT: u64 = 6;
const R_X86_64_JUMP_SLOT: u64 = 7;
const R_X86_64_RELATIVE: u64 = 8;
const SYMBOL_SIZE: u64 = 24;
const RELA_SIZE: u64 = 24;
const STB_WEAK: u8 = 2;
const MAXIMUM_IMAGE: u64 = 1 << 30;

type Result<T> = std::result::Result<T, String>;

pub(super) struct LoadedImage {
    exports: HashMap<String, usize>,
    pub(super) initializers: Vec<usize>,
}

impl LoadedImage {
    pub(super) fn symbol(&self, name: &str) -> Option<usize> {
        self.exports.get(name).copied()
    }
}

struct Segment {
    flags: u64,
    offset: u64,
    address: u64,
    file_size: u64,
    memory_size: u64,
}

struct Symbol {
    name: String,
    value: u64,
    defined: bool,
    weak: bool,
}

struct Mapping {
    base: *mut u8,
    size: u64,
    keep: bool,
}

impl Drop for Mapping {
    fn drop(&mut self) {
        if !self.keep {
            unsafe { VirtualFree(self.base.cast(), 0, MEM_RELEASE) };
        }
    }
}

impl Mapping {
    fn new(size: u64) -> Result<Self> {
        let base = unsafe {
            VirtualAlloc(
                std::ptr::null(),
                size as usize,
                MEM_COMMIT | MEM_RESERVE,
                PAGE_READWRITE,
            )
        };
        if base.is_null() {
            return Err("out of memory".to_owned());
        }
        Ok(Self {
            base: base.cast(),
            size,
            keep: false,
        })
    }

    fn pointer(&self, address: u64, length: u64) -> Result<*mut u8> {
        if address
            .checked_add(length)
            .is_none_or(|end| end > self.size)
        {
            return Err("address outside the library".to_owned());
        }
        Ok(unsafe { self.base.add(address as usize) })
    }

    fn read(&self, address: u64, length: u64) -> Result<u64> {
        let mut bytes = [0u8; 8];
        unsafe {
            std::ptr::copy_nonoverlapping(
                self.pointer(address, length)?,
                bytes.as_mut_ptr(),
                length as usize,
            );
        }
        Ok(u64::from_le_bytes(bytes))
    }

    fn write_word(&self, address: u64, value: u64) -> Result<()> {
        unsafe {
            self.pointer(address, 8)?
                .cast::<u64>()
                .write_unaligned(value)
        };
        Ok(())
    }

    fn string(&self, address: u64) -> Result<String> {
        let mut bytes = Vec::new();
        for offset in 0.. {
            match self.read(address + offset, 1)? as u8 {
                0 => break,
                byte => bytes.push(byte),
            }
        }
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }
}

fn field(file: &[u8], offset: u64, length: usize) -> Result<u64> {
    let start = usize::try_from(offset).map_err(|_| "truncated library".to_owned())?;
    let bytes = start
        .checked_add(length)
        .and_then(|end| file.get(start..end))
        .ok_or_else(|| "truncated library".to_owned())?;
    let mut word = [0u8; 8];
    word[..length].copy_from_slice(bytes);
    Ok(u64::from_le_bytes(word))
}

// cite: art elf_file.cc#Load
pub(super) fn load(file: &[u8], import: impl Fn(&str) -> Option<usize>) -> Result<LoadedImage> {
    if file.get(..6) != Some(b"\x7fELF\x02\x01") || field(file, 18, 2)? != EM_X86_64 {
        return Err("not a 64-bit x86_64 ELF library".to_owned());
    }
    let header_offset = field(file, 32, 8)?;
    let header_size = field(file, 54, 2)?;
    let mut segments = Vec::new();
    let mut dynamic = None;
    for index in 0..field(file, 56, 2)? {
        let at = header_offset.saturating_add(index * header_size);
        let kind = field(file, at, 4)?;
        let segment = Segment {
            flags: field(file, at + 4, 4)?,
            offset: field(file, at + 8, 8)?,
            address: field(file, at + 16, 8)?,
            file_size: field(file, at + 32, 8)?,
            memory_size: field(file, at + 40, 8)?,
        };
        match kind {
            PT_LOAD => segments.push(segment),
            PT_DYNAMIC => dynamic = Some(segment),
            PT_TLS => return Err("thread-local storage is not supported".to_owned()),
            _ => {}
        }
    }
    let dynamic = dynamic.ok_or_else(|| "library has no dynamic section".to_owned())?;
    let size = segments
        .iter()
        .map(|segment| segment.address.saturating_add(segment.memory_size))
        .max()
        .filter(|size| (1..=MAXIMUM_IMAGE).contains(size))
        .ok_or_else(|| "library has no loadable segments".to_owned())?;
    let mut mapping = Mapping::new(size)?;
    for segment in &segments {
        let bytes = segment
            .offset
            .checked_add(segment.file_size)
            .and_then(|end| file.get(segment.offset as usize..end as usize))
            .ok_or_else(|| "truncated library".to_owned())?;
        let target = mapping.pointer(segment.address, segment.file_size)?;
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), target, bytes.len()) };
    }

    let mut tags = HashMap::new();
    for offset in (0..dynamic.memory_size).step_by(16) {
        let tag = mapping.read(dynamic.address + offset, 8)?;
        if tag == DT_NULL {
            break;
        }
        tags.insert(tag, mapping.read(dynamic.address + offset + 8, 8)?);
    }
    for unsupported in [
        DT_REL,
        DT_RELR,
        DT_ANDROID_REL,
        DT_ANDROID_RELA,
        DT_ANDROID_RELR,
    ] {
        if tags.contains_key(&unsupported) {
            return Err(format!(
                "relocation table {unsupported:#x} is not supported"
            ));
        }
    }
    let tag = |tag: u64| tags.get(&tag).copied();
    let symbol_table = tag(DT_SYMTAB).ok_or_else(|| "library has no symbols".to_owned())?;
    let string_table = tag(DT_STRTAB).ok_or_else(|| "library has no symbols".to_owned())?;

    let count = symbol_count(&mapping, tag(DT_HASH), tag(DT_GNU_HASH))?;
    let mut symbols = Vec::new();
    for index in 0..count {
        let at = symbol_table + index * SYMBOL_SIZE;
        symbols.push(Symbol {
            name: mapping.string(string_table + mapping.read(at, 4)?)?,
            weak: (mapping.read(at + 4, 1)? as u8 >> 4) == STB_WEAK,
            defined: mapping.read(at + 6, 2)? != 0,
            value: mapping.read(at + 8, 8)?,
        });
    }

    let base = mapping.base as u64;
    let resolve = |index: u64| -> Result<u64> {
        let symbol = symbols
            .get(index as usize)
            .ok_or_else(|| "symbol index outside the table".to_owned())?;
        if symbol.defined {
            return Ok(base + symbol.value);
        }
        match import(&symbol.name) {
            Some(address) => Ok(address as u64),
            None if symbol.weak || index == 0 => Ok(0),
            None => Err(format!("cannot locate symbol \"{}\"", symbol.name)),
        }
    };
    for (table, length) in [
        (tag(DT_RELA), tag(DT_RELASZ)),
        (tag(DT_JMPREL), tag(DT_PLTRELSZ)),
    ] {
        let (Some(table), Some(length)) = (table, length) else {
            continue;
        };
        for offset in (0..length).step_by(RELA_SIZE as usize) {
            let target = mapping.read(table + offset, 8)?;
            let info = mapping.read(table + offset + 8, 8)?;
            let addend = mapping.read(table + offset + 16, 8)?;
            let value = match info & 0xffff_ffff {
                R_X86_64_NONE => continue,
                R_X86_64_RELATIVE => base.wrapping_add(addend),
                R_X86_64_64 | R_X86_64_GLOB_DAT | R_X86_64_JUMP_SLOT => {
                    resolve(info >> 32)?.wrapping_add(addend)
                }
                other => return Err(format!("relocation kind {other} is not supported")),
            };
            mapping.write_word(target, value)?;
        }
    }

    let mut initializers = Vec::new();
    if let (Some(table), Some(length)) = (tag(DT_INIT_ARRAY), tag(DT_INIT_ARRAYSZ)) {
        for offset in (0..length).step_by(8) {
            let function = mapping.read(table + offset, 8)?;
            if function != 0 && function != u64::MAX {
                initializers.push(function as usize);
            }
        }
    }

    for segment in segments.iter().filter(|segment| segment.flags & PF_X != 0) {
        let start = mapping.pointer(segment.address, segment.memory_size)?;
        let mut previous = 0;
        let protected = unsafe {
            VirtualProtect(
                start.cast(),
                segment.memory_size as usize,
                PAGE_EXECUTE_READ,
                &mut previous,
            )
        };
        if protected == 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
    }

    let exports = symbols
        .into_iter()
        .filter(|symbol| symbol.defined && !symbol.name.is_empty())
        .map(|symbol| (symbol.name, (base + symbol.value) as usize))
        .collect();
    mapping.keep = true;
    Ok(LoadedImage {
        exports,
        initializers,
    })
}

fn symbol_count(mapping: &Mapping, hash: Option<u64>, gnu_hash: Option<u64>) -> Result<u64> {
    if let Some(hash) = hash {
        return mapping.read(hash + 4, 4);
    }
    let table = gnu_hash.ok_or_else(|| "library has no symbol hash table".to_owned())?;
    let bucket_count = mapping.read(table, 4)?;
    let first_hashed = mapping.read(table + 4, 4)?;
    let bloom_words = mapping.read(table + 8, 4)?;
    let buckets = table + 16 + bloom_words * 8;
    let mut last = 0;
    for bucket in 0..bucket_count {
        last = last.max(mapping.read(buckets + bucket * 4, 4)?);
    }
    if last < first_hashed {
        return Ok(first_hashed);
    }
    let chains = buckets + bucket_count * 4;
    while mapping.read(chains + (last - first_hashed) * 4, 4)? & 1 == 0 {
        last += 1;
    }
    Ok(last + 1)
}
