//! What the release workflow runs. Uses the launcher's own types, so what is
//! published is what the launcher reads.

#[cfg(feature = "icon")]
mod slime_icon;

use std::{collections::BTreeMap, path::Path, process::ExitCode};

use manifest::{
    hash,
    pack::{Pack, PackMod, PackModSource, SCREEN_MOD_NAME},
    update::{self, Asset, Manifest},
};

const HELP: &str = "\
Uso: cargo run -p xtask -- <comando>

  pack --base <pack.json> --jar <arquivo> --mod-version <v> --minecraft <versão> [--modern-dir <pasta>]
      imprime o pack com a entrada do mod Screen apontando para esse jar
  manifest --version <v> --dir <pasta>
      grava <pasta>/latest.json com os executáveis do launcher que estão nela
  icon --out <ico> --png <png>
      desenha o ícone do launcher: o do Windows (16 a 256 pixels) e o PNG da janela
  mod-art --dir <mod/src/main/resources/assets/screen>
      desenha o Péricles do mod: o ícone e a figura do menu
";

/// The sizes Windows asks an icon for, smallest first.
#[cfg(feature = "icon")]
const ICON_SIZES: [u32; 7] = [16, 24, 32, 48, 64, 128, 256];

/// The platforms a launcher release can carry.
const PLATFORMS: [&str; 3] = ["windows-x64", "linux-x64", "macos-arm64"];

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match run(&arguments) {
        Ok(output) => {
            print!("{output}");
            ExitCode::SUCCESS
        },
        Err(message) => {
            eprintln!("erro: {message}");
            ExitCode::FAILURE
        },
    }
}

/// Runs one command and returns what goes to the standard output.
fn run(arguments: &[String]) -> Result<String, String> {
    let (command, rest) = arguments.split_first().ok_or(HELP)?;
    let options = options(rest)?;
    let option = |name: &str| options.get(name).map(String::as_str).ok_or_else(|| format!("falta --{name}\n\n{HELP}"));

    match command.as_str() {
        "pack" => pack(Path::new(option("base")?), Path::new(option("jar")?), option("mod-version")?, option("minecraft")?, options.get("modern-dir").map(Path::new)),
        "manifest" => manifest(option("version")?, Path::new(option("dir")?)).map(|()| String::new()),
        #[cfg(feature = "icon")]
        "icon" => icon(Path::new(option("out")?), Path::new(option("png")?)).map(|()| String::new()),
        #[cfg(feature = "icon")]
        "mod-art" => mod_art(Path::new(option("dir")?)).map(|()| String::new()),
        #[cfg(not(feature = "icon"))]
        "icon" | "mod-art" => Err("esse comando exige a feature `icon` (rode sem --no-default-features)".into()),
        other => Err(format!("comando desconhecido: {other}\n\n{HELP}")),
    }
}

/// `--name value` pairs.
fn options(arguments: &[String]) -> Result<BTreeMap<String, String>, String> {
    let mut options = BTreeMap::new();
    for pair in arguments.chunks(2) {
        match pair {
            [name, value] if name.starts_with("--") => options.insert(name[2..].to_string(), value.clone()),
            _ => return Err(format!("esperava pares --nome valor, achei: {}", pair.join(" "))),
        };
    }
    Ok(options)
}

fn pack(base: &Path, jar: &Path, mod_version: &str, minecraft: &str, modern: Option<&Path>) -> Result<String, String> {
    let base_text = std::fs::read_to_string(base).map_err(|error| format!("{}: {error}", base.display()))?;
    let base_pack = Pack::parse(&base_text).map_err(|error| format!("{}: {error}", base.display()))?;
    let sha1 = hash::sha1_file(jar).map_err(|error| format!("{}: {error}", jar.display()))?;
    let mut pack = base_pack.with_screen_mod(mod_version, &sha1, minecraft).map_err(|error| error.to_string())?;
    if let Some(dir) = modern {
        for mc in ["26.4", "26.4.1"] {
            let filename = format!("screen-mc{mc}-{mod_version}.jar");
            let path = dir.join(&filename);
            let sha1 = hash::sha1_file(&path).map_err(|error| format!("{}: {error}", path.display()))?;
            let api = pack.mods.iter_mut().find(|entry| matches!(
                &entry.source, PackModSource::Modrinth { modrinth, .. } if modrinth == "fabric-api"
            )).ok_or("o pack precisa de fabric-api")?;
            if !api.applies_to(mc) {
                api.minecraft.push(mc.into());
            }
            pack.mods.push(PackMod {
                minecraft: vec![mc.into()],
                source: PackModSource::Url {
                    url: format!("https://github.com/ScreenLabs/launcher/releases/download/mod-{mod_version}/{filename}"),
                    filename,
                    sha1,
                    name: Some(SCREEN_MOD_NAME.into()),
                    version: Some(mod_version.into()),
                },
            });
        }
        Pack::parse(&pack.to_json()).map_err(|error| error.to_string())?;
    }
    Ok(pack.to_json())
}

