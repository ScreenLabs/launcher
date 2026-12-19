/// Microsoft (Azure) application id used for the login.
///
/// Screen has to register its own application and have it approved by Mojang
/// before the launcher is handed to players. Until then debug builds fall back
/// to PandoraLauncher's id so the login can be tried locally, and release
/// builds refuse to compile without `SCREEN_MSA_CLIENT_ID`.
pub const CLIENT_ID: &str = match OWN_CLIENT_ID {
    Some(id) => id,
    None if cfg!(debug_assertions) => "e5226706-5096-431d-9516-ae48fe263401",
    None => panic!("release builds need the SCREEN_MSA_CLIENT_ID environment variable (Screen's own Microsoft application id)"),
};

/// True when the build is using the borrowed development id.
pub const IS_DEV_CLIENT_ID: bool = OWN_CLIENT_ID.is_none();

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
