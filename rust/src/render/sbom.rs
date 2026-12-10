use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::str::FromStr;

use cyclonedx_bom::models::component::Classification;
use cyclonedx_bom::models::external_reference::{
    ExternalReference, ExternalReferenceType, ExternalReferences,
};
use cyclonedx_bom::models::license::{LicenseChoice, Licenses};
use cyclonedx_bom::models::property::{Properties, Property};
use cyclonedx_bom::models::tool::Tools;
use cyclonedx_bom::prelude::{
    Bom, Component, Components, DateTime, Metadata, NormalizedString, Purl, SpecVersion, Uri,
    Validate,
};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use serde::Serialize;
use serde_json::Value;
use url::Position;

use crate::Error;
use crate::graph::{Dependency, Graph};
use crate::metadata::Package;
use crate::options::{Command, Options};

pub(super) fn render(graph: &Graph, options: &Options) -> Result<Vec<u8>, Error> {
    let mut components = BTreeMap::new();
    let mut dependencies = Vec::new();
    let mut unknown = BTreeSet::new();
    for index in graph.visible_indices() {
        let package = &graph.nodes[index].package;
        let mut component = package_component(package)?;
        let reference = component.bom_ref.clone().expect("package has a reference");
        let mut properties = component.properties.take().map_or_default(|props| props.0);
        let mut children = BTreeSet::new();
        for dependency in graph.expanded_children(index) {
            let child = if let Some(target) = dependency.target {
                package_purl(&graph.nodes[target].package)?.to_string()
            } else {
                let missing = missing_component(dependency);
                let reference = missing
                    .bom_ref
                    .clone()
                    .expect("missing package has a reference");
                components.entry(reference.clone()).or_insert(missing);
                unknown.insert(reference.clone());
                reference
            };
            children.insert(child);
        }
        for field in &options.metadata {
            for value in metadata_values(package, field) {
                properties.push(Property::new(
                    format!("pipdeptree:metadata:{field}"),
                    &value,
                ));
            }
        }
        for (field, value) in super::json::computed_json(graph, index, &options.computed) {
            // A property value is plain text, so a list becomes one property per item, as repeated
            // metadata does.
            let values = match value {
                Value::Array(items) => items,
                value => vec![value],
            };
            for value in values {
                let text = match value {
                    Value::String(text) => text,
                    value => value.to_string(),
                };
                properties.push(Property::new(format!("pipdeptree:computed:{field}"), &text));
            }
        }
        if !properties.is_empty() {
            component.properties = Some(Properties(properties));
        }
        components.insert(reference.clone(), component);
        dependencies.push(DependencyEntry {
            reference,
            depends_on: children,
        });
    }
    let bom = Bom {
        metadata: Some(metadata(options)),
        components: Some(Components(components.into_values().collect())),
        spec_version: SpecVersion::V1_5,
        ..Bom::default()
    };
    let mut output = Vec::new();
    bom.output_as_json(&mut output, SpecVersion::V1_5)
        .expect("CycloneDX 1.5 model can be serialized to memory");
    // The library omits empty dependsOn arrays, but an explicit empty array distinguishes known
    // leaves from missing distributions, whose dependency graph is unknown and has no entry. The
    // library writes its spec types only through its own serializer, so these two tables are
    // serialized here and appended rather than patched into a parsed copy of the whole document,
    // which on a long chain holds millions of computed properties. Appending keeps the key order
    // only while no field the library writes after them is set on `bom`.
    let tables = serde_json::to_vec_pretty(&Tables {
        dependencies,
        compositions: (!unknown.is_empty()).then_some([UnknownComposition {
            aggregate: "unknown",
            dependencies: unknown,
        }]),
    })?;
    output.truncate(
        output
            .strip_suffix(b"\n}")
            .expect("a pretty JSON object ends on its own line")
            .len(),
    );
    output.push(b',');
    output.extend_from_slice(
        tables
            .strip_prefix(b"{")
            .expect("a pretty JSON object starts with a brace"),
    );
    output.push(b'\n');
    Ok(output)
}

#[derive(Serialize)]
struct Tables {
    dependencies: Vec<DependencyEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    compositions: Option<[UnknownComposition; 1]>,
}

#[derive(Serialize)]
struct DependencyEntry {
    #[serde(rename = "ref")]
    reference: String,
    #[serde(rename = "dependsOn")]
    depends_on: BTreeSet<String>,
}

