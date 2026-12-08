//! The maker of the catalog module for a program that links it in.
//!
//! Pattern: Abstract Factory (`fs_rpc::Maker`, key = provider id) over the one [`build`](crate::build). It needs
//! `person`: the owner of the start value comes from there.

use std::io;
use std::pin::Pin;

use fs_interfaces::object::Keyed;
use fs_rpc::{CatalogFile, Made, Maker, Start};

const CATALOG: &[CatalogFile] = &[
    CatalogFile::new("commands.json", crate::core::COMMANDS.as_bytes()),
    CatalogFile::new("forms.json", include_bytes!("../data/forms.json")),
    CatalogFile::new("types.bin", include_bytes!("../data/types.bin")),
];

/// The maker of the module `catalog`.
#[derive(Clone, Copy, Debug, Default)]
pub struct CatalogMaker;

/// The entry point every linked module has at its lib root.
#[must_use]
pub fn maker() -> Box<dyn Maker> {
    Box::new(CatalogMaker)
}

impl Keyed for CatalogMaker {
    fn key(&self) -> &'static str {
        "catalog"
    }
}

impl Maker for CatalogMaker {
    fn needs(&self) -> &[&str] {
        &["person"]
    }

    fn catalog(&self) -> &'static [CatalogFile] {
        CATALOG
    }

    fn make(&self, start: Start) -> Pin<Box<dyn Future<Output = io::Result<Box<dyn Made>>> + '_>> {
        Box::pin(async move {
            let made: Box<dyn Made> = Box::new(crate::build(&start).await?);
            Ok(made)
        })
    }
}
