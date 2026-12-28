//! Microsoft account sign-in (OAuth device code flow) → Xbox Live → XSTS →
//! Minecraft services, plus ownership check and token refresh.
//!
//! * The launcher never sees a password: the user signs in on Microsoft's own
//!   page and types a short code.
//! * Only the Microsoft refresh token is stored. The Tauri app keeps it in the
//!   OS credential store (Windows Credential Manager); see `TokenStore`.
//! * No path here skips Microsoft authentication or the ownership check.

use crate::error::IoContext;
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::PathBuf;

const MS_DEVICE_CODE: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode";
const MS_TOKEN: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/token";
const XBL_AUTH: &str = "https://user.auth.xboxlive.com/user/authenticate";
const XSTS_AUTH: &str = "https://xsts.auth.xboxlive.com/xsts/authorize";
const MC_LOGIN: &str = "https://api.minecraftservices.com/authentication/login_with_xbox";
const MC_PROFILE: &str = "https://api.minecraftservices.com/minecraft/profile";
const MC_ENTITLEMENTS: &str = "https://api.minecraftservices.com/entitlements/mcstore";
const SCOPE: &str = "XboxLive.signin offline_access";

/// What the game needs to start.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub username: String,
    /// Minecraft profile UUID without dashes.
    pub uuid: String,
    #[serde(skip_serializing, default)]
    pub access_token: String,
    #[serde(default)]
    pub xuid: Option<String>,
    #[serde(default)]
    pub client_id: Option<String>,
    /// Unix seconds when `access_token` stops working.
    #[serde(default)]
    pub expires_at: u64,
    #[serde(default)]
    pub skin_url: Option<String>,
    #[serde(default)]
    pub cape_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceCode {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    pub interval: u64,
    pub message: String,
}

#[derive(Debug, Deserialize)]
struct MsToken {
    access_token: String,
    refresh_token: Option<String>,
}

#[derive(Debug, Deserialize)]
struct MsError {
    error: String,
    #[serde(default)]
    error_description: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct XboxResponse {
    token: String,
    display_claims: DisplayClaims,
}
#[derive(Debug, Deserialize)]
struct DisplayClaims {
    xui: Vec<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
struct McLogin {
    access_token: String,
    expires_in: u64,
}

#[derive(Debug, Deserialize)]
struct McProfile {
    id: String,
    name: String,
    #[serde(default)]
    skins: Vec<McTexture>,
    #[serde(default)]
    capes: Vec<McTexture>,
}
#[derive(Debug, Deserialize)]
struct McTexture {
    url: String,
    #[serde(default)]
    state: String,
}

pub struct MicrosoftAuth {
    client: reqwest::Client,
    client_id: String,
}

/// Turn Xbox XSTS error codes into something a player understands.
pub fn xsts_error_message(xerr: u64) -> &'static str {
    match xerr {
        2148916233 => "This Microsoft account has no Xbox profile. Sign in once at minecraft.net to create one.",
        2148916235 => "Xbox Live is not available in your country/region.",
        2148916236 | 2148916237 => "This account needs adult verification on xbox.com.",
        2148916238 => "This is a child account. An adult must add it to a Microsoft Family first.",
        _ => "Xbox Live refused the sign-in.",
    }
}

impl MicrosoftAuth {
    pub fn new(client: reqwest::Client, client_id: impl Into<String>) -> Result<Self> {
        let client_id = client_id.into();
        if client_id.trim().is_empty() {
            return Err(Error::Auth(
                "No Microsoft client id configured. Register an Azure app and set it in Settings (see docs/AUTH.md).".into(),
            ));
        }
        Ok(Self { client, client_id })
    }

    /// Step 1: get a code to show the user ("go to microsoft.com/link and enter ABCD-EFGH").
    pub async fn start_device_code(&self) -> Result<DeviceCode> {
        let resp = self
            .client
            .post(MS_DEVICE_CODE)
            .form(&[("client_id", self.client_id.as_str()), ("scope", SCOPE)])
            .send()
            .await?;
        if !resp.status().is_success() {
            return Err(Error::Auth(format!("device code request failed ({})", resp.status())));
        }
        Ok(resp.json().await?)
    }

