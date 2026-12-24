use std::collections::HashMap;
use std::io::Cursor;

use flate2::{Compress, Compression, Decompress, FlushCompress, FlushDecompress, Status};
use zip::ZipArchive;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::framework::java::io::streams::bytes_in_range;
use crate::framework::java::net::errors;
use crate::framework::java_calls::export;
use crate::framework::javax::net::ssl::values::{byte_array, field, string_array, text_of};
use crate::framework::state::{Deflating, Inflating, ZipContents, ZipMember};
use crate::framework::{methods, FrameworkCall, HandlerResult, MethodSpec};

const INFLATER: &str = "Ljava/util/zip/Inflater;";
const DEFLATER: &str = "Ljava/util/zip/Deflater;";
const ZIP_FILE: &str = "Ljava/util/zip/ZipFile;";

const CRC32_POLYNOMIAL: u32 = 0xedb8_8320;
const ADLER32_MODULUS: u32 = 65521;

pub(crate) const NATIVES: &[(&str, &[MethodSpec])] = &[
    // cite: libcore CRC32.java#update, updateBytes0
    (
        "Ljava/util/zip/CRC32;",
        methods![
            "update" "(II)I" => |call| checksum_of_byte(call, crc32),
            "updateBytes0" "(I[BII)I" => |call| checksum_of_bytes(call, crc32),
        ],
    ),
    // cite: libcore Adler32.java#update, updateBytes
    (
        "Ljava/util/zip/Adler32;",
        methods![
            "update" "(II)I" => |call| checksum_of_byte(call, adler32),
            "updateBytes" "(I[BII)I" => |call| checksum_of_bytes(call, adler32),
        ],
    ),
    // cite: libcore Inflater.java#init, inflateBytes, getAdler, reset, end
    (
        INFLATER,
        methods![
            "init" "(Z)J" => inflater_init,
            "inflateBytes" "(J[BII)I" => inflate,
            "getAdler" "(J)I" => |call| inflater(call, |stream| stream.adler as i32),
            "reset" "(J)V" => inflater_reset,
            "end" "(J)V" => |call| {
                let id = handle(call, 0);
                Ok(id.map(|id| {
                    call.collections_mut().inflaters.remove(&id);
                    DexExecutionResult::Void
                }))
            },
        ],
    ),
    // cite: libcore Deflater.java#init, deflateBytes, getAdler, reset, end
    (
        DEFLATER,
        methods![
            "init" "(IIZ)J" => deflater_init,
            "deflateBytes" "(J[BIII)I" => deflate,
            "getAdler" "(J)I" => |call| {
                let id = handle(call, 0);
                let collections = call.collections();
                Ok(id
                    .and_then(|id| collections.deflaters.get(&id))
                    .map(|stream| DexExecutionResult::Int(stream.adler as i32)))
            },
            "reset" "(J)V" => deflater_reset,
            "end" "(J)V" => |call| {
                let id = handle(call, 0);
                Ok(id.map(|id| {
                    call.collections_mut().deflaters.remove(&id);
                    DexExecutionResult::Void
                }))
            },
        ],
    ),
    // cite: libcore ZipFile.java#initIDs, open, close, getTotal, startsWithLOC, getCommentBytes, getEntry, getNextEntry, freeEntry, read, getEntryTime, getEntryCrc, getEntryCSize, getEntrySize, getEntryMethod, getEntryFlag, getEntryBytes
    (
        ZIP_FILE,
        methods![
            "initIDs" "()V" => |_| Ok(Some(DexExecutionResult::Void)),
            "open" "(Ljava/lang/String;IJZ)J" => zip_open,
            "close" "(J)V" => zip_close,
            "getTotal" "(J)I" => |call| zip(call, |zip| DexExecutionResult::Int(zip.members.len() as i32)),
            "startsWithLOC" "(J)Z" => |call| zip(call, |zip| {
                DexExecutionResult::Int(i32::from(zip.bytes.starts_with(b"PK\x03\x04")))
            }),
            "getCommentBytes" "(J)[B" => zip_comment,
            "getEntry" "(J[BZ)J" => zip_get_entry,
            "getNextEntry" "(JI)J" => zip_next_entry,
            "freeEntry" "(JJ)V" => zip_free_entry,
            "read" "(JJJ[BII)I" => zip_read,
            "getEntryTime" "(J)J" => |call| member(call, |zip, member| long(zip.word(member.header + 12))),
            "getEntryCrc" "(J)J" => |call| member(call, |zip, member| long(zip.word(member.header + 16))),
            "getEntryCSize" "(J)J" => |call| member(call, |_, member| long(member.compressed_size)),
            "getEntrySize" "(J)J" => |call| member(call, |_, member| long(member.size)),
            "getEntryMethod" "(J)I" => |call| member(call, |zip, member| {
                DexExecutionResult::Int(i32::from(zip.half_word(member.header + 10)))
            }),
            "getEntryFlag" "(J)I" => |call| member(call, |zip, member| {
                DexExecutionResult::Int(i32::from(zip.half_word(member.header + 8)))
            }),
            "getEntryBytes" "(JI)[B" => zip_entry_bytes,
        ],
    ),
    // cite: libcore JarFile.java#getMetaInfEntryNames
    (
        "Ljava/util/jar/JarFile;",
        methods!["getMetaInfEntryNames" "()[Ljava/lang/String;" => meta_inf_names],
    ),
];

