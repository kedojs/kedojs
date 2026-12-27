use encoding_rs::Decoder;
use encoding_rs::Encoding;
use kedo_core::{try_state, ClassTable, ProtoTable};
use rust_jsc::{
    class::ClassError, constructor, CallbackContext, ConstructorObject, JSClass,
    JSClassAttribute, JSContext, JSError, JSObject, JSResult,
};

/// Native state stored inside the JavaScript `TextDecoder` object.
pub struct InnerTextDecoder {
    pub decoder: Decoder,
    pub fatal: bool,
    #[allow(unused)]
    pub ignore_bom: bool,
}

impl InnerTextDecoder {
    /// Creates a decoder state object from the selected encoding and options.
    pub fn new(decoder: Decoder, fatal: bool, ignore_bom: bool) -> Self {
        Self {
            decoder,
            fatal,
            ignore_bom,
        }
    }
}

/// JavaScript-visible `TextDecoder` class bridge.
///
/// The private data stored on instances is `InnerTextDecoder`.
pub struct EncodingTextDecoder {}

impl EncodingTextDecoder {
    pub const CLASS_NAME: &'static str = "EncodingTextDecoder";
    pub const PROTO_NAME: &'static str = "EncodingTextDecoderPrototype";

    /// Registers the `TextDecoder` prototype object.
    ///
    /// # Errors
    ///
    /// Returns a class error when the class table does not contain the decoder
    /// class.
    pub fn init_proto(
        proto_manager: &mut ProtoTable,
        manager: &mut ClassTable,
        ctx: &JSContext,
    ) -> Result<(), ClassError> {
        let class = manager
            .get::<EncodingTextDecoder>()
            .ok_or(ClassError::CreateFailed)?;
        let template_object = class.object::<InnerTextDecoder>(ctx, None);
        proto_manager
            .insert(EncodingTextDecoder::PROTO_NAME.to_string(), template_object);
        Ok(())
    }

    /// Installs the `TextDecoder` constructor template on `scope`.
    ///
    /// # Errors
    ///
    /// Returns a JavaScript error when runtime state or the prototype template
    /// is unavailable.
    pub fn template_object(ctx: &JSContext, scope: &JSObject) -> JSResult<()> {
        let state = try_state(ctx)?;
        let template_object = match state.protos().get(EncodingTextDecoder::PROTO_NAME) {
            Some(template_object) => template_object,
            None => {
                return Err(JSError::new_typ(
                    ctx,
                    "EncodingTextDecoderPrototype is not defined",
                )?)
            }
        };
        scope.set_property(
            EncodingTextDecoder::CLASS_NAME,
            template_object,
            Default::default(),
        )?;
        Ok(())
    }

    /// Registers the JavaScriptCore class for `TextDecoder`.
    ///
    /// # Errors
    ///
    /// Returns a class creation error if JavaScriptCore rejects the class
    /// definition.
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
        ctx: CallbackContext,
        constructor: ConstructorObject,
        label: String,
        fatal: bool,
        ignore_bom: Option<bool>,
    ) -> JSResult<JSObject> {
        let ignore_bom = ignore_bom.unwrap_or(false);

        let state = try_state(&ctx)?;
        let class = match state.classes().get::<EncodingTextDecoder>() {
            Some(class) => class,
            None => {
                return Err(JSError::new_typ(
                    &ctx,
                    "EncodingTextDecoder class not found",
                )?)
            }
        };

        let encoding = match Encoding::for_label(label.as_bytes()) {
            Some(encoding) => encoding,
            None => {
                return Err(JSError::new_typ(
                    &ctx,
                    format!("Invalid encoding label: {}", label),
                )?)
            }
        };
        let decoder = if ignore_bom {
            encoding.new_decoder_without_bom_handling()
        } else {
            encoding.new_decoder_with_bom_removal()
        };

        let inner_decoder = InnerTextDecoder::new(decoder, fatal, ignore_bom);
        let object = class.object::<InnerTextDecoder>(&ctx, Some(inner_decoder));
        object.set_prototype(constructor.as_object());
        Ok(object)
    }
}
