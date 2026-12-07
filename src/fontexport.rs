//! Turns an export request into finished font files.

use std::collections::HashSet;

use crate::fileio::{sanitize_file_name, unique_file_stem};
use crate::i18n::t;
use crate::model::Font;
use crate::opentype::{self, Flavour, Style};
use crate::tr;

/// Which part of the document becomes a font.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// The whole design space in one file.
    Variable,
    Master(usize),
    Instance(usize),
    /// One file per active instance, or per master without instances.
    Family,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Container {
    #[default]
    Desktop,
    Woff2,
    Woff,
}

impl Container {
    pub const ALL: [Container; 3] = [Container::Desktop, Container::Woff2, Container::Woff];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request {
    pub scope: Scope,
    pub flavour: Flavour,
    pub container: Container,
}

impl Request {
    pub fn extension(&self) -> &'static str {
        match self.container {
            Container::Desktop => self.flavour.extension(),
            Container::Woff2 => "woff2",
            Container::Woff => "woff",
        }
    }

    /// Scopes with a file each, in the order they are exported.
    fn parts(&self, font: &Font) -> Vec<Scope> {
        match self.scope {
            Scope::Family => family(font),
            scope => vec![scope],
        }
    }

    /// Suggested name of the file, without its extension.
    pub fn stem(&self, font: &Font) -> String {
        stem(font, self.scope)
    }

    pub fn file_count(&self, font: &Font) -> usize {
        self.parts(font).len()
    }

    /// Builds all files. Either every font is complete or none is returned, so
    /// a mistake in one style never leaves half a family behind.
    pub fn build(&self, font: &Font) -> Result<Vec<(String, Vec<u8>)>, String> {
        let mut used = HashSet::new();
        self.parts(font)
            .into_iter()
            .map(|scope| {
                let bytes = match scope {
                    Scope::Variable => opentype::build_variable_ttf(font)?,
                    Scope::Instance(index) => opentype::build_instance(font, index, self.flavour)?,
                    Scope::Master(index) => match self.flavour {
                        Flavour::TrueType => opentype::build_ttf(font, index)?,
                        Flavour::Cff => opentype::build_otf(font, index)?,
                    },
                    Scope::Family => return Err(t("The font has no master.").to_string()),
                };
                let bytes = match self.container {
                    Container::Desktop => bytes,
                    Container::Woff2 => runes_webfont::woff2(&bytes).map_err(compression)?,
                    Container::Woff => runes_webfont::woff(&bytes).map_err(compression)?,
                };
                let stem = unique_file_stem(&stem(font, scope), &mut used);
                Ok((format!("{stem}.{}", self.extension()), bytes))
            })
            .collect()
    }
}

fn compression(error: std::io::Error) -> String {
    tr!("The web font could not be compressed: {}", error)
}

fn family(font: &Font) -> Vec<Scope> {
    let instances: Vec<Scope> = font
        .instances
        .iter()
        .enumerate()
        .filter(|(_, instance)| instance.active)
        .map(|(index, _)| Scope::Instance(index))
        .collect();
    if instances.is_empty() {
        (0..font.masters.len()).map(Scope::Master).collect()
    } else {
        instances
    }
}

fn stem(font: &Font, scope: Scope) -> String {
    let name = |style: Style| {
        format!(
            "{}-{}",
            sanitize_file_name(&style.family),
            sanitize_file_name(&style.name)
        )
    };
    match scope {
        Scope::Variable => {
            format!(
                "{}-VF",
                sanitize_file_name(font.export_settings.family(font))
            )
        }
        Scope::Family => sanitize_file_name(font.export_settings.family(font)),
        Scope::Master(index) => name(opentype::master_style(font, index)),
        Scope::Instance(index) => name(opentype::instance_style(font, index)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn font() -> Font {
        let mut font = crate::demo::build_demo_font();
        font.export_settings.family_name = "Aster".to_string();
        font.axes.weight = true;
        font.masters[0].name = "Regular".to_string();
        font.masters[0].weight = 400.0;
        let bold = font.duplicate_master(0).unwrap();
        font.masters[bold].name = "Bold".to_string();
        font.masters[bold].weight = 700.0;
        font
    }

    fn names(font: &Font, request: Request) -> Vec<String> {
        request
            .build(font)
            .unwrap()
            .into_iter()
            .map(|(name, _)| name)
            .collect()
    }

    #[test]
    fn a_family_consists_of_its_instances_or_masters() {
        let mut font = font();
        let request = Request {
            scope: Scope::Family,
            flavour: Flavour::Cff,
            container: Container::Desktop,
        };
        assert_eq!(
            names(&font, request),
            ["Aster-Regular.otf", "Aster-Bold.otf"]
        );
        for (name, weight, active) in [
            ("Medium", 500.0, true),
            ("Medium", 550.0, true),
            ("Thin", 400.0, false),
        ] {
            let index = font.add_instance();
            font.instances[index].name = name.to_string();
            font.instances[index].weight = weight;
            font.instances[index].active = active;
        }
        assert_eq!(request.file_count(&font), 2);
        let files = names(&font, request);
        assert_eq!(files[0], "Aster-Medium.otf");
        assert_ne!(
            files[0], files[1],
            "equal names must not overwrite each other"
        );
    }

    #[test]
    fn every_container_has_its_own_signature() {
        let font = font();
        for (container, signature) in [
            (Container::Desktop, &[0, 1, 0, 0]),
            (Container::Woff2, b"wOF2"),
            (Container::Woff, b"wOFF"),
        ] {
            let request = Request {
                scope: Scope::Variable,
                flavour: Flavour::TrueType,
                container,
            };
            let files = request.build(&font).unwrap();
            assert_eq!(&files[0].1[..4], signature);
            assert_eq!(files[0].0, format!("Aster-VF.{}", request.extension()));
        }
    }
}