fn handle(call: &FrameworkCall<'_>, index: usize) -> Option<i64> {
    match call.arg(index)? {
        DexValue::Long(handle) => Some(*handle),
        _ => None,
    }
}

fn long(value: impl Into<u64>) -> DexExecutionResult {
    DexExecutionResult::Value(DexValue::Long(value.into() as i64))
}

fn store_bytes(call: &FrameworkCall<'_>, array: &DexValue, offset: i32, bytes: &[u8]) {
    for (index, byte) in bytes.iter().enumerate() {
        call.vm().array_set(
            array,
            offset as usize + index,
            DexValue::Int(i32::from(*byte as i8)),
        );
    }
}

fn crc32(crc: u32, bytes: &[u8]) -> u32 {
    let mut value = !crc;
    for byte in bytes {
        value ^= u32::from(*byte);
        for _ in 0..8 {
            value = if value & 1 == 1 {
                (value >> 1) ^ CRC32_POLYNOMIAL
            } else {
                value >> 1
            };
        }
    }
    !value
}

fn adler32(adler: u32, bytes: &[u8]) -> u32 {
    let (mut low, mut high) = (adler & 0xffff, adler >> 16);
    for byte in bytes {
        low = (low + u32::from(*byte)) % ADLER32_MODULUS;
        high = (high + low) % ADLER32_MODULUS;
    }
    high << 16 | low
}

fn checksum_of_byte(call: &mut FrameworkCall<'_>, extend: fn(u32, &[u8]) -> u32) -> HandlerResult {
    let Some([DexValue::Int(value), DexValue::Int(byte)]) = call.args() else {
        return Ok(None);
    };
    let value = extend(*value as u32, &[*byte as u8]);
    Ok(Some(DexExecutionResult::Int(value as i32)))
}

fn checksum_of_bytes(call: &mut FrameworkCall<'_>, extend: fn(u32, &[u8]) -> u32) -> HandlerResult {
    let Some([DexValue::Int(value), array, DexValue::Int(offset), DexValue::Int(length)]) =
        call.args()
    else {
        return Ok(None);
    };
    let bytes = export!(bytes_in_range(call, array, *offset, *length));
    let value = extend(*value as u32, &bytes);
    Ok(Some(DexExecutionResult::Int(value as i32)))
}

struct Input {
    offset: i32,
    bytes: Vec<u8>,
}

fn read_int(call: &FrameworkCall<'_>, receiver: &DexValue, field: &DexFieldId) -> i32 {
    match call.read_field(receiver, field) {
        Some(DexValue::Int(value)) => value,
        _ => 0,
    }
}

macro_rules! input {
    ($call:expr, $receiver:expr, $class:expr) => {{
        let offset = read_int($call, $receiver, &field($class, "off", "I"));
        let length = read_int($call, $receiver, &field($class, "len", "I"));
        let Some(array) = $call.read_field($receiver, &field($class, "buf", "[B")) else {
            return Ok(None);
        };
        Input {
            offset,
            bytes: export!(bytes_in_range($call, &array, offset, length)),
        }
    }};
}

fn use_input(
    call: &FrameworkCall<'_>,
    receiver: &DexValue,
    class: &str,
    input: &Input,
    used: usize,
) {
    let left = (input.bytes.len() - used) as i32;
    let offset = input.offset + used as i32;
    call.write_field(receiver, &field(class, "off", "I"), DexValue::Int(offset));
    call.write_field(receiver, &field(class, "len", "I"), DexValue::Int(left));
}