fn manifest(version: &str, dir: &Path) -> Result<(), String> {
    if !update::is_version(version) {
        return Err(format!("'{version}' não é uma versão que o launcher saiba comparar (três números)"));
    }

    let mut assets = BTreeMap::new();
    for platform in PLATFORMS {
        let name = update::asset_name(platform);
        let path = dir.join(&name);
        if !path.is_file() {
            continue;
        }
        let sha256 = hash::sha256_file(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        assets.insert(platform.to_string(), Asset { name, sha256 });
    }
    if assets.is_empty() {
        return Err(format!("nenhum executável do launcher em {}", dir.display()));
    }

    let manifest = Manifest { version: version.to_string(), assets };
    let mut json = serde_json::to_string_pretty(&manifest).map_err(|error| error.to_string())?;
    json.push('\n');
    let path = dir.join("latest.json");
    std::fs::write(&path, json).map_err(|error| format!("{}: {error}", path.display()))
}

/// Writes the launcher's icon as an `.ico` with every size in `ICON_SIZES` and
/// as the PNG the window uses.
#[cfg(feature = "icon")]
fn icon(out: &Path, png: &Path) -> Result<(), String> {
    use image::{
        ExtendedColorType,
        codecs::ico::{IcoEncoder, IcoFrame},
    };

    let draw = |size: u32| slime_icon::draw(size).ok_or_else(|| format!("sem desenho do ícone para {size} pixels"));

    let mut frames = Vec::new();
    for size in ICON_SIZES {
        let frame = IcoFrame::as_png(draw(size)?.as_raw(), size, size, ExtendedColorType::Rgba8).map_err(|error| error.to_string())?;
        frames.push(frame);
    }

    let file = std::fs::File::create(out).map_err(|error| format!("{}: {error}", out.display()))?;
    IcoEncoder::new(std::io::BufWriter::new(file)).encode_images(&frames).map_err(|error| format!("{}: {error}", out.display()))?;
    draw(256)?.save_with_format(png, image::ImageFormat::Png).map_err(|error| format!("{}: {error}", png.display()))
}

/// Draws the slime the mod carries: its icon and the picture in its menu.
#[cfg(feature = "icon")]
fn mod_art(dir: &Path) -> Result<(), String> {
    let icon = slime_icon::draw(128).ok_or("sem desenho do ícone para 128 pixels")?;
    for (name, picture) in [("icon.png", icon), ("textures/gui/pericles.png", slime_icon::sheet())] {
        let path = dir.join(name);
        picture.save_with_format(&path, image::ImageFormat::Png).map_err(|error| format!("{}: {error}", path.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use manifest::pack::Pack;

    use super::*;

    fn arguments(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| word.to_string()).collect()
    }

    fn text(path: &std::path::Path) -> &str {
        path.to_str().unwrap()
    }

    /// A folder with a copy of the repository's pack and a jar that says "hello".
    fn pack_inputs() -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
        let temp = tempfile::tempdir().unwrap();
        let base = temp.path().join("screen.json");
        let jar = temp.path().join("screen-0.2.0.jar");
        std::fs::write(&base, include_str!("../../../pack/screen.json")).unwrap();
        std::fs::write(&jar, b"hello").unwrap();
        (temp, base, jar)
    }

    #[test]
    fn pack_prints_the_pack_with_the_jar_that_was_built() {
        let (_temp, base, jar) = pack_inputs();

        let printed = run(&arguments(&[
            "pack", "--base", text(&base), "--jar", text(&jar), "--mod-version", "0.2.0", "--minecraft", "1.21.11",
        ]))
        .unwrap();

        let expected = Pack::embedded()
            .with_screen_mod("0.2.0", "aaf4c61ddcc5e8a2dabede0f3b482cd9aea9434d", "1.21.11")
            .unwrap();
        assert_eq!(Pack::parse(&printed).unwrap(), expected);
        assert_eq!(printed, expected.to_json());
    }

    #[test]
    fn pack_selects_one_screen_jar_and_fabric_api_per_version() {
        let (temp, base, jar) = pack_inputs();
        let build = || pack(&base, &jar, "0.3.0", "1.21.11", Some(temp.path()));
        assert!(build().is_err());
        for mc in ["26.4", "26.4.1"] {
            std::fs::write(temp.path().join(format!("screen-mc{mc}-0.3.0.jar")), mc).unwrap();
        }
        let published = Pack::parse(&build().unwrap()).unwrap();
        for mc in ["1.21.11", "26.4", "26.4.1"] {
            let active = || published.mods.iter().filter(|entry| entry.applies_to(mc));
            assert_eq!(active().filter(|entry| entry.label() == "fabric-api").count(), 1);
            let screen: Vec<_> = active().filter(|entry| entry.label() == "Péricles").collect();
            assert_eq!(screen.len(), 1);
            let PackModSource::Url { filename, url, .. } = &screen[0].source else { panic!() };
            assert!(url.ends_with(filename));
            if mc != "1.21.11" {
                assert_eq!(filename, &format!("screen-mc{mc}-0.3.0.jar"));
            }
        }
    }

    #[test]
    fn pack_refuses_a_base_that_is_not_a_pack() {
        let (_temp, base, jar) = pack_inputs();
        std::fs::write(&base, "{}").unwrap();

        let result = run(&arguments(&[
            "pack", "--base", text(&base), "--jar", text(&jar), "--mod-version", "0.2.0", "--minecraft", "1.21.11",
        ]));

        assert!(result.is_err());
    }

    #[test]
    fn pack_refuses_a_jar_that_is_not_there() {
        let (temp, base, _jar) = pack_inputs();
        let missing = temp.path().join("nope.jar");

        let result = run(&arguments(&[
            "pack", "--base", text(&base), "--jar", text(&missing), "--mod-version", "0.2.0", "--minecraft", "1.21.11",
        ]));

        assert!(result.unwrap_err().contains("nope.jar"));
    }

    #[test]
    fn manifest_lists_the_builds_that_are_there() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::write(temp.path().join("screen-launcher-windows-x64.exe"), b"hello").unwrap();
        std::fs::write(temp.path().join("screen-launcher-linux-x64"), b"world").unwrap();
        std::fs::write(temp.path().join("notes.txt"), b"not a build").unwrap();

        run(&arguments(&["manifest", "--version", "0.2.0", "--dir", text(temp.path())])).unwrap();

        let written = std::fs::read_to_string(temp.path().join("latest.json")).unwrap();
        let manifest: manifest::update::Manifest = serde_json::from_str(&written).unwrap();
        assert_eq!(manifest.version, "0.2.0");
        assert_eq!(manifest.assets.keys().collect::<Vec<_>>(), ["linux-x64", "windows-x64"]);
        let windows = &manifest.assets["windows-x64"];
        assert_eq!(windows.name, "screen-launcher-windows-x64.exe");
        assert_eq!(windows.sha256, "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824");
        assert_eq!(
            manifest.assets["linux-x64"].sha256,
            "486ea46224d1bb4fb680f34f7c9ad96a8f24ec88be73ea8e5a6c65260e9cb8a7"
        );
    }

    #[test]
    fn manifest_with_no_builds_is_an_error() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::write(temp.path().join("notes.txt"), b"not a build").unwrap();

        let result = run(&arguments(&["manifest", "--version", "0.2.0", "--dir", text(temp.path())]));

        assert!(result.is_err());
        assert!(!temp.path().join("latest.json").exists());
    }

    #[test]
    fn manifest_refuses_a_version_launchers_cannot_compare() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::write(temp.path().join("screen-launcher-linux-x64"), b"world").unwrap();

        for version in ["v0.2.0", "0.2", "0.2.0-beta"] {
            let result = run(&arguments(&["manifest", "--version", version, "--dir", text(temp.path())]));
            assert!(result.is_err(), "{version}");
        }
        assert!(!temp.path().join("latest.json").exists());
    }

    #[cfg(feature = "icon")]
    #[test]
    fn icon_holds_every_size_windows_asks_for() {
        let temp = tempfile::tempdir().unwrap();
        let out = temp.path().join("screen.ico");
        let png = temp.path().join("icon.png");
        run(&arguments(&["icon", "--out", text(&out), "--png", text(&png)])).unwrap();
        assert_eq!(image::image_dimensions(&png).unwrap(), (256, 256));

        let file = std::fs::File::open(&out).unwrap();
        let decoder = image::codecs::ico::IcoDecoder::new(std::io::BufReader::new(file)).unwrap();
        // The decoder picks the largest image.
        assert_eq!(image::ImageDecoder::dimensions(&decoder), (256, 256));
        // ICONDIR: reserved 0, type 1, count 7.
        let bytes = std::fs::read(&out).unwrap();
        assert_eq!(&bytes[..6], &[0, 0, 1, 0, 7, 0]);
    }

    #[cfg(feature = "icon")]
    #[test]
    fn icon_into_a_missing_folder_is_an_error() {
        assert!(run(&arguments(&["icon", "--out", "nope/x.ico", "--png", "nope/x.png"])).is_err());
    }

    #[test]
    fn a_missing_option_or_an_unknown_command_is_an_error() {
        assert!(run(&arguments(&["pack", "--base", "x"])).unwrap_err().contains("--jar"));
        assert!(run(&arguments(&["publish"])).is_err());
        assert!(run(&arguments(&[])).is_err());
    }
}
