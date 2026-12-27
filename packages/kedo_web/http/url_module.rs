use super::url_record::{parse_url, UrlRecord};
use crate::encoding::text_decoder_inner::EncodingTextDecoder;
use kedo_core::define_exports;
use rust_jsc::{
    callback, CallbackContext, JSArray, JSContext, JSError, JSObject, JSResult, JSValue,
};

#[callback]
pub fn parse_url_encoded_form(ctx: CallbackContext, input: String) -> JSResult<JSArray> {
    let pairs: Vec<(String, String)> = form_urlencoded::parse(input.as_bytes())
        .into_iter()
        .map(|(k, v)| (k.as_ref().to_owned(), v.as_ref().to_owned()))
        .collect();
    let result = JSArray::new_array(&ctx, &[])?;

    for (k, v) in pairs {
        let pair = JSArray::new_array(
            &ctx,
            &[JSValue::string(&ctx, k), JSValue::string(&ctx, v)],
        )?;
        result.push(&pair)?;
    }

    Ok(result)
}

#[callback]
pub fn serialize_url_encoded_form(
    _ctx: CallbackContext,
    list: JSArray,
) -> JSResult<String> {
    let len = list.length()? as u32;
    let mut pairs: Vec<(String, String)> = Vec::with_capacity(len as usize);

    for i in 0..len {
        let pair = JSArray::new(list.get(i)?.as_object()?);
        let key = pair.get(0)?.as_string()?;
        let value = pair.get(1)?.as_string()?;
        pairs.push((key.to_string(), value.to_string()));
    }

    let result = form_urlencoded::Serializer::new(String::new())
        .extend_pairs(pairs)
        .finish();

    Ok(result)
}

#[callback]
fn basic_url_parse(
    ctx: CallbackContext,
    url: String,
    base_url: Option<String>,
) -> JSResult<JSObject> {
    match parse_url(&ctx, url, base_url) {
        Ok(url) => {
            let result = JSObject::new(&ctx);
            result.set_property(
                "scheme",
                &JSValue::string(&ctx, url.scheme()),
                Default::default(),
            )?;
            result.set_property(
                "username",
                &JSValue::string(&ctx, url.username()),
                Default::default(),
            )?;
            result.set_property(
                "password",
                &JSValue::string(&ctx, url.password().unwrap_or("")),
                Default::default(),
            )?;
            result.set_property(
                "host",
                &JSValue::string(&ctx, url.host_str().unwrap_or("")),
                Default::default(),
            )?;
            result.set_property(
                "port",
                &JSValue::number(&ctx, url.port().unwrap_or(0) as f64),
                Default::default(),
            )?;
            result.set_property(
                "path",
                &JSValue::string(&ctx, url.path()),
                Default::default(),
            )?;
            result.set_property(
                "query",
                &JSValue::string(&ctx, url.query().unwrap_or("")),
                Default::default(),
            )?;
            result.set_property(
                "fragment",
                &JSValue::string(&ctx, url.fragment().unwrap_or("")),
                Default::default(),
            )?;
            Ok(result)
        }
        Err(e) => Err(JSError::new_typ(&ctx, e.to_string())?),
    }
}

pub struct UrlModule {}

define_exports!(
    UrlModule,
    @template[EncodingTextDecoder, UrlRecord],
    @function[parse_url_encoded_form, serialize_url_encoded_form, basic_url_parse]
);
