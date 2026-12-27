use kedo_utils::define_globals;
use rust_jsc::{callback, CallbackContext, JSResult, JSValue, Rest};

#[derive(Debug)]
enum LogMessage {
    Log,
    Info,
    Warn,
    Error,
}

fn stringify_arg(arg: &JSValue) -> String {
    match arg.get_type() {
        rust_jsc::JSValueType::Number => arg
            .as_number()
            .map(|value| value.to_string())
            .unwrap_or_else(|_| "NaN".to_string()),
        rust_jsc::JSValueType::String => arg
            .as_string()
            .map(|value| value.to_string())
            .unwrap_or_else(|_| "[String]".to_string()),
        rust_jsc::JSValueType::Boolean => arg.as_boolean().to_string(),
        rust_jsc::JSValueType::Null => "null".to_string(),
        rust_jsc::JSValueType::Undefined => "undefined".to_string(),
        rust_jsc::JSValueType::Object => arg
            .as_json_string(0)
            .map(|value| value.to_string())
            .unwrap_or_else(|_| "[Object]".to_string()),
        rust_jsc::JSValueType::Symbol => "[Symbol]".to_string(),
    }
}

fn format_specifier(specifier: char, arg: &JSValue) -> Option<String> {
    match specifier {
        'o' | 'O' => Some(
            arg.as_json_string(0)
                .map(|value| value.to_string())
                .unwrap_or_else(|_| "[Object]".to_string()),
        ),
        'd' | 'i' | 'f' => Some(
            arg.as_number()
                .map(|value| value.to_string())
                .unwrap_or_else(|_| "0".to_string()),
        ),
        's' => Some(
            arg.as_string()
                .map(|value| value.to_string())
                .unwrap_or_else(|_| stringify_arg(arg)),
        ),
        '%' => Some("%".to_string()),
        _ => None,
    }
}

pub fn format_args(values: &[JSValue]) -> String {
    let Some(target) = values.first() else {
        return String::new();
    };

    let Ok(target_string) = target.as_string() else {
        return values
            .iter()
            .map(stringify_arg)
            .collect::<Vec<_>>()
            .join(" ");
    };

    let target_string = target_string.to_string();
    let mut formatted = String::with_capacity(target_string.len());
    let mut chars = target_string.chars();
    let mut arg_index = 1;

    while let Some(ch) = chars.next() {
        if ch != '%' {
            formatted.push(ch);
            continue;
        }

        let Some(specifier) = chars.next() else {
            formatted.push('%');
            break;
        };

        if specifier == '%' {
            formatted.push('%');
            continue;
        }

        let Some(arg) = values.get(arg_index) else {
            formatted.push('%');
            formatted.push(specifier);
            continue;
        };

        match format_specifier(specifier, arg) {
            Some(value) => {
                formatted.push_str(&value);
                arg_index += 1;
            }
            None => {
                formatted.push('%');
                formatted.push(specifier);
            }
        }
    }

    for arg in values.iter().skip(arg_index) {
        formatted.push(' ');
        formatted.push_str(&stringify_arg(arg));
    }

    formatted
}

pub struct Console;

impl Console {
    #[callback]
    fn log(_ctx: CallbackContext, args: Rest<JSValue>) -> JSResult<()> {
        Console::logger(LogMessage::Log, args.as_slice());
        Ok(())
    }

    #[callback]
    fn error(_ctx: CallbackContext, args: Rest<JSValue>) -> JSResult<()> {
        Console::logger(LogMessage::Error, args.as_slice());
        Ok(())
    }

    #[callback]
    fn info(_ctx: CallbackContext, args: Rest<JSValue>) -> JSResult<()> {
        Console::logger(LogMessage::Info, args.as_slice());
        Ok(())
    }

    #[callback]
    fn warn(_ctx: CallbackContext, args: Rest<JSValue>) -> JSResult<()> {
        Console::logger(LogMessage::Warn, args.as_slice());
        Ok(())
    }

    fn logger(log_msg: LogMessage, values: &[rust_jsc::JSValue]) {
        let msg = format_args(values);
        match log_msg {
            LogMessage::Error => {
                eprintln!("{msg}");
            }
            LogMessage::Log | LogMessage::Info | LogMessage::Warn => {
                println!("{msg}");
            }
        }
    }
}

define_globals!(
    Console,
    @scope["console"],
    log => Console::log,
    error => Console::error,
    info => Console::info,
    warn => Console::warn
);
