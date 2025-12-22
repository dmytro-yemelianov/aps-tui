//! API client for APS services

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::RwLock;

use crate::config::{Config, DEFAULT_CALLBACK_PORT};

const POLICIES: [&str; 3] = ["transient", "temporary", "persistent"];
const REGIONS: [&str; 2] = ["US", "EMEA"];

#[derive(Debug, Clone, Deserialize)]
pub struct TokenResponse {
    pub access_token: String,
    pub expires_in: u64,
    pub refresh_token: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredToken {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_at: i64,
}

#[derive(Debug, Clone)]
pub struct BucketInfo {
    pub key: String,
    pub policy: String,
    pub region: String,
    pub created: String,
}

#[derive(Debug, Clone)]
pub struct ObjectInfo {
    pub key: String,
    pub size: u64,
    pub sha1: String,
}

#[derive(Debug, Clone)]
pub struct HubInfo {
    pub id: String,
    pub name: String,
    pub region: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ProjectInfo {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UserInfo {
    pub sub: String,
    pub name: Option<String>,
    pub email: Option<String>,
}

pub struct ApiClient {
    config: Config,
    http_client: reqwest::Client,
    cached_2leg_token: Arc<RwLock<Option<String>>>,
    cached_3leg_token: Arc<RwLock<Option<StoredToken>>>,
}

impl ApiClient {
    pub fn new(config: Config) -> Self {
        let stored = Self::load_stored_token_static();
        
        Self {
            config,
            http_client: reqwest::Client::new(),
            cached_2leg_token: Arc::new(RwLock::new(None)),
            cached_3leg_token: Arc::new(RwLock::new(stored)),
        }
    }

    fn token_path() -> Option<std::path::PathBuf> {
        let proj_dirs = directories::ProjectDirs::from("com", "autodesk", "aps-cli")?;
        Some(proj_dirs.config_dir().join("tokens.json"))
    }

    fn load_stored_token_static() -> Option<StoredToken> {
        let path = Self::token_path()?;
        let contents = std::fs::read_to_string(&path).ok()?;
        serde_json::from_str(&contents).ok()
    }

    pub fn has_stored_token(&self) -> bool {
        if let Some(path) = Self::token_path() {
            path.exists()
        } else {
            false
        }
    }

    pub fn logout(&self) {
        if let Some(path) = Self::token_path() {
            let _ = std::fs::remove_file(path);
        }
    }

    // 2-legged auth
    pub async fn test_2leg_auth(&self) -> Result<()> {
        self.get_2leg_token().await?;
        Ok(())
    }

    async fn get_2leg_token(&self) -> Result<String> {
        // Check cache
        {
            let cache = self.cached_2leg_token.read().await;
            if let Some(token) = &*cache {
                return Ok(token.clone());
            }
        }

        // Fetch new token
        let response = self.http_client
            .post(&self.config.auth_url())
            .basic_auth(&self.config.client_id, Some(&self.config.client_secret))
            .form(&[
                ("grant_type", "client_credentials"),
                ("scope", "data:read data:write data:create bucket:read bucket:create bucket:delete"),
            ])
            .send()
            .await
            .context("Failed to get 2-leg token")?;

        if !response.status().is_success() {
            let error = response.text().await.unwrap_or_default();
            anyhow::bail!("Auth failed: {}", error);
        }

        let token_response: TokenResponse = response.json().await?;
        
        let mut cache = self.cached_2leg_token.write().await;
        *cache = Some(token_response.access_token.clone());
        
        Ok(token_response.access_token)
    }

    // 3-legged auth
    pub async fn login_3leg(&self) -> Result<UserInfo> {
        let state = uuid::Uuid::new_v4().to_string();
        let scopes = "data:read data:write account:read user:read viewables:read";
        
        let auth_url = format!(
            "{}?response_type=code&client_id={}&redirect_uri={}&scope={}&state={}",
            self.config.authorize_url(),
            urlencoding::encode(&self.config.client_id),
            urlencoding::encode(&self.config.callback_url),
            urlencoding::encode(scopes),
            urlencoding::encode(&state)
        );

        // Start callback server
        let server = tiny_http::Server::http(format!("0.0.0.0:{}", DEFAULT_CALLBACK_PORT))
            .map_err(|e| anyhow::anyhow!("Failed to start server: {}", e))?;

        // Open browser
        let _ = webbrowser::open(&auth_url);

        // Wait for callback
        let request = server.recv()
            .map_err(|e| anyhow::anyhow!("Callback failed: {}", e))?;

        let url = request.url().to_string();
        
        // Send response to browser
        let response = tiny_http::Response::from_string(
            "<html><body><h1>Login successful!</h1><p>You can close this window.</p></body></html>"
        );
        let _ = request.respond(response);

        // Parse code
        let parsed = url::Url::parse(&format!("http://localhost{}", url))?;
        let params: std::collections::HashMap<_, _> = parsed.query_pairs().collect();
        
        let code = params.get("code")
            .ok_or_else(|| anyhow::anyhow!("No code in callback"))?;

        // Exchange for token
        let response = self.http_client
            .post(&self.config.auth_url())
            .basic_auth(&self.config.client_id, Some(&self.config.client_secret))
            .form(&[
                ("grant_type", "authorization_code"),
                ("code", code.as_ref()),
                ("redirect_uri", &self.config.callback_url),
            ])
            .send()
            .await?;

        if !response.status().is_success() {
            let error = response.text().await.unwrap_or_default();
            anyhow::bail!("Token exchange failed: {}", error);
        }

        let token_response: TokenResponse = response.json().await?;
        
        // Store token
        let stored = StoredToken {
            access_token: token_response.access_token.clone(),
            refresh_token: token_response.refresh_token,
            expires_at: chrono::Utc::now().timestamp() + token_response.expires_in as i64,
        };
        
        if let Some(path) = Self::token_path() {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(&path, serde_json::to_string_pretty(&stored)?);
        }

        {
            let mut cache = self.cached_3leg_token.write().await;
            *cache = Some(stored);
        }

        // Get user info
        self.get_user_info().await
    }

    async fn get_3leg_token(&self) -> Result<String> {
        // First check cache
        {
            let cache = self.cached_3leg_token.read().await;
            if let Some(token) = &*cache {
                if token.expires_at > chrono::Utc::now().timestamp() + 60 {
                    return Ok(token.access_token.clone());
                }
            }
        }
        
        // Try to refresh if we have a refresh token
        {
            let cache = self.cached_3leg_token.read().await;
            if let Some(token) = &*cache {
                if let Some(ref refresh_token) = token.refresh_token {
                    let refresh = refresh_token.clone();
                    drop(cache);
                    return self.refresh_3leg_token(&refresh).await;
                }
            }
        }
        
        anyhow::bail!("Not logged in")
    }

    async fn refresh_3leg_token(&self, refresh_token: &str) -> Result<String> {
        let response = self.http_client
            .post(&self.config.auth_url())
            .basic_auth(&self.config.client_id, Some(&self.config.client_secret))
            .form(&[
                ("grant_type", "refresh_token"),
                ("refresh_token", refresh_token),
            ])
            .send()
            .await?;

        if !response.status().is_success() {
            anyhow::bail!("Token refresh failed");
        }

        let token_response: TokenResponse = response.json().await?;
        
        let stored = StoredToken {
            access_token: token_response.access_token.clone(),
            refresh_token: token_response.refresh_token.or_else(|| Some(refresh_token.to_string())),
            expires_at: chrono::Utc::now().timestamp() + token_response.expires_in as i64,
        };
        
        // Save to disk
        if let Some(path) = Self::token_path() {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(&path, serde_json::to_string_pretty(&stored)?);
        }

        // Update cache
        {
            let mut cache = self.cached_3leg_token.write().await;
            *cache = Some(stored.clone());
        }

        Ok(stored.access_token)
    }

    pub async fn get_user_info(&self) -> Result<UserInfo> {
        let token = self.get_3leg_token().await?;
        
        let response = self.http_client
            .get("https://api.userprofile.autodesk.com/userinfo")
            .bearer_auth(&token)
            .send()
            .await?;

        if !response.status().is_success() {
            anyhow::bail!("Failed to get user info");
        }

        let user: UserInfo = response.json().await?;
        Ok(user)
    }

    // Buckets
    pub async fn list_buckets(&self) -> Result<Vec<BucketInfo>> {
        let token = self.get_2leg_token().await?;
        let mut all_buckets = Vec::new();

        for region in REGIONS {
            let response = self.http_client
                .get(&format!("{}/buckets", self.config.oss_url()))
                .bearer_auth(&token)
                .header("x-ads-region", region)
                .send()
                .await?;

            if response.status().is_success() {
                #[derive(Deserialize)]
                struct BucketsResponse {
                    items: Vec<BucketItem>,
                }
                #[derive(Deserialize)]
                #[serde(rename_all = "camelCase")]
                struct BucketItem {
                    bucket_key: String,
                    policy_key: String,
                    created_date: u64,
                }

                let data: BucketsResponse = response.json().await?;
                for item in data.items {
                    all_buckets.push(BucketInfo {
                        key: item.bucket_key,
                        policy: item.policy_key,
                        region: region.to_string(),
                        created: format_timestamp(item.created_date),
                    });
                }
            }
        }

        Ok(all_buckets)
    }

    pub async fn create_bucket(&self, key: &str, policy_idx: usize, region_idx: usize) -> Result<()> {
        let token = self.get_2leg_token().await?;
        let policy = POLICIES.get(policy_idx).unwrap_or(&"transient");
        let region = REGIONS.get(region_idx).unwrap_or(&"US");

        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct CreateBucket {
            bucket_key: String,
            policy_key: String,
        }

        let response = self.http_client
            .post(&format!("{}/buckets", self.config.oss_url()))
            .bearer_auth(&token)
            .header("x-ads-region", *region)
            .json(&CreateBucket {
                bucket_key: key.to_string(),
                policy_key: policy.to_string(),
            })
            .send()
            .await?;

        if !response.status().is_success() {
            let error = response.text().await.unwrap_or_default();
            anyhow::bail!("Failed to create bucket: {}", error);
        }

        Ok(())
    }

    pub async fn delete_bucket(&self, key: &str) -> Result<()> {
        let token = self.get_2leg_token().await?;

        let response = self.http_client
            .delete(&format!("{}/buckets/{}", self.config.oss_url(), key))
            .bearer_auth(&token)
            .send()
            .await?;

        if !response.status().is_success() {
            let error = response.text().await.unwrap_or_default();
            anyhow::bail!("Failed to delete bucket: {}", error);
        }

        Ok(())
    }

    // Objects
    pub async fn list_objects(&self, bucket: &str) -> Result<Vec<ObjectInfo>> {
        let token = self.get_2leg_token().await?;

        let response = self.http_client
            .get(&format!("{}/buckets/{}/objects", self.config.oss_url(), bucket))
            .bearer_auth(&token)
            .send()
            .await?;

        if !response.status().is_success() {
            let error = response.text().await.unwrap_or_default();
            anyhow::bail!("Failed to list objects: {}", error);
        }

        #[derive(Deserialize)]
        struct ObjectsResponse {
            items: Vec<ObjectItem>,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct ObjectItem {
            object_key: String,
            size: u64,
            sha1: String,
        }

        let data: ObjectsResponse = response.json().await?;
        Ok(data.items.into_iter().map(|item| ObjectInfo {
            key: item.object_key,
            size: item.size,
            sha1: item.sha1,
        }).collect())
    }

    pub async fn delete_object(&self, bucket: &str, object: &str) -> Result<()> {
        let token = self.get_2leg_token().await?;

        let response = self.http_client
            .delete(&format!("{}/buckets/{}/objects/{}", self.config.oss_url(), bucket, object))
            .bearer_auth(&token)
            .send()
            .await?;

        if !response.status().is_success() {
            let error = response.text().await.unwrap_or_default();
            anyhow::bail!("Failed to delete object: {}", error);
        }

        Ok(())
    }

    // Hubs
    pub async fn list_hubs(&self) -> Result<Vec<HubInfo>> {
        let token = self.get_3leg_token().await?;

        let response = self.http_client
            .get(&format!("{}/hubs", self.config.project_url()))
            .bearer_auth(&token)
            .send()
            .await?;

        if !response.status().is_success() {
            let error = response.text().await.unwrap_or_default();
            anyhow::bail!("Failed to list hubs: {}", error);
        }

        #[derive(Deserialize)]
        struct HubsResponse {
            data: Vec<HubData>,
        }
        #[derive(Deserialize)]
        struct HubData {
            id: String,
            attributes: HubAttrs,
        }
        #[derive(Deserialize)]
        struct HubAttrs {
            name: String,
            region: Option<String>,
        }

        let data: HubsResponse = response.json().await?;
        Ok(data.data.into_iter().map(|h| HubInfo {
            id: h.id,
            name: h.attributes.name,
            region: h.attributes.region,
        }).collect())
    }

    pub async fn list_projects(&self, hub_id: &str) -> Result<Vec<ProjectInfo>> {
        let token = self.get_3leg_token().await?;

        let response = self.http_client
            .get(&format!("{}/hubs/{}/projects", self.config.project_url(), hub_id))
            .bearer_auth(&token)
            .send()
            .await?;

        if !response.status().is_success() {
            let error = response.text().await.unwrap_or_default();
            anyhow::bail!("Failed to list projects: {}", error);
        }

        #[derive(Deserialize)]
        struct ProjectsResponse {
            data: Vec<ProjectData>,
        }
        #[derive(Deserialize)]
        struct ProjectData {
            id: String,
            attributes: ProjectAttrs,
        }
        #[derive(Deserialize)]
        struct ProjectAttrs {
            name: String,
        }

        let data: ProjectsResponse = response.json().await?;
        Ok(data.data.into_iter().map(|p| ProjectInfo {
            id: p.id,
            name: p.attributes.name,
        }).collect())
    }
}

fn format_timestamp(ms: u64) -> String {
    use std::time::{Duration, UNIX_EPOCH};
    let duration = Duration::from_millis(ms);
    let datetime = UNIX_EPOCH + duration;
    
    if let Ok(elapsed) = datetime.elapsed() {
        let secs = elapsed.as_secs();
        if secs < 3600 {
            format!("{} min ago", secs / 60)
        } else if secs < 86400 {
            format!("{} hours ago", secs / 3600)
        } else {
            format!("{} days ago", secs / 86400)
        }
    } else {
        "unknown".to_string()
    }
}

