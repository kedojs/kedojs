use crate::state::try_state;
use rust_jsc::{
    module_fetcher, module_import_meta_provider, module_resolver, JSContext, JSObject,
    JSResult, ModuleImportType, ModuleLoadError, ModuleLoader as JsModuleLoader,
    ModuleLoaderBuilder, ModuleSource as JsModuleSource,
};
use std::collections::{HashMap, HashSet};
use std::fmt;

#[macro_export]
macro_rules! define_exports {
    // Separate template objects and functions
    ($struct_name:ident, @template[$($template:ident),* $(,)?], @function[$($func:ident),* $(,)?]) => {
        impl $struct_name {
            pub fn export(ctx: &JSContext, exports: &JSObject) -> JSResult<()> {
                // Handle template objects
                $(
                    $template::template_object(ctx, exports)?;
                )*

                // Handle functions
                $(
                    let callback_fn = rust_jsc::JSFunction::callback(
                        ctx,
                        Some(stringify!($func)),
                        Some($func),
                    );
                    exports.set_property(
                        stringify!($func),
                        &callback_fn,
                        Default::default(),
                    )?;
                )*

                Ok(())
            }
        }
    };
}

pub type ModuleImportMetaFn = Box<fn(name: &str) -> JSObject>;

// Error handling
#[derive(Debug)]
pub enum ModuleError {
    NotFound(String),
    LoadError(String),
    InvalidModule(String),
    Other(String),
}

impl ModuleError {
    fn message(&self) -> String {
        match self {
            Self::NotFound(module_id) => format!("module not found: {module_id}"),
            Self::LoadError(module_id) => format!("failed to load module: {module_id}"),
            Self::InvalidModule(module_id) => format!("invalid module: {module_id}"),
            Self::Other(message) => message.clone(),
        }
    }
}

impl fmt::Display for ModuleError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message())
    }
}

impl std::error::Error for ModuleError {}

// Unified Module Source trait
pub trait ModuleLoader {
    /// Returns true if this source can handle the given module ID
    fn can_handle(&self, module_id: &str) -> bool;
    /// Resolves the module ID
    /// This is used to resolve the module ID to a canonical form
    fn resolve(&self, module_id: &str) -> Result<String, ModuleError>;
    /// Resolves and loads the module content
    /// This is used to resolve and load the module content
    fn load(&self, module_id: &str) -> Result<String, ModuleError>;
}

// Unified Module Evaluate trait
pub trait ModuleSource {
    /// Returns the value of the module
    /// This is used to evaluate the module content
    fn evaluate(&self, ctx: &JSContext, module_id: &str) -> JSResult<JSObject>;
    /// Returns the value of the module
    fn name(&self) -> &str;
}

pub struct CoreModuleLoader {
    loaders: Vec<Box<dyn ModuleLoader>>,
    sources: HashMap<String, Box<dyn ModuleSource>>,
    registered_sources: HashSet<String>,
    fs_loader: Option<Box<dyn ModuleLoader>>,
    import_meta: Option<ModuleImportMetaFn>,
    module_loader: JsModuleLoader,
    builtin_file_system_loader_disabled: bool,
}

impl Default for CoreModuleLoader {
    fn default() -> Self {
        let module_loader = ModuleLoaderBuilder::new()
            .resolve(Some(Self::resolve))
            .fetch_source(Some(Self::module_loader_fetch))
            .import_meta(Some(Self::import_meta_properties))
            .build();

        Self {
            loaders: Vec::new(),
            sources: HashMap::new(),
            registered_sources: HashSet::new(),
            fs_loader: None,
            import_meta: None,
            module_loader,
            builtin_file_system_loader_disabled: false,
        }
    }
}

impl CoreModuleLoader {
    pub fn disable_builtin_fs_loader(&mut self) {
        self.builtin_file_system_loader_disabled = true;
    }

    pub fn enable_builtin_fs_loader(&mut self) {
        self.builtin_file_system_loader_disabled = false;
    }

    pub fn set_import_meta(&mut self, import_meta: ModuleImportMetaFn) {
        self.import_meta = Some(import_meta);
    }

    pub fn set_file_system_loader(&mut self, loader: impl ModuleLoader + 'static) {
        self.fs_loader = Some(Box::new(loader));
        self.builtin_file_system_loader_disabled = true;
    }

    pub fn init(&mut self, ctx: &JSContext) -> JSResult<()> {
        self.register_synthetic_sources(ctx)?;
        ctx.set_module_loader(self.module_loader);
        Ok(())
    }

