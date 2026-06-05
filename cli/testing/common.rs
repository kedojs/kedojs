/// Test status for individual test cases
#[derive(Debug, Clone, PartialEq)]
pub enum TestStatus {
    Passed,
    Failed,
    Skipped,
    Todo,
}

/// Represents a single test case result
#[derive(Debug, Clone)]
pub struct TestResult {
    /// Full qualified test name (e.g. "Suite > Nested > test name")
    pub name: String,
    /// Test outcome
    pub status: TestStatus,
    /// Duration in milliseconds
    pub duration: u64,
    /// Error message if the test failed
    pub error: Option<TestError>,
}

/// Error details for a failed test
#[derive(Debug, Clone)]
pub struct TestError {
    pub message: String,
    pub stack: Option<String>,
}

/// Aggregated results for a suite (a describe block)
#[derive(Debug, Clone, Default)]
pub struct SuiteResult {
    /// Suite name
    pub name: String,
    /// Flat list of test results in this suite (not nested)
    pub tests: Vec<TestResult>,
    /// Nested suite results
    pub suites: Vec<SuiteResult>,
}

impl SuiteResult {
    pub fn new(name: String) -> Self {
        Self {
            name,
            tests: Vec::new(),
            suites: Vec::new(),
        }
    }
}

/// Summary of a full test file execution
#[derive(Debug, Default)]
pub struct TestSummary {
    /// File that was tested
    pub file: String,
    /// Counts
    pub passed: u32,
    pub failed: u32,
    pub skipped: u32,
    pub todo: u32,
    /// Total duration in milliseconds
    pub duration: u64,
    /// Root suite results
    pub suites: Vec<SuiteResult>,
    /// Failed test details for reporting
    pub failures: Vec<TestResult>,
}

impl TestSummary {
    pub fn total(&self) -> u32 {
        self.passed + self.failed + self.skipped + self.todo
    }

    /// Merge another summary into this one (for aggregate reporting)
    pub fn merge(&mut self, other: &TestSummary) {
        self.passed += other.passed;
        self.failed += other.failed;
        self.skipped += other.skipped;
        self.todo += other.todo;
        self.duration += other.duration;
        self.failures.extend(other.failures.iter().cloned());
    }

    /// Build summary by walking the suite tree
    pub fn from_suite(file: String, root: &SuiteResult, duration: u64) -> Self {
        let mut summary = TestSummary {
            file,
            duration,
            ..Default::default()
        };
        Self::count_results(&mut summary, root);
        summary.suites = root.suites.clone();
        summary
    }

    fn count_results(summary: &mut TestSummary, suite: &SuiteResult) {
        for test in &suite.tests {
            match test.status {
                TestStatus::Passed => summary.passed += 1,
                TestStatus::Failed => {
                    summary.failed += 1;
                    summary.failures.push(test.clone());
                }
                TestStatus::Skipped => summary.skipped += 1,
                TestStatus::Todo => summary.todo += 1,
            }
        }
        for nested in &suite.suites {
            Self::count_results(summary, nested);
        }
    }
}

/// CLI arguments for the test subcommand
#[derive(Debug, Clone)]
pub struct TestArgs {
    /// Paths to test files or directories
    pub paths: Vec<String>,
    /// Filter tests by name (substring match)
    pub filter: Option<String>,
    /// Reporter format
    pub reporter: ReporterKind,
    /// Default test timeout in ms
    pub timeout: u64,
}

impl Default for TestArgs {
    fn default() -> Self {
        Self {
            paths: vec![".".to_string()],
            filter: None,
            reporter: ReporterKind::Pretty,
            timeout: 5000,
        }
    }
}

/// Available reporter formats
#[derive(Debug, Clone)]
pub enum ReporterKind {
    Pretty,
    Dot,
}

impl From<&str> for ReporterKind {
    fn from(s: &str) -> Self {
        match s {
            "dot" => ReporterKind::Dot,
            _ => ReporterKind::Pretty,
        }
    }
}
