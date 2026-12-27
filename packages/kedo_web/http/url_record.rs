use kedo_core::{try_state, ClassTable, ProtoTable};
use kedo_utils::{downcast_ref, downcast_ref_mut, map_err_from_option};
use rust_jsc::{
    callback, class::ClassError, constructor, has_instance, CallbackContext,
    ConstructorObject, JSClass, JSClassAttribute, JSContext, JSError, JSFunction,
    JSObject, JSResult, JSValue, PropertyDescriptorBuilder, ThisObject,
};
use std::fmt;
use url::{ParseError, Url};

pub fn parse_url(
    ctx: &JSContext,
    url: String,
    base_url: Option<String>,
) -> JSResult<Url> {
    let mut parsed_base_url: Option<Url> = None;
    if let Some(base_url) = base_url {
        parsed_base_url = match Url::parse(base_url.as_str()) {
            Ok(url) => Some(url),
            Err(e) => return Err(JSError::new_typ(ctx, e.to_string())?),
        }
    }

    match Url::options()
        .base_url(parsed_base_url.as_ref())
        .parse(&url)
    {
        Ok(url) => Ok(url),
        Err(e) => Err(JSError::new_typ(ctx, e.to_string())?),
    }
}

pub struct ParsedUrl(Url);

impl ParsedUrl {
    pub fn scheme(&self) -> &str {
        self.0.scheme()
    }

    pub fn set_scheme(&mut self, scheme: &str) -> Result<(), ()> {
        self.0.set_scheme(scheme)
    }

    pub fn username(&self) -> &str {
        self.0.username()
    }

    pub fn set_username(&mut self, username: &str) -> Result<(), ()> {
        self.0.set_username(username)
    }

    pub fn password(&self) -> Option<&str> {
        self.0.password()
    }

    pub fn set_password(&mut self, password: Option<&str>) -> Result<(), ()> {
        self.0.set_password(password)
    }

    pub fn host_str(&self) -> Option<&str> {
        self.0.host_str()
    }

    pub fn set_host_str(&mut self, host: Option<&str>) -> Result<(), ParseError> {
        self.0.set_host(host)
    }

    pub fn port(&self) -> Option<u16> {
        self.0.port()
    }

    pub fn set_port(&mut self, port: Option<u16>) -> Result<(), ()> {
        self.0.set_port(port)
    }

    pub fn path(&self) -> &str {
        self.0.path()
    }

    pub fn set_path(&mut self, path: &str) {
        self.0.set_path(path);
    }

    pub fn query(&self) -> Option<&str> {
        self.0.query()
    }

    pub fn set_query(&mut self, query: Option<&str>) {
        self.0.set_query(query);
    }

    pub fn fragment(&self) -> Option<&str> {
        self.0.fragment()
    }

    pub fn set_fragment(&mut self, fragment: Option<&str>) {
        self.0.set_fragment(fragment);
    }

    pub fn origin(&self) -> String {
        self.0.origin().unicode_serialization()
    }
}

impl fmt::Display for ParsedUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

pub struct UrlRecord {}

impl UrlRecord {
    pub const CLASS_NAME: &'static str = "UrlRecord";
    pub const PROTO_NAME: &'static str = "UrlRecordPrototype";

    pub fn init_proto(
        proto_manager: &mut ProtoTable,
        manager: &mut ClassTable,
        ctx: &JSContext,
    ) -> Result<(), ClassError> {
        let class = manager.get::<UrlRecord>().ok_or(ClassError::CreateFailed)?;

        let template_object = class.object::<ParsedUrl>(ctx, None);
        Self::set_properties(ctx, &template_object)
            .map_err(|_| ClassError::CreateFailed)?;
        proto_manager.insert(UrlRecord::PROTO_NAME.to_string(), template_object);
        Ok(())
    }

    pub fn template_object(ctx: &JSContext, scope: &JSObject) -> JSResult<()> {
        let state = try_state(ctx)?;
        let template_object = match state.protos().get(UrlRecord::PROTO_NAME) {
            Some(template_object) => template_object,
            None => {
                return Err(JSError::new_typ(ctx, "UrlRecordPrototype is not defined")?)
            }
        };

        scope.set_property(UrlRecord::CLASS_NAME, template_object, Default::default())?;
        Ok(())
    }

    pub fn init_class(manaager: &mut ClassTable) -> Result<(), ClassError> {
        let builder = JSClass::builder(Self::CLASS_NAME);
        let class = builder
            .call_as_constructor(Some(Self::constructor))
            .has_instance(Some(Self::has_instance))
            .set_attributes(JSClassAttribute::NoAutomaticPrototype.into())
            .build::<ParsedUrl>()?;

        manaager.insert::<Self>(class);
        Ok(())
    }

    pub fn is(ctx: &JSContext, object: &JSObject) -> JSResult<bool> {
        let state = try_state(ctx)?;
        let class = match state.classes().get::<Self>() {
            Some(class) => class,
            None => return Err(JSError::new_typ(ctx, "UrlRecord class not found")?),
        };
        object.is_object_of_class(class)
    }

    #[has_instance]
    fn has_instance(
        ctx: JSContext,
        _constructor: JSObject,
        value: JSValue,
    ) -> JSResult<bool> {
        let object = value.as_object()?;
        UrlRecord::is(&ctx, &object)
    }

