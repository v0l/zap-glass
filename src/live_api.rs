use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use serde::de::DeserializeOwned;
use serde_json::Value;
use url::Url;
use zap_stream_api_common::{
    AccountInfo, CreateStreamKeyRequest, CreateStreamKeyResponse, ForwardRequest, ForwardResponse,
    HistoryResponse, PatchAccount, PatchEvent, PatchEventDetails, StreamKey, TopupResponse,
    UpdateForwardRequest,
};

use crate::signer::Signer;

pub const API_PREFIX: &str = "/api/v1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verb {
    Get,
    Post,
    Patch,
    Delete,
}

impl Verb {
    pub fn name(self) -> &'static str {
        match self {
            Verb::Get => "GET",
            Verb::Post => "POST",
            Verb::Patch => "PATCH",
            Verb::Delete => "DELETE",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct EndpointSpec {
    pub name: &'static str,
    pub verb: Verb,
    pub path: &'static str,
    pub auth: bool,
}

pub const ENDPOINTS: [EndpointSpec; 14] = [
    EndpointSpec {
        name: "account.get",
        verb: Verb::Get,
        path: "/account",
        auth: true,
    },
    EndpointSpec {
        name: "account.patch",
        verb: Verb::Patch,
        path: "/account",
        auth: true,
    },
    EndpointSpec {
        name: "event.patch",
        verb: Verb::Patch,
        path: "/event",
        auth: true,
    },
    EndpointSpec {
        name: "forward.create",
        verb: Verb::Post,
        path: "/account/forward",
        auth: true,
    },
    EndpointSpec {
        name: "forward.patch",
        verb: Verb::Patch,
        path: "/account/forward/{id}",
        auth: true,
    },
    EndpointSpec {
        name: "forward.delete",
        verb: Verb::Delete,
        path: "/account/forward/{id}",
        auth: true,
    },
    EndpointSpec {
        name: "history",
        verb: Verb::Get,
        path: "/history",
        auth: true,
    },
    EndpointSpec {
        name: "keys.list",
        verb: Verb::Get,
        path: "/keys",
        auth: true,
    },
    EndpointSpec {
        name: "keys.create",
        verb: Verb::Post,
        path: "/keys",
        auth: true,
    },
    EndpointSpec {
        name: "time",
        verb: Verb::Get,
        path: "/time",
        auth: false,
    },
    EndpointSpec {
        name: "stream.delete",
        verb: Verb::Delete,
        path: "/stream/{id}",
        auth: true,
    },
    EndpointSpec {
        name: "topup",
        verb: Verb::Get,
        path: "/topup",
        auth: true,
    },
    EndpointSpec {
        name: "games.search",
        verb: Verb::Get,
        path: "/games/search",
        auth: false,
    },
    EndpointSpec {
        name: "games.get",
        verb: Verb::Get,
        path: "/games/{id}",
        auth: false,
    },
];

pub const SITE_ENDPOINTS: [EndpointSpec; 1] = [EndpointSpec {
    name: "withdraw",
    verb: Verb::Post,
    path: "/withdraw",
    auth: true,
}];

#[derive(Debug, serde::Deserialize)]
pub struct WithdrawReply {
    #[serde(default)]
    pub preimage: String,
    #[serde(default)]
    pub error: Option<String>,
}

pub fn spec(name: &str) -> &'static EndpointSpec {
    ENDPOINTS
        .iter()
        .chain(&SITE_ENDPOINTS)
        .find(|e| e.name == name)
        .unwrap_or_else(|| panic!("no endpoint named {name}"))
}

pub fn request_url(
    base: &str,
    spec: &EndpointSpec,
    arg: Option<&str>,
    query: &[(&str, String)],
) -> Result<String> {
    let mut path = spec.path.to_string();
    if path.contains("{id}") {
        let id = arg.ok_or_else(|| anyhow!("{} needs an id", spec.name))?;
        if id.is_empty() || id.contains(['/', '?', '#']) {
            bail!("{} got a bad id", spec.name);
        }
        path = path.replace("{id}", id);
    } else if arg.is_some() {
        bail!("{} takes no id", spec.name);
    }
    let mut url = Url::parse(&format!("{}{API_PREFIX}{path}", base.trim_end_matches('/')))
        .with_context(|| format!("api url {base:?}"))?;
    if !query.is_empty() {
        url.query_pairs_mut().extend_pairs(query.iter().cloned());
    }
    Ok(url.to_string())
}

pub fn loggable_path(url: &str) -> String {
    Url::parse(url)
        .map(|u| u.path().to_string())
        .unwrap_or_default()
}

pub struct LiveApi {
    base: String,
    agent: ureq::Agent,
}

impl LiveApi {
    pub fn new(base: &str, timeout: Duration) -> LiveApi {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(timeout))
            .http_status_as_error(false)
            .build()
            .into();
        LiveApi {
            base: base.trim_end_matches('/').to_string(),
            agent,
        }
    }

