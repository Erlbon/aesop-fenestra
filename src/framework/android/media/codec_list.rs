use std::rc::Rc;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::media::media_codec::throw_exception;
use crate::framework::helpers::reference_descriptor;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, InstanceFieldSpec, MethodSpec,
    ACC_FINAL, ACC_PUBLIC, ACC_STATIC,
};
use crate::media::VideoCodec;

const INFO: &str = "Landroid/media/MediaCodecInfo;";
const CAPABILITIES: &str = "Landroid/media/MediaCodecInfo$CodecCapabilities;";
const VIDEO_CAPABILITIES: &str = "Landroid/media/MediaCodecInfo$VideoCapabilities;";
const AUDIO_CAPABILITIES: &str = "Landroid/media/MediaCodecInfo$AudioCapabilities;";
const PROFILE_LEVEL: &str = "Landroid/media/MediaCodecInfo$CodecProfileLevel;";
const PROFILE_LEVELS: &str = "[Landroid/media/MediaCodecInfo$CodecProfileLevel;";

pub(crate) struct CodecDescription {
    pub(crate) name: &'static str,
    pub(crate) mime: &'static str,
    pub(crate) is_encoder: bool,
    pub(crate) video: Option<VideoCodec>,
}

const fn audio_codec(name: &'static str, mime: &'static str, is_encoder: bool) -> CodecDescription {
    CodecDescription {
        name,
        mime,
        is_encoder,
        video: None,
    }
}

const CODECS: &[CodecDescription] = &[
    audio_codec("c2.ffmpeg.aac.decoder", "audio/mp4a-latm", false),
    audio_codec("c2.ffmpeg.mp3.decoder", "audio/mpeg", false),
    audio_codec("c2.ffmpeg.vorbis.decoder", "audio/vorbis", false),
    audio_codec("c2.ffmpeg.opus.decoder", "audio/opus", false),
    audio_codec("c2.ffmpeg.flac.decoder", "audio/flac", false),
    audio_codec("c2.ffmpeg.raw.decoder", "audio/raw", false),
    audio_codec("c2.ffmpeg.aac.encoder", "audio/mp4a-latm", true),
    CodecDescription {
        name: "c2.ffmpeg.avc.decoder",
        mime: "video/avc",
        is_encoder: false,
        video: Some(VideoCodec::Avc),
    },
    CodecDescription {
        name: "c2.ffmpeg.hevc.decoder",
        mime: "video/hevc",
        is_encoder: false,
        video: Some(VideoCodec::Hevc),
    },
];

pub(crate) fn available_codecs() -> impl Iterator<Item = &'static CodecDescription> {
    CODECS.iter().filter(|codec| match codec.video {
        Some(video) => video.is_available(),
        None => cfg!(all(feature = "media-ffmpeg", not(target_family = "wasm"))),
    })
}

// cite: frameworks-base MediaCodecInfo.java#AVCProfileConstrainedBaseline, AVCProfileBaseline, AVCProfileMain, AVCProfileConstrainedHigh, AVCProfileHigh, AVCProfileHigh10, AVCLevel51, HEVCProfileMain, HEVCProfileMain10, HEVCProfileMainStill, HEVCMainTierLevel51
fn video_profile_levels(video: VideoCodec) -> (&'static [i32], i32) {
    match video {
        VideoCodec::Avc => (&[0x10000, 0x01, 0x02, 0x80000, 0x08, 0x10], 0x8000),
        VideoCodec::Hevc => (&[0x01, 0x02, 0x04], 0x10000),
    }
}

// cite: frameworks-base MediaCodecInfo.java#applyLevelLimits
fn supports_sample_rate(mime: &str, rate: i32) -> Option<bool> {
    Some(match mime {
        "audio/mpeg" => matches!(
            rate,
            8_000 | 11_025 | 12_000 | 16_000 | 22_050 | 24_000 | 32_000 | 44_100 | 48_000
        ),
        "audio/mp4a-latm" => matches!(
            rate,
            7_350
                | 8_000
                | 11_025
                | 12_000
                | 16_000
                | 22_050
                | 24_000
                | 32_000
                | 44_100
                | 48_000
                | 64_000
                | 88_200
                | 96_000
        ),
        "audio/opus" => matches!(rate, 8_000 | 12_000 | 16_000 | 24_000 | 48_000),
        "audio/vorbis" => (8_000..=192_000).contains(&rate),
        "audio/flac" => (1..=655_350).contains(&rate),
        "audio/raw" => (1..=192_000).contains(&rate),
        _ => return None,
    })
}