    fn set_properties(ctx: &JSContext, this: &JSObject) -> JSResult<()> {
        let descriptor = PropertyDescriptorBuilder::new()
            .writable(false)
            .enumerable(false)
            .configurable(false)
            .build();

        let function = JSFunction::callback(ctx, Some("get"), Some(Self::get));
        this.set_property("get", &function, descriptor)?;

        let function = JSFunction::callback(ctx, Some("set"), Some(Self::set));
        this.set_property("set", &function, descriptor)?;

        let function = JSFunction::callback(ctx, Some("toString"), Some(Self::to_string));
        this.set_property("toString", &function, descriptor)?;

        Ok(())
    }

    #[callback]
    fn get(ctx: CallbackContext, this: ThisObject, key: String) -> JSResult<JSValue> {
        let parsed_url = match downcast_ref::<ParsedUrl>(this.as_object()) {
            Some(parsed_url) => parsed_url,
            None => return Err(JSError::new_typ(&ctx, "Invalid object")?),
        };

        let value = match key.as_str() {
            "scheme" => parsed_url.scheme(),
            "username" => parsed_url.username(),
            "origin" => return Ok(JSValue::string(&ctx, parsed_url.origin())),
            "password" => parsed_url.password().unwrap_or(""),
            "host" => match parsed_url.host_str() {
                Some(host) => host,
                None => return Ok(JSValue::null(&ctx)),
            },
            "port" => match parsed_url.port().map(|x| x.to_string()) {
                Some(port) => return Ok(JSValue::string(&ctx, port)),
                None => return Ok(JSValue::null(&ctx)),
            },
            "path" => parsed_url.path(),
            "query" => match parsed_url.query() {
                Some(query) => query,
                None => return Ok(JSValue::null(&ctx)),
            },
            "fragment" => match parsed_url.fragment() {
                Some(fragment) => fragment,
                None => return Ok(JSValue::null(&ctx)),
            },
            _ => return Err(JSError::new_typ(&ctx, "Invalid argument")?),
        };

        Ok(JSValue::string(&ctx, value))
    }

    #[callback]
    fn set(
        ctx: CallbackContext,
        this: ThisObject,
        key: String,
        value: JSValue,
    ) -> JSResult<()> {
        let mut parsed_url = match downcast_ref_mut::<ParsedUrl>(this.as_object()) {
            Some(parsed_url) => parsed_url,
            None => return Err(JSError::new_typ(&ctx, "Invalid object")?),
        };

        let value: Option<String> = if value.is_string() {
            Some(value.as_string()?.to_string())
        } else {
            None
        };

        match key.as_str() {
            "scheme" => {
                if parsed_url
                    .set_scheme(map_err_from_option(&ctx, value)?.as_str())
                    .is_err()
                {
                    return Err(JSError::new_typ(&ctx, "Invalid argument")?);
                }
            }
            "username" => {
                if parsed_url
                    .set_username(map_err_from_option(&ctx, value)?.as_str())
                    .is_err()
                {
                    return Err(JSError::new_typ(&ctx, "Invalid argument")?);
                }
            }
            "password" => {
                if parsed_url.set_password(value.as_deref()).is_err() {
                    return Err(JSError::new_typ(&ctx, "Invalid argument")?);
                }
            }
            "host" => {
                if parsed_url.set_host_str(value.as_deref()).is_err() {
                    return Err(JSError::new_typ(&ctx, "Invalid argument")?);
                }
            }
            "path" => parsed_url.set_path(map_err_from_option(&ctx, value)?.as_str()),
            "port" => {
                // let port_value = UrlRecord::set_port(&ctx, value)?;
                match value {
                    Some(value) => {
                        let port = match value.parse::<u16>() {
                            Ok(port) => port,
                            Err(_) => {
                                return Err(JSError::new_typ(&ctx, "Invalid argument")?)
                            }
                        };

                        if parsed_url.set_port(Some(port)).is_err() {
                            return Err(JSError::new_typ(&ctx, "Invalid argument")?);
                        }
                    }
                    None => {
                        if parsed_url.set_port(None).is_err() {
                            return Err(JSError::new_typ(&ctx, "Invalid argument")?);
                        }
                    }
                }
            }
            "query" => parsed_url.set_query(value.as_deref()),
            "fragment" => parsed_url.set_fragment(value.as_deref()),
            _ => return Err(JSError::new_typ(&ctx, "Invalid argument")?),
        };

        Ok(())
    }

    #[callback]
    fn to_string(ctx: CallbackContext, this: ThisObject) -> JSResult<String> {
        let parsed_url = match downcast_ref::<ParsedUrl>(this.as_object()) {
            Some(parsed_url) => parsed_url,
            None => return Err(JSError::new_typ(&ctx, "Invalid object")?),
        };
        Ok(parsed_url.to_string())
    }

    #[constructor]
    fn constructor(
        ctx: CallbackContext,
        constructor: ConstructorObject,
        url: String,
        base_url: Option<String>,
    ) -> JSResult<JSObject> {
        let url: Url = parse_url(&ctx, url, base_url)?;
        let state = try_state(&ctx)?;
        let class = match state.classes().get::<UrlRecord>() {
            Some(class) => class,
            None => return Err(JSError::new_typ(&ctx, "UrlRecord class not found")?),
        };
        let object = class.object::<ParsedUrl>(&ctx, Some(ParsedUrl(url)));
        object.set_prototype(constructor.as_object());
        Ok(object)
    }
}