    pub fn base(&self) -> &str {
        &self.base
    }

    pub async fn call<R: DeserializeOwned>(
        &self,
        signer: &dyn Signer,
        spec: &EndpointSpec,
        arg: Option<&str>,
        query: &[(&str, String)],
        body: Option<String>,
    ) -> Result<R> {
        let url = request_url(&self.base, spec, arg, query)?;
        let auth = if spec.auth {
            Some(signer.nip98_header(&url, spec.verb.name()).await?)
        } else {
            None
        };
        let agent = self.agent.clone();
        let verb = spec.verb;
        let name = spec.name;
        let path = loggable_path(&url);
        let started = Instant::now();
        let sent = tokio::task::spawn_blocking(move || exchange(&agent, verb, &url, auth, body))
            .await
            .context("api task")?;
        let ms = started.elapsed().as_millis() as u64;
        match sent {
            Ok((status, text)) => {
                tracing::info!(method = verb.name(), path = %path, status, ms, endpoint = name, "live api");
                if !(200..300).contains(&status) {
                    bail!("{} {path}: {status} {}", verb.name(), error_text(&text));
                }
                serde_json::from_str(&text).with_context(|| format!("{name}: unexpected reply"))
            }
            Err(e) => {
                tracing::error!(method = verb.name(), path = %path, ms, endpoint = name, error = %e, "live api failed");
                Err(e.context(format!("{} {path}", verb.name())))
            }
        }
    }

    pub async fn account(&self, signer: &dyn Signer) -> Result<AccountInfo> {
        self.call(signer, spec("account.get"), None, &[], None)
            .await
    }

    pub async fn patch_account(&self, signer: &dyn Signer, patch: &PatchAccount) -> Result<()> {
        let _: Value = self
            .call(
                signer,
                spec("account.patch"),
                None,
                &[],
                Some(serde_json::to_string(patch)?),
            )
            .await?;
        Ok(())
    }

    pub async fn set_event(&self, signer: &dyn Signer, patch: &PatchEvent) -> Result<()> {
        let _: Value = self
            .call(
                signer,
                spec("event.patch"),
                None,
                &[],
                Some(serde_json::to_string(patch)?),
            )
            .await?;
        Ok(())
    }

    pub async fn create_forward(
        &self,
        signer: &dyn Signer,
        req: &ForwardRequest,
    ) -> Result<ForwardResponse> {
        self.call(
            signer,
            spec("forward.create"),
            None,
            &[],
            Some(serde_json::to_string(req)?),
        )
        .await
    }

    pub async fn set_forward_disabled(
        &self,
        signer: &dyn Signer,
        id: u64,
        disabled: bool,
    ) -> Result<()> {
        let body = serde_json::to_string(&UpdateForwardRequest { disabled })?;
        let _: Value = self
            .call(
                signer,
                spec("forward.patch"),
                Some(&id.to_string()),
                &[],
                Some(body),
            )
            .await?;
        Ok(())
    }