    /// Step 2: wait until the user finishes on Microsoft's page.
    /// Returns (account, refresh_token).
    pub async fn finish_device_code(&self, code: &DeviceCode) -> Result<(Account, String)> {
        let mut interval = code.interval.max(1);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(code.expires_in);
        loop {
            if std::time::Instant::now() > deadline {
                return Err(Error::Auth("the sign-in code expired, try again".into()));
            }
            tokio::time::sleep(std::time::Duration::from_secs(interval)).await;
            let resp = self
                .client
                .post(MS_TOKEN)
                .form(&[
                    ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                    ("client_id", self.client_id.as_str()),
                    ("device_code", code.device_code.as_str()),
                ])
                .send()
                .await?;
            if resp.status().is_success() {
                let t: MsToken = resp.json().await?;
                let refresh = t.refresh_token.clone().unwrap_or_default();
                let acc = self.minecraft_from_ms(&t.access_token).await?;
                return Ok((acc, refresh));
            }
            let e: MsError = resp.json().await.unwrap_or(MsError {
                error: "unknown".into(),
                error_description: String::new(),
            });
            match e.error.as_str() {
                "authorization_pending" => continue,
                "slow_down" => interval += 5,
                "authorization_declined" => return Err(Error::Auth("sign-in was cancelled".into())),
                "expired_token" => return Err(Error::Auth("the sign-in code expired, try again".into())),
                _ => return Err(Error::Auth(format!("{}: {}", e.error, e.error_description))),
            }
        }
    }

    /// Use a stored refresh token. Returns the account and the *new* refresh
    /// token (Microsoft rotates them), which must replace the old one.
    pub async fn refresh(&self, refresh_token: &str) -> Result<(Account, String)> {
        let resp = self
            .client
            .post(MS_TOKEN)
            .form(&[
                ("grant_type", "refresh_token"),
                ("client_id", self.client_id.as_str()),
                ("refresh_token", refresh_token),
                ("scope", SCOPE),
            ])
            .send()
            .await?;
        if !resp.status().is_success() {
            return Err(Error::Auth("saved sign-in expired, please sign in again".into()));
        }
        let t: MsToken = resp.json().await?;
        let acc = self.minecraft_from_ms(&t.access_token).await?;
        Ok((acc, t.refresh_token.unwrap_or_else(|| refresh_token.to_string())))
    }

