pub(crate) mod audio_device;
pub(crate) mod audio_manager;
pub(crate) mod audio_record;
pub(crate) mod audio_track;
pub(crate) mod codec_events;
pub(crate) mod codec_list;
pub(crate) mod media_codec;
pub(crate) mod media_extractor;
pub(crate) mod media_player;
pub(crate) mod session;
pub(crate) mod sound_pool;
pub(crate) mod spatializer;

use std::rc::Rc;

use crate::audio::{
    decode_audio_slice, probe_audio_stream, AudioDecodeError, DecodedClip, ProbedAudioStream,
    SharedByteSlice,
};
use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::FrameworkCall;

pub(crate) fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

pub(crate) fn return_self(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(call.arg(0).cloned().map(DexExecutionResult::Value))
}

pub(crate) fn dex_value_as_f32(value: &DexValue, fallback: f32) -> f32 {
    match value {
        DexValue::Float(v) => *v,
        DexValue::Int(bits) => f32::from_bits(*bits as u32),
        _ => fallback,
    }
}

pub(crate) fn unpack_two_longs(args: &[DexValue]) -> Option<(i64, i64)> {
    match args {
        [DexValue::Long(a_lo), DexValue::Long(a_hi), DexValue::Long(b_lo), DexValue::Long(b_hi)]
            if a_lo == a_hi && b_lo == b_hi =>
        {
            Some((*a_lo, *b_lo))
        }
        [a, b] => Some((dex_value_as_i64(a)?, dex_value_as_i64(b)?)),
        _ => None,
    }
}

fn dex_value_as_i64(value: &DexValue) -> Option<i64> {
    match value {
        DexValue::Long(v) => Some(*v),
        DexValue::Int(v) => Some(i64::from(*v)),
        _ => None,
    }
}

pub(crate) fn ext_hint_from_path(path: &str) -> Option<String> {
    path.rsplit('.')
        .next()
        .filter(|ext| ext.len() <= 8)
        .map(str::to_owned)
}

pub(crate) fn throw_io_exception(call: &FrameworkCall<'_>, message: &str) -> DexExecutionResult {
    let exception = call.alloc_object("Ljava/io/IOException;");
    let detail_field = DexFieldId {
        class_descriptor: "Ljava/lang/Throwable;".to_owned(),
        name: "detailMessage".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
    };
    let _ = call.write_field(
        &exception,
        &detail_field,
        DexValue::String(Rc::from(message)),
    );
    DexExecutionResult::Throw(exception)
}

pub(crate) fn resolve_asset_fd_slice(
    call: &FrameworkCall<'_>,
    afd: &DexValue,
) -> Option<(SharedByteSlice, Option<String>)> {
    let key = call.value_identity_key(afd);
    let state = call.resources().asset_fds.get(&key).cloned()?;
    let slice = SharedByteSlice::from_arc(state.bytes, 0, -1);
    Some((slice, ext_hint_from_path(&state.asset_path)))
}

pub(crate) fn resolve_file_descriptor_slice(
    call: &FrameworkCall<'_>,
    fd: &DexValue,
    offset: i64,
    length: i64,
) -> Option<(SharedByteSlice, Option<String>)> {
    let key = call.value_identity_key(fd);
    let state = call.resources().file_descriptors.get(&key).cloned()?;
    let slice = SharedByteSlice::from_arc(state.bytes, offset, length);
    Some((slice, ext_hint_from_path(&state.asset_path)))
}

pub(crate) fn resolve_raw_resource_slice(
    call: &FrameworkCall<'_>,
    res_id: i32,
) -> Result<Option<(SharedByteSlice, Option<String>)>> {
    let Some((path, bytes)) = call.vm().read_raw_resource_with_path(res_id)? else {
        return Ok(None);
    };
    Ok(Some((
        SharedByteSlice::from_vec(bytes),
        ext_hint_from_path(&path),
    )))
}

pub(crate) fn resolve_path_slice(
    call: &FrameworkCall<'_>,
    path: &str,
) -> Option<(SharedByteSlice, Option<String>)> {
    let ext = ext_hint_from_path(path);
    if let Some(fs) = call.vm().guest_filesystem() {
        if let Ok(resolved) = fs.resolve(
            path,
            crate::external_storage::ExternalStorageAccess::Read,
            call.vm().external_storage_policy(),
        ) {
            if let Ok(bytes) = resolved.read() {
                return Some((SharedByteSlice::from_vec(bytes), ext));
            }
        }
    }
    if let Some(apk) = call.vm().cached_apk() {
        let stripped = path.trim_start_matches('/');
        if let Ok(Some(bytes)) = apk.read_optional_file(stripped) {
            return Some((SharedByteSlice::from_arc(bytes, 0, -1), ext));
        }
        let asset = format!("assets/{stripped}");
        if let Ok(Some(bytes)) = apk.read_optional_file(&asset) {
            return Some((SharedByteSlice::from_arc(bytes, 0, -1), ext));
        }
    }
    None
}

pub(crate) fn decode_clip_from_slice(
    slice: SharedByteSlice,
    hint: Option<&str>,
) -> Option<DecodedClip> {
    match decode_audio_slice(slice, hint) {
        Ok(clip) => Some(clip),
        Err(err) => {
            crate::trace::event(
                "audio",
                format!("clip decode failed (hint={hint:?}): {err}"),
            );
            None
        }
    }
}

pub(crate) fn probe_stream_from_slice(
    slice: SharedByteSlice,
    hint: Option<&str>,
) -> std::result::Result<ProbedAudioStream, AudioDecodeError> {
    match probe_audio_stream(slice, hint) {
        Ok(stream) => Ok(stream),
        Err(err) => {
            crate::trace::event(
                "audio",
                format!("stream probe failed (hint={hint:?}): {err}"),
            );
            Err(err)
        }
    }
}
