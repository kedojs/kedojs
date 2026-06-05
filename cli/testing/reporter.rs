use crate::testing::common::{SuiteResult, TestStatus, TestSummary};

/// Reporter trait — output test results in different formats
pub trait Reporter {
    fn on_run_start(&self, file_count: usize);
    fn on_file_result(&self, summary: &TestSummary);
    fn on_file_error(&self, file: &str, error: &str);
    fn on_run_complete(&self, aggregate: &TestSummary, file_count: usize);
}

// ─── ANSI color helpers ───

const RESET: &str = "\x1b[0m";
const BOLD: &str = "\x1b[1m";
const DIM: &str = "\x1b[2m";
const RED: &str = "\x1b[31m";
const GREEN: &str = "\x1b[32m";
const YELLOW: &str = "\x1b[33m";
const CYAN: &str = "\x1b[36m";
const WHITE: &str = "\x1b[37m";
const BG_RED: &str = "\x1b[41m";
const BG_GREEN: &str = "\x1b[42m";

// ─── Pretty Reporter (Jest-like) ───

pub struct PrettyReporter;

impl PrettyReporter {
    pub fn new() -> Self {
        PrettyReporter
    }

    fn print_suite(&self, suite: &SuiteResult, depth: usize) {
        let indent = "  ".repeat(depth);

        if !suite.name.is_empty() && suite.name != "root" {
            println!("{}{}{}{}", indent, BOLD, suite.name, RESET);
        }

        for test in &suite.tests {
            let (icon, color) = match test.status {
                TestStatus::Passed => ("\u{2713}", GREEN),
                TestStatus::Failed => ("\u{2717}", RED),
                TestStatus::Skipped => ("\u{25CB}", YELLOW),
                TestStatus::Todo => ("\u{270E}", CYAN),
            };

            let duration_str = if test.duration > 0 {
                format!(" {}({}ms){}", DIM, test.duration, RESET)
            } else {
                String::new()
            };

            println!(
                "{}  {}{} {}{}{}",
                indent, color, icon, test.name, RESET, duration_str
            );

            if let Some(ref error) = test.error {
                println!("{}    {}{}{}", indent, RED, error.message, RESET);
                if let Some(ref stack) = error.stack {
                    for line in stack.lines().take(3) {
                        println!("{}    {}{}{}", indent, DIM, line.trim(), RESET);
                    }
                }
            }
        }

        for nested in &suite.suites {
            self.print_suite(nested, depth + 1);
        }
    }
}

impl Reporter for PrettyReporter {
    fn on_run_start(&self, file_count: usize) {
        println!();
        println!(
            "{}Running {} test file{}...{}",
            DIM,
            file_count,
            if file_count != 1 { "s" } else { "" },
            RESET,
        );
        println!();
    }

    fn on_file_result(&self, summary: &TestSummary) {
        let label = if summary.failed > 0 {
            format!("{}{}{} FAIL {}", BG_RED, BOLD, WHITE, RESET)
        } else {
            format!("{}{}{} PASS {}", BG_GREEN, BOLD, WHITE, RESET)
        };

        println!("{} {}", label, summary.file);
        println!();

        for suite in &summary.suites {
            self.print_suite(suite, 1);
        }

        println!();
    }

    fn on_file_error(&self, file: &str, error: &str) {
        println!("{}{}{} ERROR {} {}", BG_RED, BOLD, WHITE, RESET, file);
        println!("  {}{}{}", RED, error, RESET);
        println!();
    }

    fn on_run_complete(&self, aggregate: &TestSummary, file_count: usize) {
        // Print failures summary if any
        if !aggregate.failures.is_empty() {
            println!("{}Failures:{}", BOLD, RESET);
            println!();
            for (i, failure) in aggregate.failures.iter().enumerate() {
                println!("  {}{}) {}{}", RED, i + 1, failure.name, RESET,);
                if let Some(ref error) = failure.error {
                    println!("     {}{}{}", RED, error.message, RESET);
                }
            }
            println!();
        }

        // Summary line
        println!(
            "{}Test Suites:{}  {} file{}",
            BOLD,
            RESET,
            file_count,
            if file_count != 1 { "s" } else { "" },
        );

        let mut parts: Vec<String> = Vec::new();
        if aggregate.passed > 0 {
            parts.push(format!(
                "{}{}{} passed{}",
                GREEN, BOLD, aggregate.passed, RESET
            ));
        }
        if aggregate.failed > 0 {
            parts.push(format!(
                "{}{}{} failed{}",
                RED, BOLD, aggregate.failed, RESET
            ));
        }
        if aggregate.skipped > 0 {
            parts.push(format!(
                "{}{}{} skipped{}",
                YELLOW, BOLD, aggregate.skipped, RESET
            ));
        }
        if aggregate.todo > 0 {
            parts.push(format!("{}{}{} todo{}", CYAN, BOLD, aggregate.todo, RESET));
        }
        parts.push(format!("{} total", aggregate.total()));

        println!("{}Tests:{}       {}", BOLD, RESET, parts.join(", "));

        let duration_secs = aggregate.duration as f64 / 1000.0;
        println!("{}Time:{}        {:.3}s", BOLD, RESET, duration_secs);
        println!();

        if aggregate.failed > 0 {
            println!("{}{}Some tests failed.{}", RED, BOLD, RESET);
        } else {
            println!("{}{}All tests passed!{}", GREEN, BOLD, RESET);
        }
        println!();
    }
}

// ─── Dot Reporter (compact) ───

pub struct DotReporter;

impl DotReporter {
    pub fn new() -> Self {
        DotReporter
    }
}

impl Reporter for DotReporter {
    fn on_run_start(&self, _file_count: usize) {}

    fn on_file_result(&self, summary: &TestSummary) {
        fn print_dots(suite: &SuiteResult) {
            for test in &suite.tests {
                match test.status {
                    TestStatus::Passed => print!("{}.{}", GREEN, RESET),
                    TestStatus::Failed => print!("{}F{}", RED, RESET),
                    TestStatus::Skipped => print!("{}s{}", YELLOW, RESET),
                    TestStatus::Todo => print!("{}t{}", CYAN, RESET),
                }
            }
            for nested in &suite.suites {
                print_dots(nested);
            }
        }

        for suite in &summary.suites {
            print_dots(suite);
        }
    }

    fn on_file_error(&self, _file: &str, _error: &str) {
        print!("{}E{}", RED, RESET);
    }

    fn on_run_complete(&self, aggregate: &TestSummary, file_count: usize) {
        println!();
        println!();

        // Print failures
        if !aggregate.failures.is_empty() {
            println!("{}Failures:{}", BOLD, RESET);
            for failure in &aggregate.failures {
                println!("  {}\u{2717} {}{}", RED, failure.name, RESET);
                if let Some(ref error) = failure.error {
                    println!("    {}", error.message);
                }
            }
            println!();
        }

        println!(
            "{} tests, {} passed, {} failed ({} files, {:.3}s)",
            aggregate.total(),
            aggregate.passed,
            aggregate.failed,
            file_count,
            aggregate.duration as f64 / 1000.0
        );
    }
}
