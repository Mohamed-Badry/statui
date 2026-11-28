use std::path::PathBuf;

use clap::Parser;

#[derive(Parser, Debug)]
#[command(version, about)]
pub struct Cli {
    /// Sets a custom config file
    config: Option<PathBuf>,

    #[arg(long)]
    init: bool,

    /// Override the default global interval (60 seconds)
    #[arg(short, long)]
    interval: Option<u64>,

    /// Override the default global timeout (5 seconds)
    #[arg(short, long)]
    timeout: Option<u64>,
}
