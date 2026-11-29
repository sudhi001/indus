//! `indus metadata …`

use std::collections::BTreeSet;
use std::fs;

use anyhow::{Context as _, bail};

use crate::api::{LocalizedText, Metadata};
use crate::cli::{GlobalArgs, LangValue, MetadataCommand, MetadataUpdateArgs};

pub fn run(cmd: MetadataCommand, global: &GlobalArgs) -> anyhow::Result<()> {
    let MetadataCommand::Update(args) = cmd;
    update(args, global)
}

fn update(args: MetadataUpdateArgs, global: &GlobalArgs) -> anyhow::Result<()> {
    let MetadataUpdateArgs {
        package,
        title,
        description,
        description_file,
        country,
        dry_run,
    } = args;

    let country = country.trim().to_ascii_uppercase();
    if country.len() != 2 || !country.chars().all(|c| c.is_ascii_alphabetic()) {
        bail!("--country must be a two-letter code like IN, got {country:?}");
    }

    let mut descriptions = description;
    for entry in description_file {
        let text = fs::read_to_string(&entry.value)
            .with_context(|| format!("reading description file {}", entry.value))?;
        descriptions.push(LangValue {
            language: entry.language,
            value: text,
        });
    }

    let metadata = Metadata {
        title: localize("--title", title, &country)?,
        description: localize("--description", descriptions, &country)?,
    };

    if dry_run {
        let body = serde_json::to_value(&metadata).context("serializing metadata")?;
        super::print(&body, global);
        return Ok(());
    }

    let (client, creds) = super::connect(global)?;
    let package = super::require_package(package.package, &creds)?;
    let value = client.update_metadata(&package, &metadata)?;
    eprintln!("Metadata for {package} updated.");
    super::print(&value, global);
    Ok(())
}

/// Trims each text and rejects a language given twice for the same field.
fn localize(
    flag: &str,
    entries: Vec<LangValue>,
    country: &str,
) -> anyhow::Result<Vec<LocalizedText>> {
    let mut seen = BTreeSet::new();
    entries
        .into_iter()
        .map(|entry| {
            if !seen.insert(entry.language.clone()) {
                bail!("{flag} given twice for language {:?}", entry.language);
            }
            let value = entry.value.trim().to_owned();
            if value.is_empty() {
                bail!("{flag} for language {:?} is empty", entry.language);
            }
            Ok(LocalizedText {
                language: entry.language,
                value,
                country: country.to_owned(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lv(language: &str, value: &str) -> LangValue {
        LangValue {
            language: language.to_owned(),
            value: value.to_owned(),
        }
    }

    #[test]
    fn localize_trims_and_tags_country() {
        let texts = localize("--title", vec![lv("en", "  App \n")], "IN").expect("valid");
        assert_eq!(
            texts,
            vec![LocalizedText {
                language: "en".to_owned(),
                value: "App".to_owned(),
                country: "IN".to_owned(),
            }]
        );
    }

    #[test]
    fn localize_rejects_duplicate_languages() {
        let err =
            localize("--title", vec![lv("en", "a"), lv("en", "b")], "IN").expect_err("duplicate");
        assert!(err.to_string().contains("twice"), "{err}");
    }
}
