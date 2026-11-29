//! `indus review …`

use anyhow::bail;

use crate::cli::{GlobalArgs, ReviewCommand};

pub fn run(cmd: ReviewCommand, global: &GlobalArgs) -> anyhow::Result<()> {
    let ReviewCommand::Cancel { package, id } = cmd;
    let id = id.trim();
    if id.is_empty() {
        bail!("--id is empty; find the version id with `indus apps versions`");
    }
    let (client, creds) = super::connect(global)?;
    let package = super::require_package(package.package, &creds)?;
    let value = client.cancel_review(&package, id)?;
    eprintln!("Review of version {id} for {package} cancelled.");
    super::print(&value, global);
    Ok(())
}
