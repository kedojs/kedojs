use clap::{Parser, Subcommand};
use kedo_runtime::runtime::Runtime;

mod std_loader;
mod testing;

#[cfg(feature = "dhat-heap")]
#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

const STD_INDEX: &str = include_str!("../build/@std/dist/index.js");

#[derive(Parser)]
#[command(name = "Kedo")]
#[command(
    version = "0.0.1",
    about = "Kedo",
    long_about = "Kedo is a JavaScript runtime written in Rust and powered by JavaScriptCore"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,

    /// Turn debugging information on
    #[arg(short, long, action = clap::ArgAction::Count)]
    debug: u8,
}

#[derive(Subcommand)]
enum Commands {
    /// Run a script
    Run {
        /// Enable strict mode
        #[arg(short, long)]
        strict: bool,

        /// Path to the script
        file: String,
    },
    /// Run tests
    Test {
        /// Paths to test files or directories (defaults to current directory)
        paths: Vec<String>,

        /// Filter tests by name (substring match)
        #[arg(short, long)]
        filter: Option<String>,

        /// Reporter format: pretty, dot
        #[arg(short, long, default_value = "pretty")]
        reporter: String,

        /// Default test timeout in milliseconds
        #[arg(short, long, default_value = "5000")]
        timeout: u64,
    },
    /// Build a project
    Bundle {
        /// Path to the project
        #[arg(short, long)]
        output: String,

        #[arg(short, long)]
        entry: String,

        /// Minify the output
        #[arg(short, long)]
        minify: bool,
    },
}

fn create_tokio_runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .enable_io()
        .enable_time()
        .event_interval(61)
        .max_io_events_per_tick(3024)
        .global_queue_interval(31)
        .max_blocking_threads(8)
        .build()
        .unwrap()
}

fn main() {
    #[cfg(feature = "dhat-heap")]
    let _profiler = dhat::Profiler::new_heap();

    let cli = Cli::parse();

    match &cli.command {
        Some(Commands::Run { strict, file }) => {
            if *strict {
                println!("Strict mode enabled");
            }

            let mut runtime = Runtime::new();
            runtime.add_loader(std_loader::StdModuleLoader::default());
            // Load the standard library
            let result =
                runtime.evaluate_module_from_source(STD_INDEX, "src/@std/index.js", None);
            match result {
                Ok(_) => {}
                Err(e) => {
                    println!("Error: {}", e.message().unwrap());
                }
            }

            create_tokio_runtime().block_on(async {
                let result = runtime.evaluate_module(file);
                match result {
                    Ok(_) => {
                        runtime.idle().await;
                    }
                    Err(e) => {
                        println!("Error CLI: {}", e.message().unwrap());
                    }
                }
            });
        }
        Some(Commands::Test {
            paths,
            filter,
            reporter,
            timeout,
        }) => {
            let args = testing::common::TestArgs {
                paths: if paths.is_empty() {
                    vec![".".to_string()]
                } else {
                    paths.clone()
                },
                filter: filter.clone(),
                reporter: testing::common::ReporterKind::from(reporter.as_str()),
                timeout: *timeout,
            };

            let coordinator = testing::context::TestCoordinator::new(args);
            let exit_code = coordinator.run();
            std::process::exit(exit_code);
        }
        // Some(Commands::Bundle {
        //     output,
        //     entry,
        //     minify,
        // }) => {
        //     // let args = BundleArgs {
        //     //     external_modules: vec!["@kedo:op/web".to_string()],
        //     //     entry: entry.into(),
        //     //     output: output.into(),
        //     //     minify: *minify,
        //     // };

        //     // let result = bundler::bundle(args);
        //     // match result {
        //     //     Ok(_) => {
        //     //         println!("Bundle complete");
        //     //     }
        //     //     Err(e) => {
        //     //         println!("Error: {}", e);
        //     //     }
        //     // }
        // }
        _ => {}
    }
}