#[derive(Serialize)]
struct UnknownComposition {
    aggregate: &'static str,
    dependencies: BTreeSet<String>,
}

fn metadata(options: &Options) -> Metadata {
    let source = match &options.command {
        None => "environment",
        Some(Command::FromLock { .. }) => "lock",
        Some(Command::FromIndex { .. }) => "index",
    };
    let mut tool = Component::new(
        Classification::Application,
        "pipdeptree",
        env!("PIPDEPTREE_VERSION"),
        None,
    );
    tool.publisher = Some(NormalizedString::new("tox-dev"));
    Metadata {
        timestamp: Some(DateTime::now().expect("the current time formats as ISO 8601")),
        // The tool list form is deprecated since CycloneDX 1.5.
        tools: Some(Tools::Object {
            services: None,
            components: Some(Components(vec![tool])),
        }),
        properties: Some(Properties(vec![Property::new("pipdeptree:source", source)])),
        ..Metadata::default()
    }
}

fn package_purl(package: &Package) -> Result<Purl, Error> {
    // The purl standard leaves only alphanumerics, `.-_~` and `:` unencoded in a version; the purl
    // crate still keeps `+` and `!` (https://github.com/phylum-dev/purl/issues/31).
    const PURL_VERSION: &AsciiSet = &NON_ALPHANUMERIC
        .remove(b'.')
        .remove(b'-')
        .remove(b'_')
        .remove(b'~')
        .remove(b':');
    let purl = Purl::new("pypi", &package.key, "").map_err(|error| {
        Error::message(format!(
            "could not identify {} in SBOM: {error}",
            package.name
        ))
    })?;
    if package.version.is_empty() {
        return Ok(purl);
    }
    let version = utf8_percent_encode(&package.version, PURL_VERSION);
    Ok(Purl::from_str(&format!("{purl}@{version}")).expect("a purl parses from any string"))
}

fn metadata_values(package: &Package, field: &str) -> Vec<String> {
    package
        .metadata(field)
        .into_iter()
        .filter(|value| !value.is_empty() && value != "N/A")
        .collect()
}

fn package_component(package: &Package) -> Result<Component, Error> {
    let purl = package_purl(package)?;
    let mut component = Component::new(
        Classification::Library,
        &package.name,
        &package.version,
        Some(purl.to_string()),
    );
    if package.version.is_empty() {
        component.version = None;
    }
    component.purl = Some(purl);
    component.external_references = external_references(package);
    component.licenses = licenses(package);
    let mut properties = Vec::new();
    for value in metadata_values(package, "provides-extra") {
        properties.push(Property::new("pipdeptree:provides-extra", &value));
    }
    component.properties = Some(Properties(properties));
    Ok(component)
}

fn licenses(package: &Package) -> Option<Licenses> {
    if let Some(expression) = metadata_values(package, "license-expression").first() {
        let license = LicenseChoice::expression(expression);
        return Some(Licenses(vec![
            if license.validate_version(SpecVersion::V1_5).passed() {
                license
            } else {
                LicenseChoice::license(expression)
            },
        ]));
    }
    // Each license classifier names a license of its own; joined they would name none.
    let mut licenses = metadata_values(package, "classifier")
        .iter()
        .filter_map(|classifier| classifier.strip_prefix("License :: "))
        .filter_map(|classifier| classifier.rsplit(" :: ").next())
        .map(LicenseChoice::license)
        .collect::<Vec<_>>();
    if licenses.is_empty() {
        let license = package.license();
        if license != "(N/A)" {
            licenses.push(LicenseChoice::license(
                license.strip_circumfix('(', ')').unwrap_or(&license),
            ));
        }
    }
    (!licenses.is_empty()).then_some(Licenses(licenses))
}

fn missing_component(dependency: &Dependency) -> Component {
    // Unlike installed metadata, dependency names have already passed PEP 508 parsing.
    let purl = Purl::new("pypi", dependency.key(), "")
        .expect("parsed dependency has a nonempty package name");
    let mut component = Component::new(
        Classification::Library,
        dependency.key(),
        "",
        Some(purl.to_string()),
    );
    component.version = None;
    component.purl = Some(purl);
    component.properties = Some(Properties(vec![Property::new(
        "pipdeptree:missing",
        "true",
    )]));
    component
}