// cite: frameworks-base MediaCodecInfo.java#MAX_INPUT_CHANNEL_COUNT, applyLevelLimits, applyLimits
fn max_input_channels(mime: &str) -> Option<i32> {
    match mime {
        "audio/mpeg" => Some(2),
        "audio/mp4a-latm" | "audio/vorbis" | "audio/opus" | "audio/flac" => Some(30),
        _ => None,
    }
}

struct VideoLimits {
    block_size: i32,
    max_blocks: i32,
    max_blocks_per_second: i64,
}

// cite: frameworks-base MediaCodecInfo.java#applyLevelLimits, AVCLevel51, HEVCMainTierLevel51
fn video_limits(video: VideoCodec) -> VideoLimits {
    match video {
        VideoCodec::Avc => VideoLimits {
            block_size: 16,
            max_blocks: 36_864,
            max_blocks_per_second: 983_040,
        },
        VideoCodec::Hevc => VideoLimits {
            block_size: 8,
            max_blocks: 8_912_896 >> 6,
            max_blocks_per_second: 60 * (8_912_896 >> 6),
        },
    }
}

const SIZE_ALIGNMENT: i32 = 2;

// cite: frameworks-base MediaCodecInfo.java#supports, initWithPlatformLimits, applyMacroBlockLimits, updateLimits, FRAME_RATE_RANGE
fn supports(limits: &VideoLimits, width: i32, height: i32, rate: Option<f64>) -> bool {
    const MAX_FRAME_RATE: f64 = 960.0;
    let max_length_in_blocks = f64::from(limits.max_blocks * 8).sqrt() as i32;
    let sizes = SIZE_ALIGNMENT..=max_length_in_blocks * limits.block_size;
    let size_fits = |size: i32| sizes.contains(&size) && size % SIZE_ALIGNMENT == 0;
    if !size_fits(width) || !size_fits(height) {
        return false;
    }
    let in_blocks = |size: i32| (size + limits.block_size - 1) / limits.block_size;
    let blocks = in_blocks(width) * in_blocks(height);
    if blocks > limits.max_blocks {
        return false;
    }
    rate.is_none_or(|rate| {
        let blocks_per_second = f64::from(blocks) * rate;
        (0.0..=MAX_FRAME_RATE).contains(&rate)
            && blocks_per_second >= 1.0
            && blocks_per_second.ceil() as i64 <= limits.max_blocks_per_second
    })
}

macro_rules! method {
    ($name:literal, $proto:literal, $handler:expr) => {
        MethodSpec {
            name: $name,
            proto: $proto,
            handler: $handler,
        }
    };
}

const fn class(
    descriptor: &'static str,
    modifiers: u32,
    instance_fields: &'static [InstanceFieldSpec],
    methods: &'static [MethodSpec],
) -> FrameworkClassSpec {
    FrameworkClassSpec {
        descriptor,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields,
        methods,
    }
}

