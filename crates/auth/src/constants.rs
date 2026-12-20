/// Microsoft (Azure) application id used for the login.
///
/// Screen has to register its own application and have it approved by Mojang
/// before the launcher can offer the Microsoft login to players. This is
/// `SCREEN_MSA_CLIENT_ID` when it was set at build time; otherwise debug builds
/// fall back to PandoraLauncher's id so the login can be tried locally, and
/// release builds have `None`: they still compile, with the login turned off.
pub const CLIENT_ID: Option<&str> = match OWN_CLIENT_ID {
    Some(id) => Some(id),
    None if cfg!(debug_assertions) => Some("e5226706-5096-431d-9516-ae48fe263401"),
    None => None,
};

/// True only in a debug build that is using the borrowed development id. A
/// release build without an id has no login at all, so it is not "dev".
pub const IS_DEV_CLIENT_ID: bool = OWN_CLIENT_ID.is_none() && cfg!(debug_assertions);

/// An empty variable (a CI secret that is not set) counts as missing.
const OWN_CLIENT_ID: Option<&str> = match option_env!("SCREEN_MSA_CLIENT_ID") {
    Some(id) if !id.is_empty() => Some(id),
    _ => None,
};

pub const AUTH_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/authorize";
pub const TOKEN_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/token";
pub const REDIRECT_URL_BASE: &str = "http://localhost:3160";
pub const REDIRECT_URL: &str = "http://localhost:3160/auth";
pub const SERVER_ADDRESS: &str = "127.0.0.1:3160";
pub const XBOX_AUTHENTICATE_URL: &str = "https://user.auth.xboxlive.com/user/authenticate";
pub const XSTS_AUTHORIZE_URL: &str = "https://xsts.auth.xboxlive.com/xsts/authorize";
pub const MINECRAFT_LOGIN_WITH_XBOX_URL: &str = "https://api.minecraftservices.com/authentication/login_with_xbox";
pub const MINECRAFT_PROFILE_URL: &str = "https://api.minecraftservices.com/minecraft/profile";
