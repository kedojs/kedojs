use super::text_decoder_inner::InnerTextDecoder;
use encoding_rs::{CoderResult, DecoderResult, Encoding};
use kedo_core::define_exports;
use kedo_utils::downcast_ref_mut;
use rust_jsc::{
    callback, CallbackContext, JSArrayBuffer, JSContext, JSError, JSObject, JSResult,
    JSString, JSValue,
};

#[callback]
pub fn encoding_for_label_no_replacement(
    ctx: CallbackContext,
    label: String,
) -> JSResult<String> {
    let encoding = match Encoding::for_label_no_replacement(label.as_bytes()) {
        Some(enc) => enc,
        None => {
            return Err(JSError::new_typ(
                &ctx,
                format!("Unknown encoding label: {:?}", label),
            )?)
        }
    };
    Ok(encoding.name().to_lowercase())
}

#[callback]
pub fn encoding_decode_utf8_once(
    ctx: CallbackContext,
    data_arg: JSObject,
    ignore_bom: Option<bool>,
) -> JSResult<JSString> {
    let bytes_data = JSArrayBuffer::from_object(data_arg);
    let bytes = bytes_data.as_vec()?;

    let ignore_bom = ignore_bom.unwrap_or(false);

    let buffer = if !ignore_bom
        && bytes.len() >= 3
        && bytes[0] == 0xef
        && bytes[1] == 0xbb
        && bytes[2] == 0xbf
    {
        &bytes[3..]
    } else {
        bytes.as_slice()
    };

    let string = match JSString::try_from(buffer) {
        Ok(s) => s,
        Err(_) => return Err(JSError::new_typ(&ctx, "Invalid UTF-8 sequence")?),
    };
    Ok(string)
}

#[callback]
pub fn encoding_decode_once(
    ctx: CallbackContext,
    data_arg: JSObject,
    label: String,
    fatal: bool,
    ignore_bom: Option<bool>,
) -> JSResult<String> {
    let bytes_data = JSArrayBuffer::from_object(data_arg);
    let bytes = bytes_data.as_vec()?;

    let ignore_bom = ignore_bom.unwrap_or(false);

    let encoding = match Encoding::for_label(label.as_bytes()) {
        Some(enc) => enc,
        None => {
            return Err(JSError::new_typ(
                &ctx,
                format!("Invalid encoding label: {:?}", label),
            )?)
        }
    };

    let mut decoder = if ignore_bom {
        encoding.new_decoder_without_bom_handling()
    } else {
        encoding.new_decoder_with_bom_removal()
    };

    let max_buffer_length = match decoder.max_utf16_buffer_length(bytes.len()) {
        Some(len) => len,
        None => return Err(JSError::new_typ(&ctx, "Invalid buffer length")?),
    };
    let mut output = vec![0; max_buffer_length];

    if fatal {
        let (result, _, written) = decoder.decode_to_utf16_without_replacement(
            bytes.as_slice(),
            &mut output,
            true,
        );
        match result {
            DecoderResult::InputEmpty => Ok(String::from_utf16_lossy(&output[..written])),
            DecoderResult::OutputFull => {
                Err(JSError::new_typ(&ctx, "Output buffer is too small")?)
            }
            DecoderResult::Malformed(_, _) => {
                Err(JSError::new_typ(&ctx, "Malformed input")?)
            }
        }
    } else {
        let (result, _, written, _) =
            decoder.decode_to_utf16(bytes.as_slice(), &mut output, true);
        match result {
            CoderResult::InputEmpty => Ok(String::from_utf16_lossy(&output[..written])),
            CoderResult::OutputFull => {
                Err(JSError::new_typ(&ctx, "Output buffer is too small")?)
            }
        }
    }
}

#[callback]
pub fn encoding_decode(
    ctx: CallbackContext,
    decoder_arg: JSObject,
    data_arg: JSObject,
    stream: Option<bool>,
) -> JSResult<String> {
    let mut text_decoder = match downcast_ref_mut::<InnerTextDecoder>(&decoder_arg) {
        Some(decoder) => decoder,
        None => return Err(JSError::new_typ(&ctx, "Invalid Decoder object")?),
    };
    let stream = stream.unwrap_or(false);
    let bytes_data = JSArrayBuffer::from_object(data_arg);
    let fatal = text_decoder.fatal;
    let bytes = bytes_data.as_vec()?;
    let max_buffer_length =
        match text_decoder.decoder.max_utf16_buffer_length(bytes.len()) {
            Some(len) => len,
            None => return Err(JSError::new_typ(&ctx, "Invalid buffer length")?),
        };

    let mut output = vec![0; max_buffer_length];
    if fatal {
        let (result, _, written) = text_decoder
            .decoder
            .decode_to_utf16_without_replacement(bytes.as_slice(), &mut output, !stream);
        match result {
            DecoderResult::InputEmpty => Ok(String::from_utf16_lossy(&output[..written])),
            DecoderResult::OutputFull => {
                Err(JSError::new_typ(&ctx, "Output buffer is too small")?)
            }
            DecoderResult::Malformed(_, _) => {
                Err(JSError::new_typ(&ctx, "Malformed input")?)
            }
        }
    } else {
        let (result, _, written, _) =
            text_decoder
                .decoder
                .decode_to_utf16(bytes.as_slice(), &mut output, !stream);
        match result {
            CoderResult::InputEmpty => Ok(String::from_utf16_lossy(&output[..written])),
            CoderResult::OutputFull => {
                Err(JSError::new_typ(&ctx, "Output buffer is too small")?)
            }
        }
    }
}

#[callback]
pub fn encoding_encode(ctx: CallbackContext, input: JSValue) -> JSResult<JSValue> {
    JSValue::utf8_encode(&ctx, input)
}

pub struct TextEncodingModule;

define_exports!(
    TextEncodingModule,
    @template[],
    @function[
        encoding_decode,
        encoding_encode,
        encoding_decode_once,
        encoding_decode_utf8_once,
        encoding_for_label_no_replacement
    ]
);
