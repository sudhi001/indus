//! `indus apps …`

use crate::api::AppResource;
use crate::cli::{AppsCommand, GlobalArgs};

pub fn run(cmd: AppsCommand, global: &GlobalArgs) -> anyhow::Result<()> {
    let (resource, package) = match cmd {
        AppsCommand::Details(arg) => (AppResource::Details, arg.package),
        AppsCommand::Stats(arg) => (AppResource::Stats, arg.package),
        AppsCommand::Versions(arg) => (AppResource::Versions, arg.package),
        AppsCommand::Apks(arg) => (AppResource::Apks, arg.package),
    };
    let (client, creds) = super::connect(global)?;
    let package = super::require_package(package, &creds)?;
    let value = client.app(resource, &package)?;
    super::print(&value, global);
    Ok(())
}
