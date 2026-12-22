/// Microsoft (Azure) application id used for the login: Péricles' own, taken
/// from `SCREEN_MSA_CLIENT_ID` at build time. A build without it, development
/// ones included, has the login turned off; it never uses another project's id.
/// An empty variable (a CI secret that is not set) counts as missing.
pub const CLIENT_ID: Option<&str> = match option_env!("SCREEN_MSA_CLIENT_ID") {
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