    pub fn reinit(&mut self, ctx: &JSContext) -> JSResult<()> {
        self.register_synthetic_sources(ctx)?;
        ctx.set_module_loader(self.module_loader);
        Ok(())
    }

    pub fn reload_module_keys(&mut self, ctx: &JSContext) -> JSResult<()> {
        self.register_synthetic_sources(ctx)?;
        ctx.set_module_loader(self.module_loader);
        Ok(())
    }

    pub fn add_loader(&mut self, loader: impl ModuleLoader + 'static) {
        self.loaders.push(Box::new(loader));
    }

    pub fn add_source(&mut self, source: impl ModuleSource + 'static) {
        self.sources
            .insert(source.name().to_string(), Box::new(source));
    }

    fn register_synthetic_sources(&mut self, ctx: &JSContext) -> JSResult<()> {
        for (module_id, source) in self.sources.iter() {
            if self.registered_sources.contains(module_id) {
                continue;
            }

            let exports = source.evaluate(ctx, module_id)?;
            let mut names = Vec::new();
            let mut values = Vec::new();

            for name in exports.get_property_names() {
                let name = name.to_string();
                let value = exports.get_property(name.as_str())?;
                names.push(name);
                values.push(value);
            }

            if !names.iter().any(|name| name == "default") {
                names.push("default".to_string());
                values.push(exports.clone().into());
            }

            let export_refs: Vec<_> = names
                .iter()
                .zip(values.iter())
                .map(|(name, value)| (name.as_str(), value))
                .collect();
            ctx.create_synthetic_module(module_id, export_refs.as_slice())?;
            self.registered_sources.insert(module_id.clone());
        }

        Ok(())
    }

    fn module_load_error(
        module_id: impl Into<String>,
        referrer: Option<String>,
        message: impl Into<String>,
    ) -> ModuleLoadError {
        match referrer {
            Some(referrer) => {
                ModuleLoadError::with_referrer(module_id, referrer, message)
            }
            None => ModuleLoadError::new(module_id, message),
        }
    }

    fn loader_error(
        module_id: &str,
        referrer: Option<String>,
        error: ModuleError,
    ) -> ModuleLoadError {
        Self::module_load_error(module_id.to_string(), referrer, error.message())
    }

    fn source_for_import_type(
        module_id: String,
        source: String,
        import_type: ModuleImportType,
    ) -> Result<JsModuleSource, ModuleLoadError> {
        match import_type {
            ModuleImportType::Unknown | ModuleImportType::JavaScript => {
                Ok(JsModuleSource::JavaScript(source))
            }
            ModuleImportType::Json => Ok(JsModuleSource::Json(source)),
            ModuleImportType::WebAssembly => Err(ModuleLoadError::new(
                module_id,
                "WebAssembly module sources are not supported by this KedoJS loader",
            )),
        }
    }

    #[module_resolver]
    fn resolve(
        ctx: JSContext,
        module_id: String,
        referrer: Option<String>,
    ) -> Result<Option<String>, ModuleLoadError> {
        let state = try_state(&ctx).map_err(|_| {
            CoreModuleLoader::module_load_error(
                module_id.clone(),
                referrer.clone(),
                "KedoJS runtime state is unavailable",
            )
        })?;
        let module_loader = state.module_loader().borrow();

        if module_loader.sources.contains_key(&module_id) {
            return Ok(Some(module_id));
        }

        for loader in module_loader.loaders.iter() {
            if loader.can_handle(&module_id) {
                return loader.resolve(&module_id).map(Some).map_err(|error| {
                    CoreModuleLoader::loader_error(&module_id, referrer, error)
                });
            }
        }

        if module_loader.builtin_file_system_loader_disabled {
            if let Some(fs_loader) = &module_loader.fs_loader {
                return fs_loader.resolve(&module_id).map(Some).map_err(|error| {
                    CoreModuleLoader::loader_error(&module_id, referrer, error)
                });
            }
        }

        Err(CoreModuleLoader::module_load_error(
            module_id,
            referrer,
            "module was not registered with the KedoJS loader",
        ))
    }

