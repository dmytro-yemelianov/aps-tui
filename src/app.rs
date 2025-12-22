//! Application state and logic

use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::api::{ApiClient, BucketInfo, ObjectInfo, HubInfo, ProjectInfo};
use crate::config::Config;

/// Active tab in the UI
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Auth,
    Buckets,
    Objects,
    Hubs,
    Translation,
    Help,
}

impl Tab {
    pub fn all() -> &'static [Tab] {
        &[Tab::Auth, Tab::Buckets, Tab::Objects, Tab::Hubs, Tab::Translation, Tab::Help]
    }

    pub fn name(&self) -> &'static str {
        match self {
            Tab::Auth => "Auth",
            Tab::Buckets => "Buckets",
            Tab::Objects => "Objects",
            Tab::Hubs => "Hubs",
            Tab::Translation => "Translate",
            Tab::Help => "Help",
        }
    }
}

/// Input mode for the app
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputMode {
    Normal,
    Input,
    Confirm,
}

/// Current popup state
#[derive(Debug, Clone)]
pub enum Popup {
    None,
    CreateBucket { key: String, policy: usize, region: usize },
    UploadFile { bucket: String, path: String },
    Confirm { message: String, action: ConfirmAction },
    Message { title: String, message: String },
    Loading { message: String },
}

#[derive(Debug, Clone)]
pub enum ConfirmAction {
    DeleteBucket(String),
    DeleteObject(String, String),
    Logout,
}

/// Main application state
pub struct App {
    pub running: bool,
    pub config: Config,
    pub api: ApiClient,
    
    // UI state
    pub current_tab: Tab,
    pub input_mode: InputMode,
    pub popup: Popup,
    pub status_message: String,
    
    // Auth state
    pub is_2leg_authenticated: bool,
    pub is_3leg_authenticated: bool,
    pub user_name: Option<String>,
    
    // Buckets state
    pub buckets: Vec<BucketInfo>,
    pub bucket_selected: usize,
    pub bucket_loading: bool,
    
    // Objects state
    pub current_bucket: Option<String>,
    pub objects: Vec<ObjectInfo>,
    pub object_selected: usize,
    pub object_loading: bool,
    
    // Hubs state
    pub hubs: Vec<HubInfo>,
    pub hub_selected: usize,
    pub hub_loading: bool,
    pub projects: Vec<ProjectInfo>,
    pub project_selected: usize,
    
    // Input buffer
    pub input: String,
    pub input_cursor: usize,
}

impl App {
    pub fn new() -> Result<Self> {
        let config = Config::from_env()?;
        let api = ApiClient::new(config.clone());

        // Check initial auth state
        let stored_token = api.has_stored_token();

        Ok(Self {
            running: true,
            config,
            api,
            
            current_tab: Tab::Auth,
            input_mode: InputMode::Normal,
            popup: Popup::None,
            status_message: "Press ? for help".to_string(),
            
            is_2leg_authenticated: false,
            is_3leg_authenticated: stored_token,
            user_name: None,
            
            buckets: Vec::new(),
            bucket_selected: 0,
            bucket_loading: false,
            
            current_bucket: None,
            objects: Vec::new(),
            object_selected: 0,
            object_loading: false,
            
            hubs: Vec::new(),
            hub_selected: 0,
            hub_loading: false,
            projects: Vec::new(),
            project_selected: 0,
            
            input: String::new(),
            input_cursor: 0,
        })
    }

    pub fn tick(&mut self) {
        // Periodic updates can go here
    }

    /// Handle key events, returns true if app should quit
    pub async fn handle_key(&mut self, key: KeyEvent) -> Result<bool> {
        // Global shortcuts
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            match key.code {
                KeyCode::Char('c') | KeyCode::Char('q') => return Ok(true),
                _ => {}
            }
        }

        // Handle popup first
        if !matches!(self.popup, Popup::None) {
            return self.handle_popup_key(key).await;
        }

        // Handle input mode
        if self.input_mode == InputMode::Input {
            return self.handle_input_key(key);
        }

        // Normal mode - handle based on current tab
        match key.code {
            KeyCode::Char('q') => return Ok(true),
            KeyCode::Char('?') => self.current_tab = Tab::Help,
            
            // Tab navigation
            KeyCode::Tab => self.next_tab(),
            KeyCode::BackTab => self.prev_tab(),
            KeyCode::Char('1') => self.current_tab = Tab::Auth,
            KeyCode::Char('2') => self.current_tab = Tab::Buckets,
            KeyCode::Char('3') => self.current_tab = Tab::Objects,
            KeyCode::Char('4') => self.current_tab = Tab::Hubs,
            KeyCode::Char('5') => self.current_tab = Tab::Translation,
            KeyCode::Char('6') => self.current_tab = Tab::Help,
            
            // Refresh
            KeyCode::Char('r') => self.refresh_current_tab().await?,
            
            // Tab-specific actions
            _ => self.handle_tab_key(key).await?,
        }

