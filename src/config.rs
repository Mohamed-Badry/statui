use color_eyre::Result;
use config::{Config, File, FileFormat};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::shellexpand::{expand_auth, expand_body, expand_headers, expand_url};

const APP_QUALIFIER: &str = "com";
const APP_ORGANIZATION: &str = "statui";
const APP_NAME: &str = "statui";

#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct FileBody {
    pub file: PathBuf,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(untagged)]
pub enum BodyConfig {
    // Matches: body = { file = "path/to/payload.json" }
    File(FileBody),

    // Matches: body = '{"raw": "string"}' or body = "plain text"
    Raw(String),

    // Matches: body = { key = "value", count = 42 } or [1, 2, 3]
    Json(serde_json::Value),
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct BasicAuth {
    pub username: String,
    pub password: Option<String>,
}

#[derive(Debug, Default, Clone)]
pub enum ConfigSource {
    /// Merge global config (~/.config/statui/config.toml) with optional ./statui.toml
    #[default]
    Default,
    /// Merge global config with an explicit, required config file
    File(PathBuf),
    /// Load an embedded preset TOML string directly (isolated from global config)
    Embedded(Cow<'static, str>),
}

#[derive(Debug, Clone, Default)]
pub struct ConfigOptions {
    pub source: ConfigSource,
    pub interval: Option<u64>,
    pub timeout: Option<u64>,
}

/// The configuration for a single endpoint.
///
/// This maps directly to the `[[endpoints]]` block in statui.toml.
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Endpoint {
    pub name: String,
    pub url: String,

    // -- Optional Overrides --
    pub interval: Option<u64>,
    pub timeout: Option<u64>,
    pub method: Option<String>,
    pub skip_cert_verification: Option<bool>,

    #[serde(default)]
    pub headers: HashMap<String, String>,
    pub body: Option<BodyConfig>,
    pub basic_auth: Option<BasicAuth>,
}

/// The full configuration for statui
///
/// Loaded from the file statui.toml or ~/.config/statui/config.toml.
#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(default)]
pub struct StatuiConfig {
    pub default_interval: u64,
    pub default_timeout: u64,

