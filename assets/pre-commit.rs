#!/usr/bin/env -S cargo +nightly -Zscript
---
[package]
edition = "2024"
rust-version = "1.99" # nixpkgs stable

[lints.rust]
rust_2018_idioms = "deny"
unsafe_code = "forbid"
unused = "deny"
unused_crate_dependencies = "deny"
unused_import_braces = "deny"
unused_lifetimes = "deny"
unused_qualifications = "deny"
warnings = "deny"

[dependencies]
clap = { version = "4", features = ["derive"] }
itertools = "0.15"
lazy-regex = "3"
semver = { version = "1", features = ["serde"] }
serde = { version = "1", features = ["derive"] }
thiserror = "2"
tokio = { version = "1", features = ["process"] }
toml = "1"
wheel = { git = "https://github.com/fenhl/wheel" }
---

use {
    std::{
        collections::HashMap,
        process::Stdio,
    },
    lazy_regex::regex_is_match,
    semver::Version,
    serde::Deserialize,
    tokio::process::Command,
    wheel::{
        io::Annotate as _,
        process::AsyncCommandOutputExt as _,
    },
};

#[derive(Deserialize)]
struct CargoToml {
    package: Package,
    dependencies: HashMap<String, DependencySpec>,
}

#[derive(Deserialize)]
struct Package {
    version: Version,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum DependencySpec {
    VersionOnly(String),
    Table {
        version: Option<String>,
    },
}

#[derive(clap::Parser)]
struct Args {
    against: String,
}

#[derive(Debug, thiserror::Error)]
enum Error {
    #[error(transparent)] Io(#[from] wheel::io::Error),
    #[error(transparent)] Process(#[from] wheel::process::Error),
    #[error(transparent)] Toml(#[from] toml::de::Error),
    #[error(transparent)] Utf8(#[from] std::string::FromUtf8Error),
    #[error("Missing version bump in Cargo.lock")]
    MissingLockVersionBump,
    #[error("Missing version bump in Cargo.toml")]
    MissingVersionBump,
    #[error("version {version:?} for dependency {name:?} is not in its shortest form")]
    OverspecifiedVersion {
        name: String,
        version: String,
    },
}

impl wheel::CustomExit for Error {
    fn exit(self, cmd_name: &'static str) {
        match self {
            Self::Process(wheel::process::Error::Exit { name, output }) => {
                eprintln!("{cmd_name}: command `{name}` exited with {}", output.status);
                eprintln!("stdout:");
                eprintln!("{}", String::from_utf8_lossy(&output.stdout));
                eprintln!("stderr:");
                eprintln!("{}", String::from_utf8_lossy(&output.stderr));
            }
            _ => {
                eprintln!("{cmd_name}: {self}");
                eprintln!("debug info: {self:?}");
            }
        }
        std::process::exit(1)
    }
}

#[wheel::main(custom_exit)]
async fn main(Args { against }: Args) -> Result<(), Error> {
    let old_manifest = toml::from_slice::<CargoToml>(&Command::new("git").arg("show").arg(format!("{against}:Cargo.toml")).stdout(Stdio::piped()).check("git show").await?.stdout)?;
    let new_manifest = toml::from_slice::<CargoToml>(&Command::new("git").arg("show").arg(":Cargo.toml").stdout(Stdio::piped()).check("git show").await?.stdout)?;
    if old_manifest.package.version == new_manifest.package.version {
        return Err(Error::MissingVersionBump)
    }

    for (name, value) in new_manifest.dependencies {
        if let Some(version) = match value {
            DependencySpec::VersionOnly(version) => Some(version),
            DependencySpec::Table { version } => version,
        } && !regex_is_match!(r"^(?:0\.)*[1-9][0-9]*$", &version) {
            return Err(Error::OverspecifiedVersion { name, version })
        }
    }

    let old_cargo_lock = String::from_utf8(Command::new("git").arg("show").arg(format!("{against}:Cargo.lock")).stdout(Stdio::piped()).check("git show").await?.stdout)?;
    let new_cargo_lock = String::from_utf8(Command::new("git").arg("show").arg(":Cargo.lock").stdout(Stdio::piped()).check("git show").await?.stdout)?;
    if old_cargo_lock == new_cargo_lock { //TODO more precisely compare the version field
        return Err(Error::MissingLockVersionBump)
    }

    cfg_select! {
        windows => {
            println!("cargo check");
            Command::new("cargo").arg("check").spawn().at_command("cargo check")?.check("cargo check").await?;
            println!("cargo check --all-features");
            Command::new("cargo").arg("check").arg("--all-features").spawn().at_command("cargo check --all-features")?.check("cargo check --all-features").await?;
            println!("nix build");
            Command::new("wsl").arg("nix").arg("build").arg("--no-link").spawn().at_command("nix build")?.check("nix build").await?;
        }
        _ => {
            println!("cargo check --all-features");
            Command::new("nix").arg("develop").arg("--command").arg("cargo").arg("check").arg("--all-features").spawn().at_command("cargo check --all-features")?.check("cargo check --all-features").await?;
            println!("nix build");
            Command::new("nix").arg("build").arg("--no-link").spawn().at_command("nix build")?.check("nix build").await?;
        }
    }

    Ok(())
}