// cite: frameworks-base MediaCodecList.java#MediaCodecList, getCodecInfos
// cite: frameworks-base MediaCodecInfo.java#getName, getCanonicalName, isAlias, isEncoder, isVendor, isSoftwareOnly, isHardwareAccelerated, getSupportedTypes, getCapabilitiesForType, CodecCapabilities, isFeatureSupported, isFeatureRequired, getVideoCapabilities, getAudioCapabilities, CodecProfileLevel, VideoCapabilities, AudioCapabilities
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    class(
        "Landroid/media/MediaCodecList;",
        ACC_PUBLIC | ACC_FINAL,
        &[],
        &[
            method!("<init>", "(I)V", list_init),
            method!(
                "getCodecInfos",
                "()[Landroid/media/MediaCodecInfo;",
                get_codec_infos
            ),
        ],
    ),
    class(
        INFO,
        ACC_PUBLIC | ACC_FINAL,
        &[],
        &[
            method!("getName", "()Ljava/lang/String;", get_name),
            method!("getCanonicalName", "()Ljava/lang/String;", get_name),
            method!("isAlias", "()Z", return_false),
            method!("isEncoder", "()Z", is_encoder),
            method!("isVendor", "()Z", return_false),
            method!("isSoftwareOnly", "()Z", return_true),
            method!("isHardwareAccelerated", "()Z", return_false),
            method!(
                "getSupportedTypes",
                "()[Ljava/lang/String;",
                get_supported_types
            ),
            method!(
                "getCapabilitiesForType",
                "(Ljava/lang/String;)Landroid/media/MediaCodecInfo$CodecCapabilities;",
                get_capabilities_for_type
            ),
        ],
    ),
    class(
        CAPABILITIES,
        ACC_PUBLIC | ACC_STATIC | ACC_FINAL,
        &[InstanceFieldSpec {
            name: "profileLevels",
            type_descriptor: PROFILE_LEVELS,
            default: default_null,
            writable: true,
        }],
        &[
            method!(
                "isFeatureSupported",
                "(Ljava/lang/String;)Z",
                is_feature_supported
            ),
            method!("isFeatureRequired", "(Ljava/lang/String;)Z", return_false),
            method!(
                "getVideoCapabilities",
                "()Landroid/media/MediaCodecInfo$VideoCapabilities;",
                get_video_capabilities
            ),
            method!(
                "getAudioCapabilities",
                "()Landroid/media/MediaCodecInfo$AudioCapabilities;",
                get_audio_capabilities
            ),
        ],
    ),
    class(
        AUDIO_CAPABILITIES,
        ACC_PUBLIC | ACC_STATIC | ACC_FINAL,
        &[],
        &[
            method!("isSampleRateSupported", "(I)Z", is_sample_rate_supported),
            method!(
                "getMaxInputChannelCount",
                "()I",
                get_max_input_channel_count
            ),
        ],
    ),
    class(
        PROFILE_LEVEL,
        ACC_PUBLIC | ACC_STATIC | ACC_FINAL,
        &[
            InstanceFieldSpec {
                name: "profile",
                type_descriptor: "I",
                default: default_zero,
                writable: true,
            },
            InstanceFieldSpec {
                name: "level",
                type_descriptor: "I",
                default: default_zero,
                writable: true,
            },
        ],
        &[method!("<init>", "()V", profile_level_init)],
    ),
    class(
        VIDEO_CAPABILITIES,
        ACC_PUBLIC | ACC_STATIC | ACC_FINAL,
        &[],
        &[
            method!("getWidthAlignment", "()I", get_size_alignment),
            method!("getHeightAlignment", "()I", get_size_alignment),
            method!("isSizeSupported", "(II)Z", is_size_supported),
            method!("areSizeAndRateSupported", "(IID)Z", is_size_supported),
            method!(
                "getAchievableFrameRatesFor",
                "(II)Landroid/util/Range;",
                get_achievable_frame_rates_for
            ),
            method!(
                "getSupportedPerformancePoints",
                "()Ljava/util/List;",
                get_supported_performance_points
            ),
        ],
    ),
];

fn default_null(_: &FrameworkFieldContext<'_>, _: &DexValue) -> Option<DexValue> {
    Some(DexValue::Null)
}

fn default_zero(_: &FrameworkFieldContext<'_>, _: &DexValue) -> Option<DexValue> {
    Some(DexValue::Int(0))
}

fn list_init(_: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn profile_level_init(_: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn return_false(_: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(0)))
}

fn return_true(_: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(1)))
}

fn codec_reference(descriptor: &str, codec: &CodecDescription) -> DexValue {
    DexValue::Reference(Rc::from(format!("{descriptor}:{}", codec.name)))
}

fn codec_of(value: Option<&DexValue>) -> Option<&'static CodecDescription> {
    let Some(DexValue::Reference(reference)) = value else {
        return None;
    };
    let name = reference
        .strip_prefix(reference_descriptor(reference)?)?
        .strip_prefix(':')?;
    CODECS.iter().find(|codec| codec.name == name)
}

fn get_codec_infos(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let infos = available_codecs()
        .map(|codec| codec_reference(INFO, codec))
        .collect();
    Ok(Some(DexExecutionResult::Value(call.alloc_filled_array(
        "[Landroid/media/MediaCodecInfo;",
        infos,
    ))))
}

fn get_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(codec_of(call.arg(0))
        .map(|codec| DexExecutionResult::Value(DexValue::String(Rc::from(codec.name)))))
}

fn is_encoder(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(codec_of(call.arg(0)).map(|codec| DexExecutionResult::Int(i32::from(codec.is_encoder))))
}

fn get_supported_types(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(codec_of(call.arg(0)).map(|codec| {
        DexExecutionResult::Value(call.alloc_filled_array(
            "[Ljava/lang/String;",
            vec![DexValue::String(Rc::from(codec.mime))],
        ))
    }))
}

