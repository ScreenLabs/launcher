//! The Microsoft account: logging in, keeping the session alive, logging out.
//!
//! The tokens live in the system credential store (through the `auth` crate).
//! `accounts.json` only holds each player's name and id.

use std::time::Duration;

use auth::{
    authenticator::{Authenticator, MsaAuthorizationError, XboxAuthenticateError},
    credentials::{AccountCredentials, AuthStageWithData},
    models::MinecraftAccessToken,
    secret::{PlatformSecretStorage, SecretStorageError},
    serve_redirect::{self, ProcessAuthorizationError},
};

use crate::{
    accounts::Account,
    launch::Session,
};

/// False in a build made without the launcher's Microsoft application id: there
/// is no way to log in, and the Play screen says so.
pub const MICROSOFT_LOGIN: bool = auth::constants::CLIENT_ID.is_some();

const LOGIN_TIMEOUT: Duration = Duration::from_secs(10 * 60);

#[derive(thiserror::Error, Debug)]
pub enum AccountError {
    #[error("esta versão do launcher ainda não tem login com a Microsoft")]
    NoMicrosoftLogin,
    #[error("nenhuma conta conectada")]
    NotLoggedIn,
    #[error("a sessão expirou; entre de novo com a conta Microsoft")]
    SessionExpired,
    #[error("o login não foi concluído a tempo")]
    LoginTimedOut,
    #[error("esta conta Microsoft não tem o Minecraft: Java Edition")]
    NoMinecraft,
    #[error("não consegui usar o cofre de senhas do sistema: {0}")]
    Secret(#[from] SecretStorageError),
    #[error("a Microsoft recusou o login: {0}")]
    Microsoft(#[from] MsaAuthorizationError),
    /// Mojang has not approved the application id this build logs in with.
    /// Trying again changes nothing, so the message points at what works.
    #[error("a Mojang ainda não liberou este launcher para o login com a conta Microsoft, e sem ele o jogo não abre")]
    AppNotApproved,
    #[error("falha ao falar com o Xbox ou com o Minecraft: {0}")]
    Xbox(#[source] XboxAuthenticateError),
    #[error("falha ao receber a resposta do login no navegador: {0}")]
    Redirect(#[from] ProcessAuthorizationError),
    #[error("erro de disco: {0}")]
    Io(#[from] std::io::Error),
}

impl From<XboxAuthenticateError> for AccountError {
    fn from(error: XboxAuthenticateError) -> Self {
        match error {
            XboxAuthenticateError::AppNotApproved => Self::AppNotApproved,
            other => Self::Xbox(other),
        }
    }
}

/// Walks the chain Microsoft → Xbox Live → XSTS → Minecraft from wherever
/// the stored tokens still allow, refreshing what has expired.
async fn minecraft_token(
    authenticator: &mut Authenticator,
    credentials: &mut AccountCredentials,
) -> Result<MinecraftAccessToken, AccountError> {
    // Each step moves one stage forward, so five is enough; the limit only
    // stops a server that keeps handing out already-expired tokens.
    for _ in 0..8 {
        match credentials.stage() {
            AuthStageWithData::AccessToken(token) => return Ok(token),
            AuthStageWithData::XboxSecure { xsts, userhash } => {
                credentials.access_token = Some(authenticator.authenticate_minecraft(&xsts, &userhash).await?);
            },
            AuthStageWithData::XboxLive(xbl) => {
                credentials.xsts = Some(authenticator.obtain_xsts(&xbl).await?);
            },
            AuthStageWithData::MsaAccess(msa_access) => {
                credentials.xbl = Some(authenticator.authenticate_xbox(&msa_access).await?);
            },
            AuthStageWithData::MsaRefresh(refresh) => {
                match authenticator.refresh_msa(&refresh).await? {
                    Some(tokens) => {
                        credentials.msa_access = Some(tokens.access);
                        if tokens.refresh.is_some() {
                            credentials.msa_refresh = tokens.refresh;
                        }
                    },
                    None => {
                        credentials.msa_refresh = None;
                        return Err(AccountError::SessionExpired);
                    },
                }
            },
            AuthStageWithData::Initial => return Err(AccountError::SessionExpired),
        }
    }
    Err(AccountError::SessionExpired)
}

/// Logs in through the browser. `open_url` receives the Microsoft page to
/// open; the answer comes back to a local address this function listens on.
/// The tokens go to the credential store; adding the account to the list is
/// the caller's job.
pub async fn login(client: &reqwest::Client, open_url: impl FnOnce(&str)) -> Result<Account, AccountError> {
    if !MICROSOFT_LOGIN {
        return Err(AccountError::NoMicrosoftLogin);
    }
    let mut authenticator = Authenticator::new(client.clone());
    let pending = authenticator.create_authorization();
    open_url(pending.url.as_str());

    let finished = tokio::time::timeout(LOGIN_TIMEOUT, serve_redirect::start_server(pending))
        .await
        .map_err(|_| AccountError::LoginTimedOut)??;
    let tokens = authenticator.finish_authorization(finished).await?;

    let mut credentials = AccountCredentials {
        msa_refresh: tokens.refresh,
        msa_access: Some(tokens.access),
        ..AccountCredentials::default()
    };
    let token = minecraft_token(&mut authenticator, &mut credentials).await?;
    let profile = match authenticator.get_minecraft_profile(&token).await {
        Err(XboxAuthenticateError::NonOkHttpStatus(_, status)) if status == reqwest::StatusCode::NOT_FOUND => {
            return Err(AccountError::NoMinecraft);
        },
        other => other?,
    };

    PlatformSecretStorage::new().await?.write_credentials(profile.id, &credentials).await?;
    Ok(Account { uuid: profile.id, name: profile.name.to_string() })
}

/// A session ready to start the game with, refreshing tokens when needed.
pub async fn session(client: &reqwest::Client, account: &Account) -> Result<Session, AccountError> {
    if !MICROSOFT_LOGIN {
        return Err(AccountError::NoMicrosoftLogin);
    }
    let storage = PlatformSecretStorage::new().await?;
    let mut credentials = storage.read_credentials(account.uuid).await?.ok_or(AccountError::SessionExpired)?;

    let mut authenticator = Authenticator::new(client.clone());
    let token = minecraft_token(&mut authenticator, &mut credentials).await;
    // Whatever was refreshed on the way is worth keeping, even on failure.
    storage.write_credentials(account.uuid, &credentials).await?;

    Ok(Session {
        name: account.name.clone(),
        uuid: account.uuid,
        access_token: token?.secret().to_string(),
    })
}

/// Deletes the account's tokens from the credential store. Taking the account
/// out of the list is the caller's job.
pub async fn forget(account: &Account) -> Result<(), AccountError> {
    PlatformSecretStorage::new().await?.delete_credentials(account.uuid).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore = "writes to and deletes from the real system credential store"]
    async fn secret_storage_roundtrip() {
        let uuid = uuid::Uuid::new_v4();
        let storage = PlatformSecretStorage::new().await.unwrap();
        assert!(storage.read_credentials(uuid).await.unwrap().is_none_or(|c| c.msa_refresh.is_none()));

        let credentials = AccountCredentials { msa_refresh: Some("refresh-token-de-teste".into()), ..Default::default() };
        storage.write_credentials(uuid, &credentials).await.unwrap();
        let read = storage.read_credentials(uuid).await.unwrap().expect("stored");
        assert_eq!(read.msa_refresh.as_deref(), Some("refresh-token-de-teste"));

        storage.delete_credentials(uuid).await.unwrap();
        assert!(storage.read_credentials(uuid).await.unwrap().is_none_or(|c| c.msa_refresh.is_none()));
    }

    #[test]
    fn an_unapproved_application_has_a_message_of_its_own() {
        let error = AccountError::from(XboxAuthenticateError::AppNotApproved);
        assert!(matches!(error, AccountError::AppNotApproved), "{error:?}");
        let text = error.to_string();
        assert!(text.contains("Mojang") && !text.contains("offline"), "{text}");
    }

    #[test]
    fn another_refusal_says_which_service_answered() {
        let refusal = XboxAuthenticateError::NonOkHttpStatus(auth::authenticator::XSTS, reqwest::StatusCode::UNAUTHORIZED);
        let error = AccountError::from(refusal);
        assert!(matches!(error, AccountError::Xbox(_)), "{error:?}");
        assert!(error.to_string().contains("Xbox (XSTS) answered 401"), "{error}");
    }
}