fn inflater_init(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([DexValue::Int(nowrap)]) = call.args() else {
        return Ok(None);
    };
    let zlib_header = *nowrap == 0;
    let id = call.vm().alloc_object_id() as i64;
    let stream = Inflating {
        stream: Decompress::new(zlib_header),
        zlib_header,
        adler: 1,
    };
    call.collections_mut().inflaters.insert(id, stream);
    Ok(Some(DexExecutionResult::Value(DexValue::Long(id))))
}

fn inflater(call: &mut FrameworkCall<'_>, read: fn(&mut Inflating) -> i32) -> HandlerResult {
    let id = handle(call, 0);
    let mut collections = call.collections_mut();
    Ok(id
        .and_then(|id| collections.inflaters.get_mut(&id))
        .map(|stream| DexExecutionResult::Int(read(stream))))
}

fn inflater_reset(call: &mut FrameworkCall<'_>) -> HandlerResult {
    inflater(call, |inflating| {
        inflating.stream.reset(inflating.zlib_header);
        inflating.adler = 1;
        0
    })
    .map(|done| done.map(|_| DexExecutionResult::Void))
}

fn inflate(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(
        [receiver, DexValue::Long(id), _, output, DexValue::Int(offset), DexValue::Int(length)],
    ) = call.args()
    else {
        return Ok(None);
    };
    let input = input!(call, receiver, INFLATER);
    let mut bytes = vec![0; *length as usize];
    let outcome = {
        let mut collections = call.collections_mut();
        let Some(inflating) = collections.inflaters.get_mut(id) else {
            return Ok(None);
        };
        let stream = &mut inflating.stream;
        let (before_in, before_out) = (stream.total_in(), stream.total_out());
        let status = stream.decompress(&input.bytes, &mut bytes, FlushDecompress::None);
        bytes.truncate((stream.total_out() - before_out) as usize);
        let used = (stream.total_in() - before_in) as usize;
        inflating.adler = adler32(inflating.adler, &bytes);
        status.map(|status| (status, used))
    };
    let (status, used) = match outcome {
        Ok(outcome) => outcome,
        Err(error) => {
            let message = error.to_string();
            let exception = "Ljava/util/zip/DataFormatException;";
            return Ok(Some(errors::throw(call, exception, &message)));
        }
    };
    use_input(call, receiver, INFLATER, &input, used);
    if status == Status::StreamEnd {
        call.write_field(
            receiver,
            &field(INFLATER, "finished", "Z"),
            DexValue::Int(1),
        );
    }
    store_bytes(call, output, *offset, &bytes);
    Ok(Some(DexExecutionResult::Int(bytes.len() as i32)))
}

fn compression(level: i32) -> Compression {
    u32::try_from(level).map_or_else(|_| Compression::default(), Compression::new)
}

fn deflater_init(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([DexValue::Int(level), _, DexValue::Int(nowrap)]) = call.args() else {
        return Ok(None);
    };
    let zlib_header = *nowrap == 0;
    let id = call.vm().alloc_object_id() as i64;
    let stream = Deflating {
        stream: Compress::new(compression(*level), zlib_header),
        zlib_header,
        adler: 1,
    };
    call.collections_mut().deflaters.insert(id, stream);
    Ok(Some(DexExecutionResult::Value(DexValue::Long(id))))
}

fn deflater_reset(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let id = handle(call, 0);
    let mut collections = call.collections_mut();
    let deflating = id.and_then(|id| collections.deflaters.get_mut(&id));
    Ok(deflating.map(|deflating| {
        deflating.stream.reset();
        deflating.adler = 1;
        DexExecutionResult::Void
    }))
}

