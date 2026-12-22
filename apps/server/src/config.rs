use std::{path::PathBuf, time::Duration};

use serde::Deserialize;
use stopdividingbyfour_registry::ModelCatalog;

#[derive(Clone)]
pub struct UpstreamConfig {
    pub base_url: String,
    pub api_key: String,
    pub anthropic_version: Option<String>,
}

pub struct Config {
    pub bind_addr: String,
    pub catalog_dir: PathBuf,
    pub sources: Option<PathBuf>,
    pub cache_dir: PathBuf,
    pub cache_bytes: u64,
    pub cache_idle: Duration,
    pub max_concurrent_requests: usize,
    pub max_concurrent_loads: usize,
    pub body_limit_bytes: usize,
    pub body_timeout: Duration,
    pub openai_upstream: Option<UpstreamConfig>,
    pub mistral_upstream: Option<UpstreamConfig>,
    pub grok_upstream: Option<UpstreamConfig>,
    pub anthropic_upstream: Option<UpstreamConfig>,
    pub gemini_upstream: Option<UpstreamConfig>,
    pub count_api_fallback: bool,
}

#[derive(Deserialize)]
struct EnvConfig {
    #[serde(default = "default_bind_addr")]
    bind_addr: String,
    #[serde(default = "default_catalog_dir")]
    tokenizer_catalog_dir: PathBuf,
    tokenizer_sources: Option<PathBuf>,
    #[serde(default = "default_cache_dir")]
    tokenizer_cache_dir: PathBuf,
    #[serde(default = "default_cache_bytes")]
    tokenizer_cache_bytes: u64,
    #[serde(default = "default_cache_idle_secs")]
    tokenizer_cache_idle_secs: u64,
    #[serde(default = "default_max_concurrent_requests")]
    max_concurrent_requests: usize,
    #[serde(default = "default_max_concurrent_loads")]
    max_concurrent_loads: usize,
    #[serde(default = "default_body_limit_bytes")]
    body_limit_bytes: usize,
    #[serde(default = "default_body_timeout_secs")]
    body_timeout_secs: u64,
    openai_api_key: Option<String>,
    #[serde(default = "default_openai_base_url")]
    openai_base_url: String,
    mistral_api_key: Option<String>,
    #[serde(default = "default_mistral_base_url")]
    mistral_base_url: String,
    grok_api_key: Option<String>,
    #[serde(default = "default_grok_base_url")]
    grok_base_url: String,
    anthropic_api_key: Option<String>,
    #[serde(default = "default_anthropic_base_url")]
    anthropic_base_url: String,
    #[serde(default = "default_anthropic_version")]
    anthropic_version: String,
    gemini_api_key: Option<String>,
    #[serde(default = "default_gemini_base_url")]
    gemini_base_url: String,
    #[serde(default)]
    count_api_fallback: bool,
}

fn default_bind_addr() -> String {
    "127.0.0.1:3000".into()
}

fn default_catalog_dir() -> PathBuf {
    ModelCatalog::bundled_dir().to_owned()
}

fn default_cache_dir() -> PathBuf {
    "target/tokenizers".into()
}

fn default_cache_bytes() -> u64 {
    128 * 1024 * 1024
}

fn default_cache_idle_secs() -> u64 {
    15 * 60
}

fn default_max_concurrent_requests() -> usize {
    32
}

fn default_max_concurrent_loads() -> usize {
    2
}

fn default_body_limit_bytes() -> usize {
    2 * 1024 * 1024
}

fn default_body_timeout_secs() -> u64 {
    30
}

fn default_openai_base_url() -> String {
    "https://api.openai.com".into()
}

fn default_mistral_base_url() -> String {
    "https://api.mistral.ai".into()
}

fn default_grok_base_url() -> String {
    "https://api.x.ai".into()
}

fn default_anthropic_base_url() -> String {
    "https://api.anthropic.com".into()
}

fn default_anthropic_version() -> String {
    "2023-06-01".into()
}

fn default_gemini_base_url() -> String {
    "https://generativelanguage.googleapis.com".into()
}

fn non_empty(value: Option<String>) -> Option<String> {
    value.filter(|s| !s.trim().is_empty())
}

impl Config {
    pub fn from_env() -> Result<Self, envy::Error> {
        let env: EnvConfig = envy::from_env()?;
        let openai_upstream = non_empty(env.openai_api_key).map(|api_key| UpstreamConfig {
            base_url: env.openai_base_url,
            api_key,
            anthropic_version: None,
        });
        let mistral_upstream = non_empty(env.mistral_api_key).map(|api_key| UpstreamConfig {
            base_url: env.mistral_base_url,
            api_key,
            anthropic_version: None,
        });
        let grok_upstream = non_empty(env.grok_api_key).map(|api_key| UpstreamConfig {
            base_url: env.grok_base_url,
            api_key,
            anthropic_version: None,
        });
        let anthropic_upstream = non_empty(env.anthropic_api_key).map(|api_key| UpstreamConfig {
            base_url: env.anthropic_base_url,
            api_key,
            anthropic_version: Some(env.anthropic_version),
        });
        let gemini_upstream = non_empty(env.gemini_api_key).map(|api_key| UpstreamConfig {
            base_url: env.gemini_base_url,
            api_key,
            anthropic_version: None,
        });
        Ok(Self {
            bind_addr: env.bind_addr,
            catalog_dir: env.tokenizer_catalog_dir,
            sources: env.tokenizer_sources,
            cache_dir: env.tokenizer_cache_dir,
            cache_bytes: env.tokenizer_cache_bytes,
            cache_idle: Duration::from_secs(env.tokenizer_cache_idle_secs),
            max_concurrent_requests: env.max_concurrent_requests,
            max_concurrent_loads: env.max_concurrent_loads,
            body_limit_bytes: env.body_limit_bytes,
            body_timeout: Duration::from_secs(env.body_timeout_secs),
            openai_upstream,
            mistral_upstream,
            grok_upstream,
            anthropic_upstream,
            gemini_upstream,
            count_api_fallback: env.count_api_fallback,
        })
    }
}
