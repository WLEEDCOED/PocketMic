use anyhow::{bail, Context, Result};
use reqwest::{Client, Url};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Waiting,
    Pending,
    Approved,
    Rejected,
    Revoked,
    Expired,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub id: String,
    pub state: State,
    pub generation: u32,
    pub topic: Option<String>,
    pub desktop_name: String,
    pub phone_name: Option<String>,
    pub relay_only: bool,
    pub expires_at: String,
}

#[derive(Deserialize)]
pub struct SessionResult {
    pub session: Session,
    pub qr: Option<String>,
    pub code: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IceResult {
    pub ice_servers: Vec<IceServer>,
    pub turn_available: bool,
}

#[derive(Deserialize)]
pub struct IceServer {
    pub urls: Vec<String>,
    pub username: Option<String>,
    pub credential: Option<String>,
}

#[derive(Deserialize, Serialize, Clone)]
pub struct Health {
    pub configured: bool,
    #[serde(default)]
    pub ready: Option<bool>,
    #[serde(rename = "turnConfigured")]
    pub turn_configured: bool,
}

pub struct Cloud {
    http: Client,
    app: Url,
    pub(crate) supabase: Url,
    pub(crate) public_key: String,
    auth: Mutex<Option<Auth>>,
}

#[derive(Deserialize)]
struct Tokens {
    access_token: String,
    refresh_token: String,
    expires_in: u64,
}

struct Auth {
    tokens: Tokens,
    expires: Instant,
}

fn base(input: &str) -> Result<Url> {
    let url = Url::parse(input).context("Invalid cloud URL")?;
    let localhost =
        cfg!(debug_assertions) && matches!(url.host_str(), Some("localhost" | "127.0.0.1"));
    if (!(url.scheme() == "https" || (localhost && url.scheme() == "http")))
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || url.path() != "/"
    {
        bail!("Cloud URLs must be HTTPS origins");
    }
    Ok(url)
}

impl Cloud {
    pub fn new(app: &str, supabase: &str, public_key: &str) -> Result<Self> {
        if !public_key.starts_with("sb_publishable_")
            && !(cfg!(debug_assertions) && public_key.starts_with("eyJ"))
        {
            bail!("Set a Supabase publishable key");
        }
        Ok(Self {
            http: Client::builder()
                .timeout(Duration::from_secs(9))
                .redirect(reqwest::redirect::Policy::none())
                .build()?,
            app: base(app)?,
            supabase: base(supabase)?,
            public_key: public_key.to_owned(),
            auth: Mutex::new(None),
        })
    }

    pub fn pairing_link(&self, qr: &str) -> Result<String> {
        let mut url = self.app.join("connect")?;
        url.set_fragment(Some(&format!("qr={qr}")));
        Ok(url.into())
    }

    #[cfg(windows)]
    fn credentials(&self) -> Result<keyring::Entry> {
        let issuer = self.supabase.host_str().context("Supabase host missing")?;
        Ok(keyring::Entry::new(
            "PocketMic",
            &format!(
                "{issuer}:{}",
                self.supabase.port_or_known_default().unwrap_or(443)
            ),
        )?)
    }

    pub async fn token(&self) -> Result<String> {
        let mut guard = self.auth.lock().await;
        if let Some(current) = guard.as_ref() {
            if current.expires > Instant::now() + Duration::from_secs(90) {
                return Ok(current.tokens.access_token.clone());
            }
        }
        let mut refresh = guard.as_ref().map(|a| a.tokens.refresh_token.clone());
        #[cfg(windows)]
        let vault = self.credentials()?;
        #[cfg(windows)]
        if refresh.is_none() {
            refresh = match vault.get_password() {
                Ok(value) => Some(value),
                Err(keyring::Error::NoEntry) => None,
                Err(_) => bail!("Windows Credential Manager is unavailable"),
            };
        }
        let mut tokens = None;
        if let Some(refresh) = refresh {
            let result = self
                .http
                .post(
                    self.supabase
                        .join("auth/v1/token?grant_type=refresh_token")?,
                )
                .header("apikey", &self.public_key)
                .json(&json!({ "refresh_token": refresh }))
                .send()
                .await;
            match result {
                Ok(response) if response.status().is_success() => {
                    tokens = Some(
                        response
                            .json::<Tokens>()
                            .await
                            .context("Invalid auth response")?,
                    );
                }
                Ok(response) if matches!(response.status().as_u16(), 400 | 401 | 403) => {}
                _ => bail!("Supabase authentication is unavailable"),
            }
        }
        let tokens = match tokens {
            Some(tokens) => tokens,
            None => self
                .http
                .post(self.supabase.join("auth/v1/signup")?)
                .header("apikey", &self.public_key)
                .json(&json!({ "data": {} }))
                .send()
                .await
                .map_err(|_| anyhow::anyhow!("Supabase authentication is unavailable"))?
                .error_for_status()
                .map_err(|_| anyhow::anyhow!("Supabase anonymous authentication was rejected"))?
                .json::<Tokens>()
                .await
                .context("Invalid auth response")?,
        };
        #[cfg(windows)]
        vault.set_password(&tokens.refresh_token).map_err(|_| {
            anyhow::anyhow!("Could not store the identity in Windows Credential Manager")
        })?;
        let access = tokens.access_token.clone();
        let expires = Instant::now() + Duration::from_secs(tokens.expires_in.min(86400));
        *guard = Some(Auth { tokens, expires });
        Ok(access)
    }

    pub async fn health(&self) -> Result<Health> {
        let response = self
            .http
            .get(self.app.join("api/health")?)
            .send()
            .await
            .map_err(|_| anyhow::anyhow!("PocketMic cloud is unreachable"))?;
        let success = response.status().is_success();
        let mut health: Health = response
            .json()
            .await
            .context("Invalid PocketMic cloud response")?;
        health.ready.get_or_insert(success && health.configured);
        Ok(health)
    }

    pub async fn post<T: DeserializeOwned>(&self, endpoint: &str, body: Value) -> Result<T> {
        let token = self.token().await?;
        let response = self
            .http
            .post(self.app.join(endpoint)?)
            .bearer_auth(token)
            .json(&body)
            .send()
            .await
            .map_err(|_| anyhow::anyhow!("PocketMic cloud is unreachable"))?;
        if !response.status().is_success() {
            let code = response
                .json::<Value>()
                .await
                .ok()
                .and_then(|value| value.get("error")?.as_str().map(str::to_owned));
            let message = match code.as_deref() {
                Some("session_unavailable") => "The pairing session is no longer available",
                Some("rate_limited") => "Too many requests. Try again shortly",
                Some("capacity") => "The PocketMic service is at capacity",
                Some("relay_unavailable") => "The TURN relay is unavailable",
                Some("unauthorized") => "The desktop identity was rejected",
                _ => "The PocketMic cloud request failed",
            };
            bail!(message);
        }
        response
            .json()
            .await
            .context("Invalid PocketMic cloud response")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cloud_origin_validation() {
        assert!(base("https://pocketmic.example").is_ok());
        assert!(base("http://pocketmic.example").is_err());
        assert!(base("https://user@pocketmic.example").is_err());
        assert!(base("https://pocketmic.example/path").is_err());
    }
}