fn get_capabilities_for_type(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(codec), Some(mime)) = (codec_of(call.arg(0)), call.arg(1)) else {
        return Ok(None);
    };
    if call.vm().string_text(mime).as_deref() != Some(codec.mime) {
        return Ok(Some(throw_exception(
            call,
            "Ljava/lang/IllegalArgumentException;",
            "codec does not support type",
        )));
    }
    let capabilities = codec_reference(CAPABILITIES, codec);
    let field = |class: &str, name: &str, type_descriptor: &str| DexFieldId {
        class_descriptor: class.to_owned(),
        name: name.to_owned(),
        type_descriptor: type_descriptor.to_owned(),
    };
    let (profiles, level) = codec.video.map_or((&[][..], 0), video_profile_levels);
    let profile_levels = profiles
        .iter()
        .map(|profile| {
            let value = call.alloc_object(PROFILE_LEVEL);
            call.write_field(
                &value,
                &field(PROFILE_LEVEL, "profile", "I"),
                DexValue::Int(*profile),
            );
            call.write_field(
                &value,
                &field(PROFILE_LEVEL, "level", "I"),
                DexValue::Int(level),
            );
            value
        })
        .collect();
    let profile_levels = call.alloc_filled_array(PROFILE_LEVELS, profile_levels);
    call.write_field(
        &capabilities,
        &field(CAPABILITIES, "profileLevels", PROFILE_LEVELS),
        profile_levels,
    );
    Ok(Some(DexExecutionResult::Value(capabilities)))
}

// cite: frameworks-base MediaCodecInfo.java#checkFeature, FEATURE_AdaptivePlayback
fn is_feature_supported(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(codec), Some(feature)) = (codec_of(call.arg(0)), call.arg(1)) else {
        return Ok(None);
    };
    let supported = codec.video.is_some()
        && call.vm().string_text(feature).as_deref() == Some("adaptive-playback");
    Ok(Some(DexExecutionResult::Int(i32::from(supported))))
}

fn get_video_capabilities(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(codec_of(call.arg(0)).map(|codec| {
        DexExecutionResult::Value(match codec.video {
            Some(_) => codec_reference(VIDEO_CAPABILITIES, codec),
            None => DexValue::Null,
        })
    }))
}

fn get_audio_capabilities(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(codec_of(call.arg(0)).map(|codec| {
        DexExecutionResult::Value(match codec.video {
            Some(_) => DexValue::Null,
            None => codec_reference(AUDIO_CAPABILITIES, codec),
        })
    }))
}

// cite: frameworks-base MediaCodecInfo.java#isSampleRateSupported
fn is_sample_rate_supported(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(codec), Some(DexValue::Int(rate))) = (codec_of(call.arg(0)), call.arg(1)) else {
        return Ok(None);
    };
    Ok(supports_sample_rate(codec.mime, *rate)
        .map(|supported| DexExecutionResult::Int(i32::from(supported))))
}

// cite: frameworks-base MediaCodecInfo.java#getMaxInputChannelCount
fn get_max_input_channel_count(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(codec_of(call.arg(0))
        .and_then(|codec| max_input_channels(codec.mime))
        .map(DexExecutionResult::Int))
}

fn get_size_alignment(_: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(SIZE_ALIGNMENT)))
}

fn size_is_supported(call: &FrameworkCall<'_>) -> Option<bool> {
    let limits = video_limits(codec_of(call.arg(0))?.video?);
    let [_, DexValue::Int(width), DexValue::Int(height), rate @ ..] = call.args()? else {
        return None;
    };
    let rate = match rate {
        [] => None,
        [DexValue::Long(bits), ..] => Some(f64::from_bits(*bits as u64)),
        _ => return None,
    };
    Some(supports(&limits, *width, *height, rate))
}

fn is_size_supported(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(size_is_supported(call).map(|supported| DexExecutionResult::Int(i32::from(supported))))
}

// cite: frameworks-base MediaCodecInfo.java#getAchievableFrameRatesFor, mMeasuredFrameRates
fn get_achievable_frame_rates_for(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(size_is_supported(call).map(|supported| {
        if supported {
            DexExecutionResult::Value(DexValue::Null)
        } else {
            throw_exception(
                call,
                "Ljava/lang/IllegalArgumentException;",
                "unsupported size",
            )
        }
    }))
}

// cite: frameworks-base MediaCodecInfo.java#getSupportedPerformancePoints, mPerformancePoints
fn get_supported_performance_points(
    _: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Null)))
}

#[cfg(test)]
mod tests {
    use super::*;

    // cite: frameworks-base MediaCodecInfo.java#supports, AVCLevel51, HEVCMainTierLevel51
    #[test]
    fn video_sizes_and_rates_follow_the_level_5_1_limits() {
        let avc = video_limits(VideoCodec::Avc);
        assert!(supports(&avc, 1920, 1080, Some(120.0)));
        assert!(supports(&avc, 3840, 2160, Some(30.0)));
        assert!(!supports(&avc, 3840, 2160, Some(60.0)));
        assert!(!supports(&avc, 1921, 1080, None));

        let hevc = video_limits(VideoCodec::Hevc);
        assert!(supports(&hevc, 3840, 2160, Some(60.0)));
        assert!(supports(&hevc, 2160, 3840, None));
        assert!(!supports(&hevc, 3840, 2160, Some(120.0)));
        assert!(!supports(&hevc, 7680, 4320, None));
    }
}
