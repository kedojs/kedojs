use encoding_rs::Decoder;
use encoding_rs::Encoding;
use kedo_core::{downcast_state, ClassTable, ProtoTable};
use rust_jsc::{
    class::ClassError, constructor, JSClass, JSClassAttribute, JSContext, JSError,
    JSObject, JSResult, JSValue,
};

pub struct InnerTextDecoder {
    pub decoder: Decoder,
    pub fatal: bool,
    #[allow(unused)]
    pub ignore_bom: bool,
}

impl InnerTextDecoder {
    pub fn new(decoder: Decoder, fatal: bool, ignore_bom: bool) -> Self {
        Self {
            decoder,
            fatal,
            ignore_bom,
        }
    }
}

pub struct EncodingTextDecoder {}

impl EncodingTextDecoder {
    pub const CLASS_NAME: &'static str = "EncodingTextDecoder";
    pub const PROTO_NAME: &'static str = "EncodingTextDecoderPrototype";

    pub fn init_proto(
        proto_manager: &mut ProtoTable,
        manager: &mut ClassTable,
        ctx: &JSContext,
    ) -> Result<(), ClassError> {
        let class = manager
            .get::<EncodingTextDecoder>()
            .expect("EncodingTextDecoder Class not found");
        let template_object = class.object::<InnerTextDecoder>(ctx, None);
        proto_manager
            .insert(EncodingTextDecoder::PROTO_NAME.to_string(), template_object);
        Ok(())
    }

    pub fn template_object(ctx: &JSContext, scope: &JSObject) -> JSResult<()> {
        let state = downcast_state(ctx);
        let template_object = state
            .protos()
            .get(EncodingTextDecoder::PROTO_NAME)
            .expect("EncodingTextDecoder Proto not found");
        scope.set_property(
            EncodingTextDecoder::CLASS_NAME,
            &template_object,
            Default::default(),
        )?;
        Ok(())
    }

    pub fn init_class(manaager: &mut ClassTable) -> Result<(), ClassError> {
        let builder = JSClass::builder(Self::CLASS_NAME);
        let class = builder
            .call_as_constructor(Some(Self::constructor))
            .set_attributes(JSClassAttribute::NoAutomaticPrototype.into())
            .build::<InnerTextDecoder>()?;

        manaager.insert::<Self>(class);
        Ok(())
    }

    #[constructor]
    fn constructor(
        ctx: JSContext,
        constructor: JSObject,
        args: &[JSValue],
    ) -> JSResult<JSValue> {
        let label = args
            .get(0)
            .ok_or_else(|| JSError::new_typ(&ctx, "Missing Label argument").unwrap())?
            .as_string()?
            .to_string();
        let fatal = args
            .get(1)
            .ok_or_else(|| JSError::new_typ(&ctx, "Missing Fatal argument").unwrap())?
            .as_boolean();
        let ignore_bom = args
            .get(2)
            .and_then(|arg| Some(arg.as_boolean()))
            .unwrap_or(false);

        let state = downcast_state(&ctx);
        let class = state
            .classes()
            .get::<EncodingTextDecoder>()
            .unwrap();

        let encoding = Encoding::for_label(label.as_bytes()).ok_or_else(|| {
            JSError::new_typ(&ctx, format!("Invalid encoding label: {}", label)).unwrap()
        })?;
        let decoder = if ignore_bom {
            encoding.new_decoder_without_bom_handling()
        } else {
            encoding.new_decoder_with_bom_removal()
        };

        let inner_decoder = InnerTextDecoder::new(decoder, fatal, ignore_bom);
        let object =
            class.object::<InnerTextDecoder>(&ctx, Some(inner_decoder));
        object.set_prototype(&constructor);
        Ok(object.into())
    }
}
