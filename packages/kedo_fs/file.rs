use kedo_core::{define_exports, enqueue_job, native_job, try_state, ModuleSource};
use kedo_utils::{js_error, js_undefined};
use rust_jsc::{
    callback, CallbackContext, JSArray, JSContext, JSError, JSFunction, JSObject,
    JSResult, JSValue, ProtectedObject,
};

use crate::std::{FsDirEntry, StdFileSystem};

/// Native filesystem operation module exposed to KedoJS std code.
///
/// The exported functions translate Rust `io::Error` values into JavaScript
/// errors and use rust-jsc typed callbacks for argument conversion. Async
/// variants protect the supplied JavaScript callback before moving work onto
/// the runtime job queue, then invoke it back on the JavaScript thread.
pub struct FileSystemModule;

define_exports!(
    FileSystemModule,
    @template[],
    @function[
        op_fs_read_file_sync,
        op_fs_read_dir_sync,
        op_fs_write_file_sync,
        op_fs_remove_sync,
        op_fs_read_file,
        op_fs_remove,
        op_fs_read_dir,
        op_fs_write_file
    ]
);

fn dir_entries_to_array(ctx: &JSContext, entries: Vec<FsDirEntry>) -> JSResult<JSArray> {
    let mut values = Vec::with_capacity(entries.len());
    for dir in entries {
        values.push(dir.as_object(ctx)?.into());
    }

    JSArray::new_array(ctx, values.as_slice())
}

/// Module loader for the internal `@kedo:op/fs` operation module.
///
/// KedoJS owns filesystem policy above this layer. The loader only constructs
/// the operation object and does not resolve paths, apply permissions, or touch
/// the filesystem during module evaluation.
pub struct FileSystemModuleLoader;

impl ModuleSource for FileSystemModuleLoader {
    fn evaluate(&self, ctx: &JSContext, _name: &str) -> JSResult<JSObject> {
        let exports = JSObject::new(ctx);
        FileSystemModule::export(ctx, &exports)?;
        Ok(exports)
    }

    fn name(&self) -> &str {
        "@kedo:op/fs"
    }
}

#[callback]
fn op_fs_read_file_sync(ctx: CallbackContext, path: String) -> JSResult<String> {
    let content = StdFileSystem::read_file_evt(&path);
    match content {
        Ok(content) => Ok(content),
        Err(err) => Err(js_error!(&ctx, format!("{}", err))),
    }
}

#[callback]
fn op_fs_read_dir_sync(ctx: CallbackContext, path: String) -> JSResult<JSArray> {
    let entries = StdFileSystem::read_dir_evt(&path);
    match entries {
        Ok(entries) => dir_entries_to_array(&ctx, entries),
        Err(err) => Err(js_error!(&ctx, format!("{}", err))),
    }
}

#[callback]
fn op_fs_write_file_sync(
    ctx: CallbackContext,
    path: String,
    data: String,
) -> JSResult<()> {
    let content = StdFileSystem::write_file_evt(&path, &data);
    match content {
        Ok(_) => Ok(()),
        Err(err) => Err(js_error!(&ctx, format!("{}", err))),
    }
}

#[callback]
fn op_fs_remove_sync(
    ctx: CallbackContext,
    path: String,
    recursive: bool,
) -> JSResult<()> {
    let content = StdFileSystem::remove_evt(&path, recursive);
    match content {
        Ok(_) => Ok(()),
        Err(err) => Err(js_error!(&ctx, format!("{}", err))),
    }
}

#[callback]
fn op_fs_read_file(
    ctx: CallbackContext,
    path: String,
    callback: JSFunction,
) -> JSResult<()> {
    let callback = ProtectedObject::new(callback.into());

    let state = try_state(&ctx)?;
    enqueue_job!(state, async move {
        let content = StdFileSystem::read_file_async_evt(&path).await;
        native_job!("FileSystem::read_file", move |ctx| {
            match content {
                Ok(content) => {
                    let content = JSValue::string(ctx, content);
                    callback.call(None, &[js_undefined!(ctx), content])?;
                }
                Err(err) => {
                    let error = js_error!(ctx, format!("{}", err));
                    callback.call(None, &[error.into()])?;
                }
            }

            Ok(())
        })
    });

    Ok(())
}

#[callback]
fn op_fs_remove(
    ctx: CallbackContext,
    path: String,
    recursive: bool,
    callback: JSFunction,
) -> JSResult<()> {
    let callback = ProtectedObject::new(callback.into());

    let state = try_state(&ctx)?;
    enqueue_job!(state, async move {
        let content = StdFileSystem::remove_async_evt(&path, recursive).await;
        native_job!("FileSystem::remove", move |ctx| {
            match content {
                Ok(_) => callback.call(None, &[js_undefined!(ctx)])?,
                Err(err) => {
                    let error = js_error!(ctx, format!("{}", err));
                    callback.call(None, &[error.into()])?
                }
            };

            Ok(())
        })
    });

    Ok(())
}

#[callback]
fn op_fs_read_dir(
    ctx: CallbackContext,
    path: String,
    callback: JSFunction,
) -> JSResult<()> {
    let callback = ProtectedObject::new(callback.into());

    let state = try_state(&ctx)?;
    enqueue_job!(state, async move {
        let entries = StdFileSystem::read_dir_async_evt(&path).await;
        native_job!("FileSystem::read_dir", move |ctx| {
            match entries {
                Ok(entries) => {
                    let array = dir_entries_to_array(ctx, entries)?;
                    callback.call(None, &[js_undefined!(ctx), array.into()])?;
                }
                Err(err) => {
                    let error = js_error!(ctx, format!("{}", err));
                    callback.call(None, &[error.into()])?;
                }
            }

            Ok(())
        })
    });

    Ok(())
}

#[callback]
fn op_fs_write_file(
    ctx: CallbackContext,
    path: String,
    data: String,
    callback: JSFunction,
) -> JSResult<()> {
    let callback = ProtectedObject::new(callback.into());

    let state = try_state(&ctx)?;
    enqueue_job!(state, async move {
        let content = StdFileSystem::write_file_async_evt(&path, &data).await;
        native_job!("FileSystem::write_file", move |ctx| {
            match content {
                Ok(_) => callback.call(None, &[js_undefined!(ctx)])?,
                Err(err) => {
                    let error = js_error!(ctx, format!("{}", err));
                    callback.call(None, &[error.into()])?
                }
            };

            Ok(())
        })
    });

    Ok(())
}
