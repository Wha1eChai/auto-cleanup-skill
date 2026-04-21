mod commands;
mod config;
mod drive_audit;
mod extensions;
mod git_artifacts;
mod inventory;
mod output;
mod path_rules;
mod planner;
mod process_snapshot;

use std::path::PathBuf;

use anyhow::Result;
use clap::{Args, Parser, Subcommand, ValueEnum};

#[derive(Parser, Debug)]
#[command(
    name = "acs",
    version,
    about = "auto-cleanup-skill: fast filesystem audit and cleanup planner for AI agents"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    Scan(ScanArgs),
    Processes(ProcessesArgs),
    Report(ReportArgs),
    Plan(PlanArgs),
    Doctor(DoctorArgs),
    Clean(CleanArgs),
    Drive(DriveArgs),
}

#[derive(Args, Debug)]
pub struct ScanArgs {
    #[arg(long, default_value = "config")]
    config_dir: PathBuf,
    #[arg(long)]
    output: Option<PathBuf>,
    #[arg(long, default_value_t = 10)]
    top_n: usize,
    #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
    format: OutputFormat,
    #[arg(long)]
    skip_git_artifacts: bool,
    #[arg(long)]
    skip_extension_duplicates: bool,
}

#[derive(Args, Debug)]
pub struct ProcessesArgs {
    #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
    format: OutputFormat,
    #[arg(long)]
    output: Option<PathBuf>,
}

#[derive(Args, Debug)]
pub struct ReportArgs {
    #[arg(long)]
    inventory: PathBuf,
    #[arg(long)]
    processes: Option<PathBuf>,
    #[arg(long, value_enum, default_value_t = OutputFormat::Markdown)]
    format: OutputFormat,
    #[arg(long)]
    output: Option<PathBuf>,
}

#[derive(Args, Debug)]
pub struct DoctorArgs {
    #[arg(long, default_value = "config")]
    config_dir: PathBuf,
    #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
    format: OutputFormat,
    #[arg(long)]
    output: Option<PathBuf>,
}

#[derive(Args, Debug)]
pub struct PlanArgs {
    #[arg(long)]
    inventory: Option<PathBuf>,
    #[arg(long)]
    drive_audit: Option<PathBuf>,
    #[arg(long)]
    processes: Option<PathBuf>,
    #[arg(long, default_value = "config\\reclaim_policy.json")]
    policy: PathBuf,
    #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
    format: OutputFormat,
    #[arg(long)]
    output: Option<PathBuf>,
    #[arg(long)]
    markdown: Option<PathBuf>,
}

#[derive(Args, Debug)]
pub struct CleanArgs {
    #[arg(long)]
    plan: PathBuf,
    #[arg(long)]
    include_review_path: Vec<PathBuf>,
    #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
    format: OutputFormat,
    #[arg(long)]
    output: Option<PathBuf>,
    #[arg(long)]
    dry_run: bool,
}

#[derive(Args, Debug)]
pub struct DriveArgs {
    #[arg(long)]
    root: PathBuf,
    #[arg(long, default_value_t = 20)]
    top_n: usize,
    #[arg(long, default_value_t = 2)]
    hotspot_depth: usize,
    #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
    format: OutputFormat,
    #[arg(long)]
    output: Option<PathBuf>,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, ValueEnum)]
pub enum OutputFormat {
    Json,
    Markdown,
    Summary,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Scan(args) => commands::scan::run(args),
        Command::Processes(args) => commands::processes::run(args),
        Command::Report(args) => commands::report::run(args),
        Command::Plan(args) => commands::plan::run(args),
        Command::Doctor(args) => commands::doctor::run(args),
        Command::Clean(args) => commands::clean::run(args),
        Command::Drive(args) => commands::drive::run(args),
    }
}
