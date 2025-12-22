//! Configuration module for APS TUI

use anyhow::{Context, Result};
use std::env;

pub const DEFAULT_CALLBACK_PORT: u16 = 8080;

#[derive(Debug, Clone)]
pub struct Config {
    pub client_id: String,
    pub client_secret: String,
    pub base_url: String,
    pub callback_url: String,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        let client_id = env::var("APS_CLIENT_ID")
            .context("APS_CLIENT_ID not set. Create a .env file with your credentials.")?;
        
        let client_secret = env::var("APS_CLIENT_SECRET")
            .context("APS_CLIENT_SECRET not set")?;
        
        let base_url = env::var("APS_BASE_URL")
            .unwrap_or_else(|_| "https://developer.api.autodesk.com".to_string());

        let callback_url = env::var("APS_CALLBACK_URL")
            .unwrap_or_else(|_| format!("http://localhost:{}/callback", DEFAULT_CALLBACK_PORT));

        Ok(Self {
            client_id,
            client_secret,
            base_url,
            callback_url,
        })
    }

    pub fn auth_url(&self) -> String {
        format!("{}/authentication/v2/token", self.base_url)
    }

    pub fn authorize_url(&self) -> String {
        format!("{}/authentication/v2/authorize", self.base_url)
    }

    pub fn oss_url(&self) -> String {
        format!("{}/oss/v2", self.base_url)
    }

    pub fn derivative_url(&self) -> String {
        format!("{}/modelderivative/v2", self.base_url)
    }

    pub fn project_url(&self) -> String {
        format!("{}/project/v1", self.base_url)
    }

    pub fn data_url(&self) -> String {
        format!("{}/data/v1", self.base_url)
    }
}