    #[module_fetcher]
    fn module_loader_fetch(
        ctx: JSContext,
        module_id: String,
        import_type: ModuleImportType,
    ) -> Result<Option<JsModuleSource>, ModuleLoadError> {
        let binding = try_state(&ctx).map_err(|_| {
            ModuleLoadError::new(module_id.clone(), "KedoJS runtime state is unavailable")
        })?;
        let loader = binding.module_loader().borrow();

        if loader.sources.contains_key(&module_id) {
            return Ok(None);
        }

        for loader in loader.loaders.iter() {
            if loader.can_handle(&module_id) {
                let source = loader.load(&module_id).map_err(|error| {
                    CoreModuleLoader::loader_error(&module_id, None, error)
                })?;
                return CoreModuleLoader::source_for_import_type(
                    module_id,
                    source,
                    import_type,
                )
                .map(Some);
            }
        }

        if loader.builtin_file_system_loader_disabled {
            if let Some(fs_loader) = &loader.fs_loader {
                let source = fs_loader.load(&module_id).map_err(|error| {
                    CoreModuleLoader::loader_error(&module_id, None, error)
                })?;
                return CoreModuleLoader::source_for_import_type(
                    module_id,
                    source,
                    import_type,
                )
                .map(Some);
            }
        }

        Err(ModuleLoadError::new(
            module_id,
            "module source was not registered with the KedoJS loader",
        ))
    }