fn deflate(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(
        [receiver, DexValue::Long(id), _, output, DexValue::Int(offset), DexValue::Int(length), DexValue::Int(flush)],
    ) = call.args()
    else {
        return Ok(None);
    };
    let input = input!(call, receiver, DEFLATER);
    let flush = match flush {
        _ if read_int(call, receiver, &field(DEFLATER, "finish", "Z")) != 0 => {
            FlushCompress::Finish
        }
        2 => FlushCompress::Sync,
        3 => FlushCompress::Full,
        _ => FlushCompress::None,
    };
    let set_params = field(DEFLATER, "setParams", "Z");
    let level = (read_int(call, receiver, &set_params) != 0)
        .then(|| read_int(call, receiver, &field(DEFLATER, "level", "I")));
    let mut bytes = vec![0; *length as usize];
    let outcome = {
        let mut collections = call.collections_mut();
        let Some(deflating) = collections.deflaters.get_mut(id) else {
            return Ok(None);
        };
        if let Some(level) = level.filter(|_| deflating.stream.total_in() == 0) {
            deflating.stream = Compress::new(compression(level), deflating.zlib_header);
        }
        let stream = &mut deflating.stream;
        let (before_in, before_out) = (stream.total_in(), stream.total_out());
        let status = stream.compress(&input.bytes, &mut bytes, flush);
        bytes.truncate((stream.total_out() - before_out) as usize);
        let used = (stream.total_in() - before_in) as usize;
        deflating.adler = adler32(deflating.adler, &input.bytes[..used]);
        status.map(|status| (status, used))
    };
    let (status, used) = match outcome {
        Ok(outcome) => outcome,
        Err(error) => {
            let message = error.to_string();
            return Ok(Some(errors::throw(
                call,
                "Ljava/lang/InternalError;",
                &message,
            )));
        }
    };
    call.write_field(receiver, &set_params, DexValue::Int(0));
    use_input(call, receiver, DEFLATER, &input, used);
    if status == Status::StreamEnd {
        call.write_field(
            receiver,
            &field(DEFLATER, "finished", "Z"),
            DexValue::Int(1),
        );
    }
    store_bytes(call, output, *offset, &bytes);
    Ok(Some(DexExecutionResult::Int(bytes.len() as i32)))
}

impl ZipContents {
    fn read(bytes: Vec<u8>) -> zip::result::ZipResult<Self> {
        let mut archive = ZipArchive::new(Cursor::new(bytes.as_slice()))?;
        let mut members = Vec::with_capacity(archive.len());
        let mut by_name = HashMap::with_capacity(archive.len());
        for index in 0..archive.len() {
            let member = archive.by_index_raw(index)?;
            by_name.insert(member.name_raw().to_vec(), index);
            members.push(ZipMember {
                header: member.central_header_start() as usize,
                data: member.data_start() as usize,
                size: member.size(),
                compressed_size: member.compressed_size(),
            });
        }
        let comment = archive.comment().to_vec();
        Ok(Self {
            bytes,
            comment,
            members,
            by_name,
        })
    }

    fn half_word(&self, at: usize) -> u16 {
        u16::from_le_bytes([self.bytes[at], self.bytes[at + 1]])
    }

    fn word(&self, at: usize) -> u32 {
        u32::from(self.half_word(at)) | u32::from(self.half_word(at + 2)) << 16
    }
}

fn zip_open(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(path) = call.arg(1).and_then(|path| text_of(call, path)) else {
        return Ok(None);
    };
    let bytes = match call.vm().read_guest_file_bytes(&path) {
        Ok(bytes) => bytes,
        Err(exception) => return Ok(Some(DexExecutionResult::Throw(exception))),
    };
    let contents = match ZipContents::read(bytes) {
        Ok(contents) => contents,
        Err(error) => {
            let message = format!("{path}: {error}");
            let exception = "Ljava/util/zip/ZipException;";
            return Ok(Some(errors::throw(call, exception, &message)));
        }
    };
    let id = call.vm().alloc_object_id() as i64;
    call.collections_mut().zip_files.insert(id, contents);
    Ok(Some(DexExecutionResult::Value(DexValue::Long(id))))
}

fn zip_close(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let id = handle(call, 0);
    Ok(id.map(|id| {
        let mut collections = call.collections_mut();
        collections.zip_files.remove(&id);
        collections.zip_entries.retain(|_, (file, _)| *file != id);
        DexExecutionResult::Void
    }))
}

fn zip(
    call: &mut FrameworkCall<'_>,
    read: fn(&ZipContents) -> DexExecutionResult,
) -> HandlerResult {
    let id = handle(call, 0);
    let collections = call.collections();
    Ok(id.and_then(|id| collections.zip_files.get(&id)).map(read))
}

fn member(
    call: &mut FrameworkCall<'_>,
    read: fn(&ZipContents, &ZipMember) -> DexExecutionResult,
) -> HandlerResult {
    let entry = handle(call, 0);
    let collections = call.collections();
    let Some((file, index)) = entry.and_then(|entry| collections.zip_entries.get(&entry)) else {
        return Ok(None);
    };
    let zip = collections.zip_files.get(file);
    Ok(zip.map(|zip| read(zip, &zip.members[*index])))
}

