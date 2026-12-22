//! What the release workflow runs. Uses the launcher's own types, so what is
//! published is what the launcher reads.

#[cfg(feature = "icon")]
mod slime_icon;

use std::{collections::BTreeMap, path::Path, process::ExitCode};

use manifest::{
    hash,
    update::{self, Asset, Manifest},
};

const HELP: &str = "\
Uso: cargo run -p xtask -- <comando>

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
    use super::*;

    fn arguments(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| word.to_string()).collect()
    }

    fn text(path: &std::path::Path) -> &str {
        path.to_str().unwrap()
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
        assert!(run(&arguments(&["manifest", "--version", "0.8.0"])).unwrap_err().contains("--dir"));
        assert!(run(&arguments(&["publish"])).is_err());
        assert!(run(&arguments(&[])).is_err());
    }
}
