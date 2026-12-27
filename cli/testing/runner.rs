use crate::std_loader::StdModuleLoader;
use crate::testing::{
    common::TestSummary,
    test_module::{TestCompletionSink, TestRunnerModule, TEST_LIBRARY},
};
use kedo_runtime::runtime::Runtime;
use std::cell::RefCell;
use std::rc::Rc;

const STD_INDEX: &str = include_str!("../../build/@std/dist/index.js");

fn js_error_message(error: &rust_jsc::JSError) -> String {
    error
        .message()
        .map(|message| message.to_string())
        .unwrap_or_else(|_| "<unprintable JavaScript error>".to_string())
}

/// Runs a single test file in an isolated JS runtime.
pub struct TestRunner {
    file: String,
    filter: Option<String>,
    timeout: u64,
}

impl TestRunner {
    pub fn new(file: String, filter: Option<String>, timeout: u64) -> Self {
        TestRunner {
            file,
            filter,
            timeout,
        }
    }

    /// Execute the test file and return the summary.
    ///
    /// Flow:
    /// 1. Create a fresh Runtime
    /// 2. Register the test runner module (`@kedo:test/runner`) which exposes
    ///    `__kedoTestComplete` callback to JS
    /// 3. Load the std library (globals like fetch, Headers, etc.)
    /// 4. Load the test framework library (@kedo/test)
    /// 5. Evaluate the user's test file (registers describe/test blocks)
    /// 6. Call `globalThis.__kedoRunTests()` to trigger execution
    /// 7. Run the event loop (`runtime.idle()`) so async tests complete
    /// 8. Read the summary from the completion sink
    pub async fn run(&self) -> Result<TestSummary, String> {
        let sink = Rc::new(RefCell::new(TestCompletionSink::new()));

        let mut runtime = Runtime::new().map_err(|error| {
            format!("Failed to initialize runtime: {}", js_error_message(&error))
        })?;
        runtime.add_loader(StdModuleLoader::default());

        // Register the test runner module (provides __kedoTestComplete op)
        let test_module = TestRunnerModule::new(sink.clone(), self.file.clone());
        runtime.add_source(test_module).map_err(|error| {
            format!(
                "Failed to register test runner module: {}",
                js_error_message(&error)
            )
        })?;

        // Load std library (globals: fetch, Headers, URL, etc.)
        runtime
            .evaluate_module_from_source(STD_INDEX, "src/@std/index.js", None)
            .map_err(|e| format!("Failed to load std: {}", js_error_message(&e)))?;

        runtime
            .evaluate_script(&self.test_options_script(), None)
            .map_err(|e| {
                format!("Failed to configure test runner: {}", js_error_message(&e))
            })?;

        // Load the test framework
        runtime
            .evaluate_module_from_source(TEST_LIBRARY, "@kedo:test/runtime", None)
            .map_err(|e| {
                format!("Failed to load test framework: {}", js_error_message(&e))
            })?;

        // Evaluate the test file (synchronous: registers describe/test blocks)
        runtime.evaluate_module(self.file.as_str()).map_err(|e| {
            format!(
                "Failed to load test file '{}': {}",
                self.file,
                js_error_message(&e)
            )
        })?;

        // Trigger test execution from JS side
        runtime
            .evaluate_script("globalThis.__kedoRunTests();", None)
            .map_err(|e| {
                format!("Failed to start test execution: {}", js_error_message(&e))
            })?;

        // Run the event loop to completion (handles async tests, timers, etc.)
        runtime.idle().await.map_err(|e| {
            format!("Runtime event loop failed: {}", js_error_message(&e))
        })?;

        // Extract the summary
        let sink_ref = sink.borrow();
        match &sink_ref.summary {
            Some(summary) => Ok(TestSummary {
                file: self.file.clone(),
                passed: summary.passed,
                failed: summary.failed,
                skipped: summary.skipped,
                todo: summary.todo,
                duration: summary.duration,
                suites: summary.suites.clone(),
                failures: summary.failures.clone(),
            }),
            None => Err(format!(
                "Test file '{}' did not produce results. Make sure it uses describe()/test().",
                self.file
            )),
        }
    }

    fn test_options_script(&self) -> String {
        let filter = self
            .filter
            .as_deref()
            .map(js_string_literal)
            .unwrap_or_else(|| "null".to_string());
        format!(
            "globalThis.__kedoTestOptions = {{ filter: {}, timeout: {} }};",
            filter, self.timeout
        )
    }
}

fn js_string_literal(value: &str) -> String {
    let mut output = String::with_capacity(value.len() + 2);
    output.push('"');
    for ch in value.chars() {
        match ch {
            '\\' => output.push_str("\\\\"),
            '"' => output.push_str("\\\""),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            '\u{08}' => output.push_str("\\b"),
            '\u{0c}' => output.push_str("\\f"),
            ch if ch.is_control() => {
                output.push_str(&format!("\\u{:04x}", ch as u32));
            }
            ch => output.push(ch),
        }
    }
    output.push('"');
    output
}
