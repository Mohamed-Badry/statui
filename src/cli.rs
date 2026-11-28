use std::borrow::Cow;
use std::path::PathBuf;

use clap::{Parser, ValueEnum};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Preset {
    Dev,
    Ai,
    Cloud,
    All,
}

impl Preset {
    pub fn toml_str(self) -> Cow<'static, str> {
        match self {
            Preset::Dev => Cow::Borrowed(include_str!("../presets/dev_registries.toml")),
            Preset::Ai => Cow::Borrowed(include_str!("../presets/ai_llm.toml")),
            Preset::Cloud => Cow::Borrowed(include_str!("../presets/cloud_infra.toml")),
            Preset::All => {
                let mut combined = String::from(
                    "# Combined preset: Dev Registries + AI & LLM + Cloud & Infrastructure\n\
                     default_interval = 15\n\
                     default_timeout = 5\n",
                );
                for part in [
                    include_str!("../presets/dev_registries.toml"),
                    include_str!("../presets/ai_llm.toml"),
                    include_str!("../presets/cloud_infra.toml"),
                ] {
                    combined.push('\n');
                    for line in part.lines() {
                        let trimmed = line.trim_start();
                        if trimmed.starts_with("default_interval")
                            || trimmed.starts_with("default_timeout")
                        {
                            continue;
                        }
                        combined.push_str(line);
                        combined.push('\n');
                    }
                }
                Cow::Owned(combined)
            }
        }
    }
}

#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
pub struct Cli {
    /// Path to a custom config file (defaults to ./statui.toml)
    #[arg(value_name = "FILE", value_hint = clap::ValueHint::FilePath)]
    pub config_path: Option<PathBuf>,

    /// Create a starter statui.toml (or write the chosen --preset) and exit
    #[arg(long, conflicts_with_all = ["interval", "timeout"])]
    pub init: bool,

    /// Use a built-in preset configuration instead of a local file
    #[arg(short, long, value_enum, conflicts_with = "config_path")]
    pub preset: Option<Preset>,

    /// Override the default global check interval (default: 60s)
    #[arg(short, long, value_name = "SECONDS", value_parser = clap::value_parser!(u64).range(1..))]
    pub interval: Option<u64>,

    /// Override the default global request timeout (default: 5s)
    #[arg(short, long, value_name = "SECONDS", value_parser = clap::value_parser!(u64).range(1..))]
    pub timeout: Option<u64>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{ConfigOptions, ConfigSource, StatuiConfig};

    #[test]
    fn test_all_embedded_presets_build_cleanly() {
        let mut individual_total = 0;

        for preset in [Preset::Dev, Preset::Ai, Preset::Cloud] {
            let conf = StatuiConfig::build(ConfigOptions {
                source: ConfigSource::Embedded(preset.toml_str()),
                ..Default::default()
            })
            .unwrap_or_else(|e| panic!("Preset {:?} failed to build: {e}", preset));

            assert!(
                !conf.endpoints.is_empty(),
                "Preset {:?} should define at least one endpoint",
                preset
            );
            individual_total += conf.endpoints.len();
        }

        let all_conf = StatuiConfig::build(ConfigOptions {
            source: ConfigSource::Embedded(Preset::All.toml_str()),
            ..Default::default()
        })
        .expect("Preset::All failed to build");

        assert_eq!(all_conf.endpoints.len(), individual_total);
    }
}
