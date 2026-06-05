use crate::testing::common::{SuiteResult, TestError, TestResult, TestStatus, TestSummary};
use kedo_runtime::ModuleSource;
use rust_jsc::{
    callback, JSArray, JSContext, JSFunction, JSObject, JSResult, JSValue, PropertyDescriptor,
};
use std::cell::RefCell;
use std::rc::Rc;

// ─── Thread-local sink for test results ───
//
// Each test file runs in its own single-threaded tokio runtime, so a
// thread_local is safe and simple. The TestRunnerModule sets it before
// exposing ops, and the static callback writes to it.

thread_local! {
    static TEST_SINK: RefCell<Option<Rc<RefCell<TestCompletionSink>>>> = RefCell::new(None);
    static TEST_FILE: RefCell<String> = RefCell::new(String::new());
}

/// Shared state between the Rust runner and the JS op callback.
pub struct TestCompletionSink {
    pub summary: Option<TestSummary>,
}

impl TestCompletionSink {
    pub fn new() -> Self {
        Self { summary: None }
    }
}

/// Module source that exposes test runner ops to JS
pub struct TestRunnerModule {
    sink: Rc<RefCell<TestCompletionSink>>,
    file: String,
}

impl TestRunnerModule {
    pub fn new(sink: Rc<RefCell<TestCompletionSink>>, file: String) -> Self {
        Self { sink, file }
    }
}

impl ModuleSource for TestRunnerModule {
    fn evaluate(&self, ctx: &JSContext, _name: &str) -> JSObject {
        // Store the sink and file in thread-locals so the static callback can access them
        TEST_SINK.with(|s| {
            *s.borrow_mut() = Some(self.sink.clone());
        });
        TEST_FILE.with(|f| {
            *f.borrow_mut() = self.file.clone();
        });

        let exports = JSObject::new(ctx);

        let complete_fn = JSFunction::callback(
            ctx,
            Some("__kedoTestComplete"),
            Some(op_test_complete),
        );

        exports
            .set_property(
                "__kedoTestComplete",
                &complete_fn,
                PropertyDescriptor::default(),
            )
            .expect("Failed to set __kedoTestComplete");

        exports
    }

    fn name(&self) -> &str {
        "@kedo:test/runner"
    }
}

/// Static callback invoked from JS when test execution finishes.
/// Reads the suite result, builds a TestSummary, and stores it in the thread-local sink.
#[callback]
fn op_test_complete(
    ctx: JSContext,
    _function: JSObject,
    _this: JSObject,
    result_value: JSValue,
) -> JSResult<JSValue> {
    let result_obj = result_value.as_object()?;
    let suite_result = parse_suite_result(&result_obj, &ctx)?;
    let duration = result_obj
        .get_property("duration")
        .and_then(|v| v.as_number())
        .unwrap_or(0.0) as u64;

    let file = TEST_FILE.with(|f| f.borrow().clone());
    let summary = TestSummary::from_suite(file, &suite_result, duration);

    TEST_SINK.with(|s| {
        if let Some(sink) = s.borrow().as_ref() {
            sink.borrow_mut().summary = Some(summary);
        }
    });

    Ok(JSValue::undefined(&ctx))
}

/// Parse a JS object representing suite results into a Rust SuiteResult
fn parse_suite_result(object: &JSObject, ctx: &JSContext) -> JSResult<SuiteResult> {
    let name = object
        .get_property("name")?
        .as_string()
        .map(|s| s.to_string())
        .unwrap_or_default();

    // Parse tests array
    let mut tests = Vec::new();
    if let Ok(tests_val) = object.get_property("tests") {
        if let Ok(tests_obj) = tests_val.as_object() {
            let tests_array = JSArray::new(tests_obj);
            if let Ok(len) = tests_array.length() {
                for i in 0..len as u32 {
                    if let Ok(test_val) = tests_array.get(i) {
                        if let Ok(test_obj) = test_val.as_object() {
                            tests.push(parse_test_result(&test_obj, ctx)?);
                        }
                    }
                }
            }
        }
    }

    // Parse nested suites
    let mut suites = Vec::new();
    if let Ok(suites_val) = object.get_property("suites") {
        if let Ok(suites_obj) = suites_val.as_object() {
            let suites_array = JSArray::new(suites_obj);
            if let Ok(len) = suites_array.length() {
                for i in 0..len as u32 {
                    if let Ok(suite_val) = suites_array.get(i) {
                        if let Ok(suite_obj) = suite_val.as_object() {
                            suites.push(parse_suite_result(&suite_obj, ctx)?);
                        }
                    }
                }
            }
        }
    }

    Ok(SuiteResult { name, tests, suites })
}

/// Parse a JS object representing a single test result
fn parse_test_result(object: &JSObject, _ctx: &JSContext) -> JSResult<TestResult> {
    let name = object
        .get_property("name")?
        .as_string()
        .map(|s| s.to_string())
        .unwrap_or_default();

    let status_num = object
        .get_property("status")?
        .as_number()
        .unwrap_or(1.0) as u32;

    let status = match status_num {
        0 => TestStatus::Passed,
        1 => TestStatus::Failed,
        2 => TestStatus::Skipped,
        3 => TestStatus::Todo,
        _ => TestStatus::Failed,
    };

    let duration = object
        .get_property("duration")?
        .as_number()
        .unwrap_or(0.0) as u64;

    // Parse error if present
    let error = if let Ok(error_val) = object.get_property("error") {
        if !error_val.is_undefined() && !error_val.is_null() {
            if let Ok(error_obj) = error_val.as_object() {
                let message = error_obj
                    .get_property("message")
                    .and_then(|v| v.as_string())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|_| "Unknown error".to_string());
                let stack = error_obj
                    .get_property("stack")
                    .and_then(|v| v.as_string())
                    .map(|s| s.to_string())
                    .ok();
                Some(TestError { message, stack })
            } else {
                let msg = error_val
                    .as_string()
                    .map(|s| s.to_string())
                    .unwrap_or_else(|_| "Unknown error".to_string());
                Some(TestError {
                    message: msg,
                    stack: None,
                })
            }
        } else {
            None
        }
    } else {
        None
    };

    Ok(TestResult {
        name,
        status,
        duration,
        error,
    })
}

pub const TEST_LIBRARY: &str = include_str!("../../build/@std/dist/test/index.js");