    async fn minecraft_from_ms(&self, ms_access: &str) -> Result<Account> {
        // Xbox Live user token.
        let xbl: XboxResponse = self
            .post_json(
                XBL_AUTH,
                json!({
                    "Properties": {"AuthMethod": "RPS", "SiteName": "user.auth.xboxlive.com", "RpsTicket": format!("d={ms_access}")},
                    "RelyingParty": "http://auth.xboxlive.com",
                    "TokenType": "JWT"
                }),
            )
            .await?;
        let uhs = xbl
            .display_claims
            .xui
            .first()
            .and_then(|x| x.get("uhs"))
            .and_then(|v| v.as_str())
            .ok_or_else(|| Error::Auth("Xbox response had no user hash".into()))?
            .to_string();

        // XSTS token for Minecraft services.
        let resp = self
            .client
            .post(XSTS_AUTH)
            .json(&json!({
                "Properties": {"SandboxId": "RETAIL", "UserTokens": [xbl.token]},
                "RelyingParty": "rp://api.minecraftservices.com/",
                "TokenType": "JWT"
            }))
            .send()
            .await?;
        if resp.status().as_u16() == 401 {
            let v: serde_json::Value = resp.json().await.unwrap_or_default();
            let code = v.get("XErr").and_then(|x| x.as_u64()).unwrap_or(0);
            return Err(Error::Auth(xsts_error_message(code).into()));
        }
        if !resp.status().is_success() {
            return Err(Error::Auth(format!("XSTS failed ({})", resp.status())));
        }
        let xsts: XboxResponse = resp.json().await?;
        let xuid = xsts
            .display_claims
            .xui
            .first()
            .and_then(|x| x.get("xid"))
            .and_then(|v| v.as_str())
            .map(String::from);

        // Minecraft access token.
        let mc: McLogin = self
            .post_json(MC_LOGIN, json!({"identityToken": format!("XBL3.0 x={uhs};{}", xsts.token)}))
            .await
            .map_err(|_| {
                Error::Auth(
                    "Minecraft services refused the login. New Azure apps must be approved by Mojang before they can sign in (docs/AUTH.md).".into(),
                )
            })?;

        // Ownership: the profile endpoint returns 404 when the account doesn't own Java Edition.
        let _ = self
            .client
            .get(MC_ENTITLEMENTS)
            .bearer_auth(&mc.access_token)
            .send()
            .await;
        let resp = self.client.get(MC_PROFILE).bearer_auth(&mc.access_token).send().await?;
        if resp.status().as_u16() == 404 {
            return Err(Error::Auth("This Microsoft account doesn't own Minecraft: Java Edition.".into()));
        }
        if !resp.status().is_success() {
            return Err(Error::Auth(format!("profile request failed ({})", resp.status())));
        }
        let p: McProfile = resp.json().await?;
        let active = |v: &[McTexture]| {
            v.iter()
                .find(|t| t.state == "ACTIVE")
                .or_else(|| v.first())
                // Texture URLs come back as http://; the app only loads https.
                .map(|t| t.url.replacen("http://", "https://", 1))
        };
        Ok(Account {
            username: p.name,
            uuid: p.id,
            access_token: mc.access_token,
            xuid,
            client_id: Some(self.client_id.clone()),
            expires_at: crate::profile::now() + mc.expires_in,
            skin_url: active(&p.skins),
            cape_url: active(&p.capes),
        })
    }

    async fn post_json<T: serde::de::DeserializeOwned>(&self, url: &str, body: serde_json::Value) -> Result<T> {
        let resp = self
            .client
            .post(url)
            .header("Accept", "application/json")
            .json(&body)
            .send()
            .await?;
        if !resp.status().is_success() {
            return Err(Error::Status {
                status: resp.status().as_u16(),
                url: url.into(),
            });
        }
        Ok(resp.json().await?)
    }
}

/// Where refresh tokens live. The desktop app plugs in the OS credential store;
/// the default file store is for the CLI and tests.
pub trait TokenStore: Send + Sync {
    fn get(&self, uuid: &str) -> Option<String>;
    fn set(&self, uuid: &str, refresh_token: &str) -> Result<()>;
    fn remove(&self, uuid: &str) -> Result<()>;
}

/// JSON file with owner-only permissions on Unix. Holds refresh tokens only —
/// never passwords.
pub struct FileTokenStore {
    pub path: PathBuf,
}

impl FileTokenStore {
    fn read(&self) -> serde_json::Map<String, serde_json::Value> {
        std::fs::read(&self.path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }
    fn write(&self, m: &serde_json::Map<String, serde_json::Value>) -> Result<()> {
        if let Some(p) = self.path.parent() {
            std::fs::create_dir_all(p).at(p)?;
        }
        std::fs::write(&self.path, serde_json::to_vec(m)?).at(&self.path)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&self.path, std::fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }
}

impl TokenStore for FileTokenStore {
    fn get(&self, uuid: &str) -> Option<String> {
        self.read().get(uuid).and_then(|v| v.as_str()).map(String::from)
    }
    fn set(&self, uuid: &str, refresh_token: &str) -> Result<()> {
        let mut m = self.read();
        m.insert(uuid.into(), refresh_token.into());
        self.write(&m)
    }
    fn remove(&self, uuid: &str) -> Result<()> {
        let mut m = self.read();
        m.remove(uuid);
        self.write(&m)
    }
}
