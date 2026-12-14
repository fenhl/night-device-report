#![allow(unused_crate_dependencies)] // combined lib/bin crate

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

use {
    std::{
        env,
        ffi::OsString,
        time::Duration,
    },
    serde::Serialize,
    tokio::process::Command,
    wheel::io::Annotate as _,
    night_device_report::{
        Config,
        Error,
        ReportData,
    },
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CronReport {
    key: String,
    status: Option<i32>,
}

#[derive(clap::Parser)]
#[clap(version)]
struct Args {
    #[clap(short, long)]
    quiet: bool,
    #[clap(requires = "cmd")]
    cronjob: Option<String>,
    cmd: Option<OsString>,
    args: Vec<OsString>,
}

#[wheel::main]
async fn main(args: Args) -> Result<(), Error> {
    if !args.quiet { println!("starting night-device-report version {}", env!("CARGO_PKG_VERSION")) }
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let config = Config::load().await?;
    let client = reqwest::Client::builder()
        .user_agent(concat!("night-device-report/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(600))
        .http2_prior_knowledge()
        .use_rustls_tls()
        .https_only(true)
        .build()?;
    if let (Some(cronjob), Some(cmd)) = (args.cronjob, args.cmd) {
        let status = Command::new(&cmd).args(args.args).status().await.at_command(cmd.to_string_lossy().into_owned())?;
        let data = CronReport {
            key: config.device_key.clone(),
            status: status.code(),
        };
        client.post(&format!("https://night.fenhl.net/device-report/{}/{}", config.hostname()?, cronjob))
            .json(&data)
            .send().await?
            .error_for_status()?;
    } else {
        let data = ReportData::new(&config, !args.quiet).await?;
        if !args.quiet { println!("sending report") }
        client.post(&format!("https://night.fenhl.net/dev/{}/device-report", config.hostname()?))
            .bearer_auth(&config.device_key)
            .json(&data)
            .send().await?
            .error_for_status()?;
        if !args.quiet { println!("done") }
    }
    Ok(())
}