    #[serde(default)]
    pub endpoints: Vec<Endpoint>,
}

/// Default configuration for all endpoints
impl Default for StatuiConfig {
    fn default() -> Self {
        Self {
            default_interval: 60,
            default_timeout: 5,
            endpoints: Vec::new(),
        }
    }
}

impl StatuiConfig {
    /// Build a `StatuiConfig` by layering built-in defaults, config files (or an embedded
    /// preset), and optional CLI overrides, then expanding environment variables.
    pub fn build(config_options: ConfigOptions) -> Result<StatuiConfig> {
        // default config
        let mut builder = Config::builder().add_source(Config::try_from(&StatuiConfig::default())?);

        match config_options.source {
            ConfigSource::Default => {
                if let Some(config_dir) = get_config_dir_path() {
                    builder = builder
                        .add_source(File::from(config_dir.join("config.toml")).required(false));
                }
                builder = builder.add_source(File::from(Path::new("statui.toml")).required(false));
            }
            ConfigSource::File(path) => {
                if let Some(config_dir) = get_config_dir_path() {
                    builder = builder
                        .add_source(File::from(config_dir.join("config.toml")).required(false));
                }
                builder = builder.add_source(File::from(path).required(true));
            }
            ConfigSource::Embedded(toml) => {
                builder = builder.add_source(File::from_str(&toml, FileFormat::Toml));
            }
        }

        builder = builder
            .set_override_option("default_interval", config_options.interval)?
            .set_override_option("default_timeout", config_options.timeout)?;

        let mut config = builder.build()?.try_deserialize::<StatuiConfig>()?;

        // shell expansion for the endpoints
        for endpoint in config.endpoints.iter_mut() {
            expand_url(endpoint)?;
            expand_auth(endpoint)?;
            expand_body(endpoint)?;
            expand_headers(endpoint)?;
        }
        Ok(config)
    }
}

pub fn get_config_dir_path() -> Option<PathBuf> {
    ProjectDirs::from(APP_QUALIFIER, APP_ORGANIZATION, APP_NAME)
        .map(|proj_dirs| proj_dirs.config_dir().to_path_buf())
}

// Helper function I use in the welcome message to show the user where to put the config file
pub fn get_default_config_dir() -> String {
    match get_config_dir_path() {
        Some(config_dir) => config_dir.to_string_lossy().to_string(),
        None => "your system config directory".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_endpoint(toml_str: &str) -> Endpoint {
        config::Config::builder()
            .add_source(config::File::from_str(toml_str, config::FileFormat::Toml))
            .build()
            .expect("Failed to build config")
            .try_deserialize()
            .expect("Failed to deserialize Endpoint")
    }

    #[test]
    fn test_deserialize_raw_string_body() {
        let toml_str = r#"
            name = "Test Raw"
            url = "https://example.com"
            method = "PUT"
            body = "raw plaintext payload"
        "#;
        let endpoint = parse_endpoint(toml_str);
        assert_eq!(endpoint.method.as_deref(), Some("PUT"));
        match endpoint.body {
            Some(BodyConfig::Raw(text)) => assert_eq!(text, "raw plaintext payload"),
            other => panic!("Expected BodyConfig::Raw, got {:?}", other),
        }
    }

    #[test]
    fn test_deserialize_file_body() {
        let toml_str = r#"
            name = "Test File"
            url = "https://example.com"
            method = "POST"
            body = { file = "presets/ai_llm.toml" }
        "#;
        let endpoint = parse_endpoint(toml_str);
        match endpoint.body {
            Some(BodyConfig::File(FileBody { file })) => {
                assert_eq!(file, PathBuf::from("presets/ai_llm.toml"));
            }
            other => panic!("Expected BodyConfig::File, got {:?}", other),
        }
    }

    #[test]
    fn test_headers_inline() {
        let toml_str = r#"
            name = "Test Headers"
            url = "https://example.com"
            headers = { "Authorization" = "Bearer secret123", "X-Custom" = "hello" }
        "#;
        let endpoint = parse_endpoint(toml_str);
        assert_eq!(
            endpoint.headers.get("Authorization").map(|s| s.as_str()),
            Some("Bearer secret123")
        );
        assert_eq!(
            endpoint.headers.get("X-Custom").map(|s| s.as_str()),
            Some("hello")
        );
    }

    #[test]
    fn test_headers_subtable() {
        let toml_str = r#"
            name = "Test Subtable Headers"
            url = "https://example.com"

            [headers]
            Authorization = "Bearer env-secret"
            X-Environment = "staging"
        "#;
        let endpoint = parse_endpoint(toml_str);
        assert_eq!(
            endpoint.headers.get("Authorization").map(|s| s.as_str()),
            Some("Bearer env-secret")
        );
        assert_eq!(
            endpoint.headers.get("X-Environment").map(|s| s.as_str()),
            Some("staging")
        );
    }

    #[test]
    fn test_basic_auth_inline() {
        let toml_str = r#"
            name = "Test Basic Auth"
            url = "https://example.com"
            basic_auth = { username = "admin", password = "secret123" }
        "#;
        let endpoint = parse_endpoint(toml_str);
        assert_eq!(
            endpoint.basic_auth,
            Some(BasicAuth {
                username: "admin".to_string(),
                password: Some("secret123".to_string()),
            })
        );
    }

    #[test]
    fn test_basic_auth_subtable_without_password() {
        let toml_str = r#"
            name = "Test Basic Auth No Pass"
            url = "https://example.com"

            [basic_auth]
            username = "admin"
        "#;
        let endpoint = parse_endpoint(toml_str);
        assert_eq!(
            endpoint.basic_auth,
            Some(BasicAuth {
                username: "admin".to_string(),
                password: None,
            })
        );
    }

    #[test]
    fn test_endpoint_defaults() {
        let toml_str = r#"
            name = "Minimal Endpoint"
            url = "https://example.com"
        "#;
        let endpoint = parse_endpoint(toml_str);
        assert_eq!(endpoint.name, "Minimal Endpoint");
        assert_eq!(endpoint.method, None);
        assert_eq!(endpoint.interval, None);
        assert_eq!(endpoint.timeout, None);
        assert_eq!(endpoint.skip_cert_verification, None);
        assert!(endpoint.headers.is_empty());
        assert!(endpoint.body.is_none());
        assert_eq!(endpoint.basic_auth, None);
    }

    #[test]
    fn test_build_embedded_with_cli_overrides() {
        let toml_str = r#"
            default_interval = 30
            default_timeout = 10

            [[endpoints]]
            name = "Example"
            url = "https://example.com"
        "#;

        let conf = StatuiConfig::build(ConfigOptions {
            source: ConfigSource::Embedded(Cow::Borrowed(toml_str)),
            interval: Some(5),
            timeout: Some(2),
        })
        .expect("Embedded config should build");

        assert_eq!(conf.default_interval, 5);
        assert_eq!(conf.default_timeout, 2);
        assert_eq!(conf.endpoints.len(), 1);
        assert_eq!(conf.endpoints[0].name, "Example");
    }

    #[test]
    fn test_build_missing_explicit_file_errors() {
        let result = StatuiConfig::build(ConfigOptions {
            source: ConfigSource::File(PathBuf::from("definitely_does_not_exist_statui.toml")),
            ..Default::default()
        });

        assert!(result.is_err());
    }
}
