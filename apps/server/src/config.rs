use std::{path::PathBuf, time::Duration};

use serde::Deserialize;
use stopdividingbyfour_registry::ModelCatalog;

#[derive(Clone)]
pub struct UpstreamConfig {
    pub base_url: String,
    pub api_key: String,
    pub anthropic_version: Option<String>,
}

#[derive(Clone, Default)]
pub struct Upstreams {
    pub openai: Option<UpstreamConfig>,
    pub mistral: Option<UpstreamConfig>,
    pub grok: Option<UpstreamConfig>,
    pub anthropic: Option<UpstreamConfig>,
    pub gemini: Option<UpstreamConfig>,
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
    pub upstreams: Upstreams,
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
    crate::upstream::DEFAULT_ANTHROPIC_VERSION.into()
}

fn default_gemini_base_url() -> String {
    "https://generativelanguage.googleapis.com".into()
}

fn upstream(api_key: Option<String>, base_url: String) -> Option<UpstreamConfig> {
    Some(UpstreamConfig {
        base_url,
        api_key: api_key.filter(|key| !key.trim().is_empty())?,
        anthropic_version: None,
    })
}

impl Config {
    pub fn from_env() -> Result<Self, envy::Error> {
        let env: EnvConfig = envy::from_env()?;
        let mut anthropic = upstream(env.anthropic_api_key, env.anthropic_base_url);
        if let Some(config) = &mut anthropic {
            config.anthropic_version = Some(env.anthropic_version);
        }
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
            upstreams: Upstreams {
                openai: upstream(env.openai_api_key, env.openai_base_url),
                mistral: upstream(env.mistral_api_key, env.mistral_base_url),
                grok: upstream(env.grok_api_key, env.grok_base_url),
                anthropic,
                gemini: upstream(env.gemini_api_key, env.gemini_base_url),
            },
            count_api_fallback: env.count_api_fallback,
        })
    }
}