        Ok(false)
    }

    fn next_tab(&mut self) {
        let tabs = Tab::all();
        let idx = tabs.iter().position(|t| *t == self.current_tab).unwrap_or(0);
        self.current_tab = tabs[(idx + 1) % tabs.len()];
    }

    fn prev_tab(&mut self) {
        let tabs = Tab::all();
        let idx = tabs.iter().position(|t| *t == self.current_tab).unwrap_or(0);
        self.current_tab = tabs[(idx + tabs.len() - 1) % tabs.len()];
    }

    async fn refresh_current_tab(&mut self) -> Result<()> {
        match self.current_tab {
            Tab::Auth => self.check_auth().await?,
            Tab::Buckets => self.load_buckets().await?,
            Tab::Objects => {
                if let Some(bucket) = &self.current_bucket.clone() {
                    self.load_objects(bucket).await?;
                }
            }
            Tab::Hubs => self.load_hubs().await?,
            _ => {}
        }
        Ok(())
    }

    async fn handle_tab_key(&mut self, key: KeyEvent) -> Result<()> {
        match self.current_tab {
            Tab::Auth => self.handle_auth_key(key).await?,
            Tab::Buckets => self.handle_buckets_key(key).await?,
            Tab::Objects => self.handle_objects_key(key).await?,
            Tab::Hubs => self.handle_hubs_key(key).await?,
            _ => {}
        }
        Ok(())
    }

    async fn handle_popup_key(&mut self, key: KeyEvent) -> Result<bool> {
        match &self.popup {
            Popup::Message { .. } | Popup::Loading { .. } => {
                if matches!(key.code, KeyCode::Enter | KeyCode::Esc) {
                    self.popup = Popup::None;
                }
            }
            Popup::Confirm { action, .. } => {
                match key.code {
                    KeyCode::Char('y') | KeyCode::Enter => {
                        let action = action.clone();
                        self.popup = Popup::None;
                        self.execute_confirm_action(action).await?;
                    }
                    KeyCode::Char('n') | KeyCode::Esc => {
                        self.popup = Popup::None;
                    }
                    _ => {}
                }
            }
            Popup::CreateBucket { key: bucket_key_input, policy, region } => {
                match key.code {
                    KeyCode::Esc => self.popup = Popup::None,
                    KeyCode::Enter if !bucket_key_input.is_empty() => {
                        let bucket_key = bucket_key_input.clone();
                        let policy_idx = *policy;
                        let region_idx = *region;
                        self.popup = Popup::Loading { message: "Creating bucket...".to_string() };
                        if let Err(e) = self.api.create_bucket(&bucket_key, policy_idx, region_idx).await {
                            self.popup = Popup::Message { 
                                title: "Error".to_string(), 
                                message: e.to_string() 
                            };
                        } else {
                            self.popup = Popup::Message { 
                                title: "Success".to_string(), 
                                message: format!("Bucket '{}' created!", bucket_key)
                            };
                            self.load_buckets().await?;
                        }
                    }
                    KeyCode::Char(c) => {
                        if let Popup::CreateBucket { key: ref mut bkey, .. } = self.popup {
                            bkey.push(c);
                        }
                    }
                    KeyCode::Backspace => {
                        if let Popup::CreateBucket { key: ref mut bkey, .. } = self.popup {
                            bkey.pop();
                        }
                    }
                    KeyCode::Up | KeyCode::Down => {
                        // Toggle policy/region would go here
                    }
                    _ => {}
                }
            }
            _ => {
                if matches!(key.code, KeyCode::Esc) {
                    self.popup = Popup::None;
                }
            }
        }
        Ok(false)
    }

    fn handle_input_key(&mut self, key: KeyEvent) -> Result<bool> {
        match key.code {
            KeyCode::Esc => {
                self.input_mode = InputMode::Normal;
                self.input.clear();
            }
            KeyCode::Enter => {
                self.input_mode = InputMode::Normal;
                // Process input based on context
            }
            KeyCode::Char(c) => {
                self.input.insert(self.input_cursor, c);
                self.input_cursor += 1;
            }
            KeyCode::Backspace => {
                if self.input_cursor > 0 {
                    self.input_cursor -= 1;
                    self.input.remove(self.input_cursor);
                }
            }
            KeyCode::Left => {
                if self.input_cursor > 0 {
                    self.input_cursor -= 1;
                }
            }
            KeyCode::Right => {
                if self.input_cursor < self.input.len() {
                    self.input_cursor += 1;
                }
            }
            _ => {}
        }
        Ok(false)
    }

    async fn execute_confirm_action(&mut self, action: ConfirmAction) -> Result<()> {
        match action {
            ConfirmAction::DeleteBucket(key) => {
                self.popup = Popup::Loading { message: "Deleting bucket...".to_string() };
                if let Err(e) = self.api.delete_bucket(&key).await {
                    self.popup = Popup::Message { 
                        title: "Error".to_string(), 
                        message: e.to_string() 
                    };
                } else {
                    self.popup = Popup::Message { 
                        title: "Success".to_string(), 
                        message: format!("Bucket '{}' deleted!", key)
                    };
                    self.load_buckets().await?;
                }
            }
            ConfirmAction::DeleteObject(bucket, object) => {
                self.popup = Popup::Loading { message: "Deleting object...".to_string() };
                if let Err(e) = self.api.delete_object(&bucket, &object).await {
                    self.popup = Popup::Message { 
                        title: "Error".to_string(), 
                        message: e.to_string() 
                    };
                } else {
                    self.popup = Popup::Message { 
                        title: "Success".to_string(), 
                        message: format!("Object '{}' deleted!", object)
                    };
                    self.load_objects(&bucket).await?;
                }
            }
            ConfirmAction::Logout => {
                self.api.logout();
                self.is_3leg_authenticated = false;
                self.user_name = None;
                self.status_message = "Logged out".to_string();
            }
        }
        Ok(())
    }

    // Auth tab handlers
    async fn handle_auth_key(&mut self, key: KeyEvent) -> Result<()> {
        match key.code {
            KeyCode::Char('t') => self.test_2leg_auth().await?,
            KeyCode::Char('l') => self.login_3leg().await?,
            KeyCode::Char('o') if self.is_3leg_authenticated => {
                self.popup = Popup::Confirm {
                    message: "Are you sure you want to logout?".to_string(),
                    action: ConfirmAction::Logout,
                };
            }
            _ => {}
        }
        Ok(())
    }

    async fn check_auth(&mut self) -> Result<()> {
        self.status_message = "Checking authentication...".to_string();
        
        // Test 2-legged
        self.is_2leg_authenticated = self.api.test_2leg_auth().await.is_ok();
        
        // Check 3-legged
        if self.api.has_stored_token() {
            self.is_3leg_authenticated = true;
            if let Ok(user) = self.api.get_user_info().await {
                self.user_name = user.name;
            }
        }
        
        self.status_message = "Authentication checked".to_string();
        Ok(())
    }

    async fn test_2leg_auth(&mut self) -> Result<()> {
        self.status_message = "Testing 2-legged auth...".to_string();
        match self.api.test_2leg_auth().await {
            Ok(_) => {
                self.is_2leg_authenticated = true;
                self.status_message = "✓ 2-legged auth successful".to_string();
            }
            Err(e) => {
                self.is_2leg_authenticated = false;
                self.status_message = format!("✗ 2-legged auth failed: {}", e);
            }
        }
        Ok(())
    }

    async fn login_3leg(&mut self) -> Result<()> {
        self.popup = Popup::Message {
            title: "Login".to_string(),
            message: "Opening browser for authentication...\nComplete login in browser then press Enter.".to_string(),
        };
        
        // This is simplified - in real implementation you'd handle the OAuth flow
        match self.api.login_3leg().await {
            Ok(user) => {
                self.is_3leg_authenticated = true;
                self.user_name = user.name;
                self.popup = Popup::Message {
                    title: "Success".to_string(),
                    message: format!("Logged in as: {}", self.user_name.as_deref().unwrap_or("Unknown")),
                };
            }
            Err(e) => {
                self.popup = Popup::Message {
                    title: "Login Failed".to_string(),
                    message: e.to_string(),
                };
            }
        }
        Ok(())
    }

    // Buckets tab handlers
    async fn handle_buckets_key(&mut self, key: KeyEvent) -> Result<()> {
        match key.code {
            KeyCode::Up | KeyCode::Char('k') => {
                if self.bucket_selected > 0 {
                    self.bucket_selected -= 1;
                }
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if self.bucket_selected < self.buckets.len().saturating_sub(1) {
                    self.bucket_selected += 1;
                }
            }
            KeyCode::Enter => {
                if let Some(bucket) = self.buckets.get(self.bucket_selected) {
                    self.current_bucket = Some(bucket.key.clone());
                    self.current_tab = Tab::Objects;
                    self.load_objects(&bucket.key.clone()).await?;
                }
            }
            KeyCode::Char('c') => {
                let timestamp = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_secs();
                self.popup = Popup::CreateBucket {
                    key: format!("aps-{}", timestamp),
                    policy: 0,
                    region: 0,
                };
            }
            KeyCode::Char('d') | KeyCode::Delete => {
                if let Some(bucket) = self.buckets.get(self.bucket_selected) {
                    self.popup = Popup::Confirm {
                        message: format!("Delete bucket '{}'?", bucket.key),
                        action: ConfirmAction::DeleteBucket(bucket.key.clone()),
                    };
                }
            }
            _ => {}
        }
        Ok(())
    }

    async fn load_buckets(&mut self) -> Result<()> {
        self.bucket_loading = true;
        self.status_message = "Loading buckets...".to_string();
        
        match self.api.list_buckets().await {
            Ok(buckets) => {
                self.buckets = buckets;
                self.bucket_selected = 0;
                self.status_message = format!("Loaded {} buckets", self.buckets.len());
            }
            Err(e) => {
                self.status_message = format!("Failed to load buckets: {}", e);
            }
        }
        
        self.bucket_loading = false;
        Ok(())
    }

    // Objects tab handlers
    async fn handle_objects_key(&mut self, key: KeyEvent) -> Result<()> {
        match key.code {
            KeyCode::Up | KeyCode::Char('k') => {
                if self.object_selected > 0 {
                    self.object_selected -= 1;
                }
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if self.object_selected < self.objects.len().saturating_sub(1) {
                    self.object_selected += 1;
                }
            }
            KeyCode::Char('d') | KeyCode::Delete => {
                if let (Some(bucket), Some(object)) = (&self.current_bucket, self.objects.get(self.object_selected)) {
                    self.popup = Popup::Confirm {
                        message: format!("Delete object '{}'?", object.key),
                        action: ConfirmAction::DeleteObject(bucket.clone(), object.key.clone()),
                    };
                }
            }
            KeyCode::Esc => {
                self.current_bucket = None;
                self.objects.clear();
                self.current_tab = Tab::Buckets;
            }
            _ => {}
        }
        Ok(())
    }

    async fn load_objects(&mut self, bucket: &str) -> Result<()> {
        self.object_loading = true;
        self.status_message = format!("Loading objects from '{}'...", bucket);
        
        match self.api.list_objects(bucket).await {
            Ok(objects) => {
                self.objects = objects;
                self.object_selected = 0;
                self.status_message = format!("Loaded {} objects", self.objects.len());
            }
            Err(e) => {
                self.status_message = format!("Failed to load objects: {}", e);
            }
        }
        
        self.object_loading = false;
        Ok(())
    }

    // Hubs tab handlers
    async fn handle_hubs_key(&mut self, key: KeyEvent) -> Result<()> {
        match key.code {
            KeyCode::Up | KeyCode::Char('k') => {
                if self.hub_selected > 0 {
                    self.hub_selected -= 1;
                }
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if self.hub_selected < self.hubs.len().saturating_sub(1) {
                    self.hub_selected += 1;
                }
            }
            KeyCode::Enter => {
                if let Some(hub) = self.hubs.get(self.hub_selected) {
                    self.load_projects(&hub.id.clone()).await?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    async fn load_hubs(&mut self) -> Result<()> {
        if !self.is_3leg_authenticated {
            self.status_message = "Login required to access hubs".to_string();
            return Ok(());
        }
        
        self.hub_loading = true;
        self.status_message = "Loading hubs...".to_string();
        
        match self.api.list_hubs().await {
            Ok(hubs) => {
                self.hubs = hubs;
                self.hub_selected = 0;
                self.status_message = format!("Loaded {} hubs", self.hubs.len());
            }
            Err(e) => {
                self.status_message = format!("Failed to load hubs: {}", e);
            }
        }
        
        self.hub_loading = false;
        Ok(())
    }

    async fn load_projects(&mut self, hub_id: &str) -> Result<()> {
        self.status_message = format!("Loading projects for hub...");
        
        match self.api.list_projects(hub_id).await {
            Ok(projects) => {
                self.projects = projects;
                self.project_selected = 0;
                self.status_message = format!("Loaded {} projects", self.projects.len());
            }
            Err(e) => {
                self.status_message = format!("Failed to load projects: {}", e);
            }
        }
        
        Ok(())
    }
}