fn bytes_or_null(call: &FrameworkCall<'_>, bytes: &[u8]) -> DexExecutionResult {
    DexExecutionResult::Value(if bytes.is_empty() {
        DexValue::Null
    } else {
        byte_array(call, bytes)
    })
}

fn zip_comment(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let id = handle(call, 0);
    let comment = {
        let collections = call.collections();
        id.and_then(|id| collections.zip_files.get(&id))
            .map(|zip| zip.comment.clone())
    };
    Ok(comment.map(|comment| bytes_or_null(call, &comment)))
}

fn new_entry(call: &FrameworkCall<'_>, file: i64, index: usize) -> DexExecutionResult {
    let entry = call.vm().alloc_object_id() as i64;
    let mut collections = call.collections_mut();
    collections.zip_entries.insert(entry, (file, index));
    DexExecutionResult::Value(DexValue::Long(entry))
}

fn zip_get_entry(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([DexValue::Long(file), _, name, DexValue::Int(add_slash)]) = call.args() else {
        return Ok(None);
    };
    let length = call.vm().array_len(name).unwrap_or(0) as i32;
    let mut name = export!(bytes_in_range(call, name, 0, length));
    let found = {
        let collections = call.collections();
        let Some(zip) = collections.zip_files.get(file) else {
            return Ok(None);
        };
        zip.by_name.get(&name).copied().or_else(|| {
            name.push(b'/');
            (*add_slash != 0)
                .then(|| zip.by_name.get(&name).copied())
                .flatten()
        })
    };
    Ok(Some(match found {
        Some(index) => new_entry(call, *file, index),
        None => DexExecutionResult::Value(DexValue::Long(0)),
    }))
}

fn zip_next_entry(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([DexValue::Long(file), _, DexValue::Int(index)]) = call.args() else {
        return Ok(None);
    };
    Ok(Some(new_entry(call, *file, *index as usize)))
}

fn zip_free_entry(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let entry = handle(call, 2);
    Ok(entry.map(|entry| {
        call.collections_mut().zip_entries.remove(&entry);
        DexExecutionResult::Void
    }))
}

fn zip_read(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(
        [_, _, DexValue::Long(entry), _, DexValue::Long(position), _, output, DexValue::Int(offset), DexValue::Int(length)],
    ) = call.args()
    else {
        return Ok(None);
    };
    let bytes = {
        let collections = call.collections();
        let Some((file, index)) = collections.zip_entries.get(entry) else {
            return Ok(None);
        };
        let Some(zip) = collections.zip_files.get(file) else {
            return Ok(None);
        };
        let member = &zip.members[*index];
        let start = member.data + *position as usize;
        let end = (start + *length as usize).min(member.data + member.compressed_size as usize);
        zip.bytes.get(start..end).unwrap_or_default().to_vec()
    };
    store_bytes(call, output, *offset, &bytes);
    Ok(Some(DexExecutionResult::Int(bytes.len() as i32)))
}

fn zip_entry_bytes(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([DexValue::Long(entry), _, DexValue::Int(kind)]) = call.args() else {
        return Ok(None);
    };
    let bytes = {
        let collections = call.collections();
        let Some((file, index)) = collections.zip_entries.get(entry) else {
            return Ok(None);
        };
        let Some(zip) = collections.zip_files.get(file) else {
            return Ok(None);
        };
        let header = zip.members[*index].header;
        let lengths = [28, 30, 32].map(|at| usize::from(zip.half_word(header + at)));
        let kind = *kind as usize;
        let start = header + 46 + lengths[..kind].iter().sum::<usize>();
        zip.bytes[start..start + lengths[kind]].to_vec()
    };
    Ok(Some(bytes_or_null(call, &bytes)))
}

fn meta_inf_names(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let Some(DexValue::Long(file)) = call.read_field(receiver, &field(ZIP_FILE, "jzfile", "J"))
    else {
        return Ok(None);
    };
    let names: Vec<String> = {
        let collections = call.collections();
        let Some(zip) = collections.zip_files.get(&file) else {
            return Ok(None);
        };
        zip.by_name
            .keys()
            .filter(|name| {
                name.get(..9)
                    .is_some_and(|start| start.eq_ignore_ascii_case(b"META-INF/"))
            })
            .map(|name| String::from_utf8_lossy(name).into_owned())
            .collect()
    };
    Ok(Some(DexExecutionResult::Value(if names.is_empty() {
        DexValue::Null
    } else {
        string_array(call, &names)
    })))
}
