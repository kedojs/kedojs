use crate::testing::{
    common::{ReporterKind, TestArgs, TestSummary},
    reporter::{DotReporter, PrettyReporter, Reporter},
    runner::TestRunner,
    scanner::{FileScanner, Pattern, ScanConfig},
};
use std::path::Path;
use std::time::Instant;

/// Orchestrates test discovery, execution, and reporting.
pub struct TestCoordinator {
    args: TestArgs,
}

impl TestCoordinator {
    pub fn new(args: TestArgs) -> Self {
        TestCoordinator { args }
    }

    /// Discover test files based on the provided paths.
    fn discover_files(&self) -> Vec<String> {
        let mut all_files: Vec<String> = Vec::new();

        for path_str in &self.args.paths {
            let path = Path::new(path_str);

            if path.is_file() {
                // Direct file path — use as-is
                all_files.push(path_str.clone());
            } else if path.is_dir() {
                // Directory — scan for test files
                let pattern = Pattern::any(vec![
                    Pattern::glob("*.test.ts"),
                    Pattern::glob("*.spec.ts"),
                    Pattern::glob("*.test.js"),
                    Pattern::glob("*.spec.js"),
                ]);

                let config = ScanConfig::new(path_str)
                    .with_pattern(pattern)
                    .with_parallel(true);

                let scanner = FileScanner::new(config);
                let entries = scanner.scan_entries();
                for entry in entries {
                    all_files.push(entry.path_string());
                }
            } else {
                eprintln!("Warning: '{}' is not a valid file or directory", path_str);
            }
        }

        all_files.sort();
        all_files
    }

    /// Run all discovered tests sequentially, reporting as we go.
    pub fn run(&self) -> i32 {
        let files = self.discover_files();

        if files.is_empty() {
            eprintln!("No test files found.");
            return 1;
        }

        let reporter: Box<dyn Reporter> = match self.args.reporter {
            ReporterKind::Pretty => Box::new(PrettyReporter::new()),
            ReporterKind::Dot => Box::new(DotReporter::new()),
        };

        let tokio_runtime = tokio::runtime::Builder::new_current_thread()
            .enable_io()
            .enable_time()
            .build();
        let tokio_runtime = match tokio_runtime {
            Ok(runtime) => runtime,
            Err(error) => {
                eprintln!("Failed to create Tokio runtime: {error}");
                return 1;
            }
        };

        let overall_start = Instant::now();
        let mut aggregate = TestSummary::default();
        let file_count = files.len();
        let mut file_summaries: Vec<TestSummary> = Vec::new();

        reporter.on_run_start(file_count);

        for file in &files {
            let runner = TestRunner::new(
                file.clone(),
                self.args.filter.clone(),
                self.args.timeout,
            );
            let result = tokio_runtime.block_on(async { runner.run().await });

            match result {
                Ok(summary) => {
                    reporter.on_file_result(&summary);
                    aggregate.merge(&summary);
                    file_summaries.push(summary);
                }
                Err(err) => {
                    reporter.on_file_error(file, &err);
                    aggregate.failed += 1;
                }
            }
        }

        let total_duration = overall_start.elapsed().as_millis() as u64;
        aggregate.duration = total_duration;

        reporter.on_run_complete(&aggregate, file_count);

        if aggregate.failed > 0 {
            1
        } else {
            0
        }
    }
}