    #[module_import_meta_provider]
    fn import_meta_properties(ctx: JSContext, key: String) -> JSResult<Option<JSObject>> {
        let binding = try_state(&ctx)?;
        let loader = binding.module_loader().borrow();
        if let Some(import_meta) = &loader.import_meta {
            Ok(Some(import_meta(&key)))
        } else {
            Ok(Some(JSObject::new(&ctx)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        class_table::ClassTable, job::AsyncJobQueue, proto_table::ProtoTable,
        state::CoreState,
    };
    use kedo_std::TimerQueue;
    use rust_jsc::{JSContext, JSObject, JSValue};
    use std::{collections::HashSet, path::Path};

    pub struct KedoSyn;

    impl ModuleSource for KedoSyn {
        fn evaluate(&self, ctx: &JSContext, name: &str) -> JSResult<JSObject> {
            let exports = JSObject::new(ctx);
            exports
                .set_property("name", &JSValue::string(ctx, name), Default::default())
                .unwrap();

            Ok(exports)
        }

        fn name(&self) -> &str {
            "@kedo/syn"
        }
    }

    pub struct KedoResolver {
        keys: HashSet<String>,
    }

    impl ModuleLoader for KedoResolver {
        fn resolve(&self, name: &str) -> Result<String, ModuleError> {
            if self.keys.contains(name) {
                return Ok(name.to_string());
            }

            Err(ModuleError::NotFound(name.to_string()))
        }

        fn can_handle(&self, module_id: &str) -> bool {
            self.keys.contains(module_id)
        }

        fn load(&self, _module_id: &str) -> Result<String, ModuleError> {
            Ok("".to_string())
        }
    }

    fn new_context_state(loader: CoreModuleLoader) -> CoreState {
        let timer_queue = TimerQueue::new();
        let job_queue = AsyncJobQueue::new();
        let class_table = ClassTable::new();
        let proto_table = ProtoTable::new();

        CoreState::new(job_queue, timer_queue, class_table, proto_table, loader)
    }

    #[test]
    fn test_synthetic_module() {
        let mut loader = CoreModuleLoader::default();
        let module_test_dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/modules");
        let module_path = format!("{}/01_module.js", module_test_dir);

        let syn_module = KedoSyn {};
        let std_resolver = KedoResolver {
            keys: vec!["@kedo/syn".to_string()].into_iter().collect(),
        };

        loader.add_loader(std_resolver);
        loader.add_source(syn_module);

        let ctx = JSContext::new();
        loader.init(&ctx).unwrap();

        let state = new_context_state(loader);
        ctx.set_shared_data(state);

        let result = ctx.evaluate_module(module_path.as_str());
        assert!(result.is_ok());

        let result = ctx.evaluate_script(
            r"
            globalThis['@kedo/syn']
        ",
            None,
        );

        assert!(result.is_ok());

        let result = result.unwrap();
        assert!(result.is_object());
        let obj = result.as_object().unwrap();
        let name = obj.get_property("name").unwrap();
        assert!(name.is_string());
        assert_eq!(name.as_string().unwrap(), "@kedo/syn");

        let result = ctx.evaluate_script(
            r"
            globalThis['@kedo/syn:name']
        ",
            None,
        );

        assert!(result.is_ok());

        let result = result.unwrap();
        assert!(result.is_string());
        assert_eq!(result.as_string().unwrap(), "@kedo/syn");
    }

    #[test]
    fn test_module_loader() {
        let mut loader = CoreModuleLoader::default();
        let module_test_dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/modules");
        let module_path = format!("{}/02_module.js", module_test_dir);

        struct KedoTestLoader;

        impl ModuleLoader for KedoTestLoader {
            fn load(&self, _name: &str) -> Result<String, ModuleError> {
                Ok(r#"
                    export const name = 'Kedo';
                    export const version = '0.5.0';

                    export default {
                        name,
                        version,
                    };
                "#
                .to_string())
            }

            fn can_handle(&self, module_id: &str) -> bool {
                module_id.starts_with("@kedo:")
            }

            fn resolve(&self, name: &str) -> Result<String, ModuleError> {
                Ok(name.to_string())
            }
        }

        let kedo_loader = KedoTestLoader {};
        loader.add_loader(kedo_loader);

        struct MockLoader;

        impl ModuleLoader for MockLoader {
            fn load(&self, _name: &str) -> Result<String, ModuleError> {
                Ok(r#"
                    export const name = 'Mock';
                    export const version = '1.0.0';

                    export default {
                        name,
                        version,
                    };
                "#
                .to_string())
            }

            fn can_handle(&self, module_id: &str) -> bool {
                module_id.starts_with("@mock:")
            }

            fn resolve(&self, name: &str) -> Result<String, ModuleError> {
                Ok(name.to_string())
            }
        }

        let mock_loader = MockLoader {};
        loader.add_loader(mock_loader);

        let ctx = JSContext::new();
        loader.init(&ctx).unwrap();

        let state = new_context_state(loader);
        ctx.set_shared_data(state);

        let result = ctx.evaluate_module(module_path.as_str());

        assert!(result.is_ok());

        let result = ctx.evaluate_script(
            r"
            globalThis['@kedo:']
        ",
            None,
        );

        assert!(result.is_ok());

        let result = result.unwrap();
        assert!(result.is_object());
        let obj = result.as_object().unwrap();
        let name = obj.get_property("name").unwrap();
        assert!(name.is_string());
        assert_eq!(name.as_string().unwrap(), "Kedo");

        let result = ctx.evaluate_script(
            r"
            globalThis['@mock:']
        ",
            None,
        );

        assert!(result.is_ok());

        let result = result.unwrap();
        assert!(result.is_object());
        let obj = result.as_object().unwrap();
        let name = obj.get_property("name").unwrap();
        assert!(name.is_string());
        assert_eq!(name.as_string().unwrap(), "Mock");
    }

    #[test]
    fn test_file_system_loader() {
        let mut loader = CoreModuleLoader::default();
        let module_test_dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/modules");
        let module_path = format!("{}/03_module.js", module_test_dir);

        struct FsLoader;

        impl ModuleLoader for FsLoader {
            fn load(&self, name: &str) -> Result<String, ModuleError> {
                let content = std::fs::read_to_string(name);
                match content {
                    Ok(content) => Ok(content),
                    Err(_) => Err(ModuleError::LoadError(name.to_string())),
                }
            }

            fn can_handle(&self, module_id: &str) -> bool {
                module_id.starts_with("file:")
            }

            fn resolve(&self, name: &str) -> Result<String, ModuleError> {
                let module_test_dir =
                    concat!(env!("CARGO_MANIFEST_DIR"), "/tests/rust/modules");
                let path = Path::new(module_test_dir).join(name);
                let path = std::fs::canonicalize(path)
                    .map_err(|_| ModuleError::NotFound(name.to_string()))?
                    .to_str()
                    .ok_or(ModuleError::InvalidModule(name.to_string()))?
                    .to_string();

                Ok(path)
            }
        }

        let file_system_loader = FsLoader {};
        loader.add_loader(file_system_loader);

        let ctx = JSContext::new();
        loader.init(&ctx).unwrap();

        let state = new_context_state(loader);
        ctx.set_shared_data(state);

        let result = ctx.evaluate_module(module_path.as_str());

        assert!(result.is_ok());

        let result = ctx.evaluate_script(
            r"
            globalThis.addOne(4)
        ",
            None,
        );
        assert!(result.is_ok());
        let result = result.unwrap();
        assert!(result.is_number());
        assert_eq!(result.as_number().unwrap(), 5.0);

        let result = ctx.evaluate_script(
            r"
            globalThis.divTwo(4)
        ",
            None,
        );
        assert!(result.is_ok());
        let result = result.unwrap();
        assert!(result.is_number());
        assert_eq!(result.as_number().unwrap(), 2.0);

        let result = ctx.evaluate_script(
            r"
            globalThis.mean([1, 2, 3, 4, 5])
        ",
            None,
        );
        assert!(result.is_ok());
        let result = result.unwrap();
        assert!(result.is_number());
        assert_eq!(result.as_number().unwrap(), 3.0);
    }
}