fn external_references(package: &Package) -> Option<ExternalReferences> {
    let mut references = Vec::new();
    let mut seen = HashSet::new();
    for value in metadata_values(package, "project-url") {
        let Some((label, url)) = value.split_once(',') else {
            continue;
        };
        let label = label.trim();
        add_reference(
            &mut references,
            &mut seen,
            reference_type(label),
            url.trim(),
            format!("from packaging metadata Project-URL: {label}"),
        );
    }
    for (field, kind) in [
        ("home-page", ExternalReferenceType::Website),
        ("download-url", ExternalReferenceType::Distribution),
    ] {
        for url in metadata_values(package, field) {
            add_reference(
                &mut references,
                &mut seen,
                kind.clone(),
                url.trim(),
                format!("from packaging metadata: {field}"),
            );
        }
    }
    (!references.is_empty()).then_some(ExternalReferences(references))
}

fn add_reference(
    references: &mut Vec<ExternalReference>,
    seen: &mut HashSet<ExternalReference>,
    kind: ExternalReferenceType,
    url: &str,
    comment: String,
) {
    // Core metadata may contain placeholders or malformed URLs. Do not emit invalid references.
    let Ok(url) = url::Url::parse(url) else {
        return;
    };
    let Ok(uri) = Uri::try_from(to_rfc3986(&url)) else {
        return;
    };
    let mut reference = ExternalReference::new(kind, uri);
    reference.comment = Some(comment);
    // One METADATA file can hold hundreds of thousands of these headers, so a set finds the
    // repeats: scanning the list for each header is quadratic in their count.
    if seen.insert(reference.clone()) {
        references.push(reference);
    }
}

fn to_rfc3986(url: &url::Url) -> String {
    // Browsers open links with these characters outside the host and the WHATWG parser keeps them
    // raw, but RFC 3986, which CycloneDX validates against, allows them only percent-encoded. The
    // host is left alone so IPv6 literals keep their brackets.
    const OUTSIDE_HOST: &AsciiSet = &AsciiSet::EMPTY
        .add(b'|')
        .add(b'[')
        .add(b']')
        .add(b'^')
        .add(b'{')
        .add(b'}')
        .add(b'`')
        .add(b'\\');
    const FRAGMENT: &AsciiSet = &OUTSIDE_HOST.add(b'#');
    let mut rest = utf8_percent_encode(
        &url[Position::AfterPort..Position::AfterQuery],
        OUTSIDE_HOST,
    )
    .to_string();
    if let Some(fragment) = url.fragment() {
        rest.push('#');
        rest.extend(utf8_percent_encode(fragment, FRAGMENT));
    }
    // A `%` that starts no escape, as in `100%`, is a literal percent sign to a browser.
    let mut uri = String::from(&url[..Position::AfterPort]);
    for (index, character) in rest.char_indices() {
        let escape = rest
            .as_bytes()
            .get(index + 1..index + 3)
            .is_some_and(|digits| digits.iter().all(u8::is_ascii_hexdigit));
        if character == '%' && !escape {
            uri.push_str("%25");
        } else {
            uri.push(character);
        }
    }
    uri
}

fn reference_type(label: &str) -> ExternalReferenceType {
    // PEP 753 normalization and aliases, plus the labels cyclonedx-py maps, so both generators
    // agree on the reference type.
    let label = label
        .chars()
        .filter(|character| !character.is_ascii_punctuation() && !character.is_ascii_whitespace())
        .map(|character| character.to_ascii_lowercase())
        .collect::<String>();
    match label.as_str() {
        "homepage" | "home" | "website" => ExternalReferenceType::Website,
        "source" | "sourcecode" | "repository" | "github" | "code" => ExternalReferenceType::Vcs,
        "issues" | "issue" | "issuetracker" | "bugtracker" | "bugs" | "bugreports" | "tracker" => {
            ExternalReferenceType::IssueTracker
        }
        "documentation" | "docs" => ExternalReferenceType::Documentation,
        "changelog" | "changes" | "whatsnew" | "history" | "releasenotes" => {
            ExternalReferenceType::ReleaseNotes
        }
        "download" | "downloads" => ExternalReferenceType::Distribution,
        "license" => ExternalReferenceType::License,
        "chat" => ExternalReferenceType::Chat,
        "mailinglist" => ExternalReferenceType::MailingList,
        "support" => ExternalReferenceType::Support,
        "security" | "securitypolicy" => ExternalReferenceType::SecurityContact,
        _ => ExternalReferenceType::Other,
    }
}
