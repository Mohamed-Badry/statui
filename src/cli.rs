use std::path::PathBuf;

use clap::Parser;

#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
pub struct Cli {
    /// Path to a custom config file (defaults to ./statui.toml)
    #[arg(value_name = "FILE", value_hint = clap::ValueHint::FilePath)]
    pub config_path: Option<PathBuf>,

    /// Create a starter statui.toml in the current directory (or at FILE) and exit
    #[arg(long, conflicts_with_all = ["interval", "timeout"])]
    pub init: bool,

    /// Override the default global check interval (default: 60s)
    #[arg(short, long, value_name = "SECONDS", value_parser = clap::value_parser!(u64).range(1..))]
    pub interval: Option<u64>,

    /// Override the default global request timeout (default: 5s)
    #[arg(short, long, value_name = "SECONDS", value_parser = clap::value_parser!(u64).range(1..))]
    pub timeout: Option<u64>,
}