    pub async fn delete_forward(&self, signer: &dyn Signer, id: u64) -> Result<()> {
        let _: Value = self
            .call(
                signer,
                spec("forward.delete"),
                Some(&id.to_string()),
                &[],
                None,
            )
            .await?;
        Ok(())
    }

    pub async fn history(
        &self,
        signer: &dyn Signer,
        page: u32,
        limit: u32,
    ) -> Result<HistoryResponse> {
        self.call(
            signer,
            spec("history"),
            None,
            &[("page", page.to_string()), ("limit", limit.to_string())],
            None,
        )
        .await
    }

    pub async fn keys(&self, signer: &dyn Signer) -> Result<Vec<StreamKey>> {
        self.call(signer, spec("keys.list"), None, &[], None).await
    }

    pub async fn create_key(
        &self,
        signer: &dyn Signer,
        event: PatchEventDetails,
    ) -> Result<CreateStreamKeyResponse> {
        let req = CreateStreamKeyRequest {
            event,
            expires: None,
            status: None,
            starts: None,
            ends: None,
        };
        self.call(
            signer,
            spec("keys.create"),
            None,
            &[],
            Some(serde_json::to_string(&req)?),
        )
        .await
    }

    pub async fn withdraw(&self, signer: &dyn Signer, invoice: &str) -> Result<WithdrawReply> {
        self.call(
            signer,
            spec("withdraw"),
            None,
            &[("invoice", invoice.to_string())],
            None,
        )
        .await
    }

    pub async fn supports_withdraw(&self) -> bool {
        let Ok(url) = request_url(&self.base, spec("withdraw"), None, &[]) else {
            return false;
        };
        let agent = self.agent.clone();
        let sent = tokio::task::spawn_blocking(move || agent.head(&url).call()).await;
        match sent {
            Ok(Ok(response)) => {
                let status = response.status().as_u16();
                tracing::info!(status, "withdraw probe");
                status != 404
            }
            Ok(Err(e)) => {
                tracing::warn!(error = %e, "withdraw probe failed");
                false
            }
            Err(e) => {
                tracing::warn!(error = %e, "withdraw probe task");
                false
            }
        }
    }

    pub async fn topup(&self, signer: &dyn Signer, sats: u64) -> Result<TopupResponse> {
        self.call(
            signer,
            spec("topup"),
            None,
            &[("amount", sats.to_string())],
            None,
        )
        .await
    }

    pub async fn delete_stream(&self, signer: &dyn Signer, id: &str) -> Result<()> {
        let _: Value = self
            .call(signer, spec("stream.delete"), Some(id), &[], None)
            .await?;
        Ok(())
    }

    pub async fn server_time(&self, signer: &dyn Signer) -> Result<u64> {
        let v: Value = self.call(signer, spec("time"), None, &[], None).await?;
        v["time"].as_u64().context("time reply has no time")
    }
}

fn exchange(
    agent: &ureq::Agent,
    verb: Verb,
    url: &str,
    auth: Option<String>,
    body: Option<String>,
) -> Result<(u16, String)> {
    let mut b = ureq::http::Request::builder()
        .method(verb.name())
        .uri(url)
        .header("Accept", "application/json");
    if let Some(a) = auth {
        b = b.header("Authorization", a);
    }
    let has_body = body.is_some();
    if has_body {
        b = b.header("Content-Type", "application/json");
    }
    let request = b.body(body.unwrap_or_default())?;
    let mut response = agent.run(request)?;
    let status = response.status().as_u16();
    let text = response.body_mut().read_to_string()?;
    Ok((status, text))
}

fn error_text(body: &str) -> String {
    serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| v["error"].as_str().map(str::to_string))
        .unwrap_or_else(|| body.chars().take(200).collect())
}

pub const HIDDEN: &str = "<hidden>";

pub fn shown_key(key: &str, show: bool) -> String {
    if show || key.is_empty() {
        key.to_string()
    } else {
        HIDDEN.to_string()
    }
}
